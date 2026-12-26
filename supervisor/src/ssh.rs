//! Appels au client SSH du système. Chaque machine a sa clé et son fichier d'identité, dans keys/.

use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

fn program(name: &str) -> Command {
    // Sous Windows, celui du système et non celui de Git, dont les chemins diffèrent.
    #[cfg(windows)]
    {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let mut command = Command::new(format!("{root}\\System32\\OpenSSH\\{name}.exe"));
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
    #[cfg(not(windows))]
    Command::new(name)
}

pub struct Target<'a> {
    pub id: &'a str,
    pub address: &'a str,
    pub port: u16,
    pub account: &'a str,
}

/// Connexion qui ignore la configuration SSH de l'utilisateur. Les chemins sont relatifs au dossier
/// des données : ils ne contiennent ainsi jamais d'espace.
pub fn connect(data: &Path, target: &Target, host_key: &str, request: &str) -> Command {
    let mut command = program("ssh");
    command.current_dir(data).args(["-T", "-C", "-F", "none", "-i", &format!("keys/{}", target.id)]);
    for option in [
        "IdentitiesOnly=yes",
        "IdentityAgent=none",
        "BatchMode=yes",
        "ConnectTimeout=10",
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
        "UpdateHostKeys=no",
        "HashKnownHosts=no",
        &format!("StrictHostKeyChecking={host_key}"),
        &format!("UserKnownHostsFile=keys/{}.host", target.id),
        &format!("GlobalKnownHostsFile=keys/{}.host", target.id),
    ] {
        command.args(["-o", option]);
    }
    command.args(["-l", target.account, "-p", &target.port.to_string(), target.address, request]);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    command
}

/// Sous Windows, ssh continuerait après un arrêt brutal du superviseur : le système l'arrête avec lui.
#[cfg(windows)]
pub fn die_with_us(child: &tokio::process::Child) {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::JobObjects::*;
    static JOB: OnceLock<usize> = OnceLock::new();
    // Le groupe n'est jamais fermé ici : c'est sa fermeture, à la fin du programme, qui arrête les ssh.
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = size_of_val(&limits) as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
        job as usize
    });
    if let Some(process) = child.raw_handle() {
        unsafe { AssignProcessToJobObject(job as _, process as _) };
    }
}

async fn keygen(data: &Path, args: &[&str]) -> Result<String, String> {
    let out = program("ssh-keygen").current_dir(data).args(args).stdin(Stdio::null()).output().await;
    let out = out.map_err(|e| format!("ssh-keygen: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Crée la clé d'une machine et renvoie sa partie publique.
pub async fn create_key(data: &Path, id: &str) -> Result<String, String> {
    let file = format!("keys/{id}");
    keygen(data, &["-q", "-t", "ed25519", "-N", "", "-C", &format!("podcontrol-supervisor-{id}"), "-f", &file]).await?;
    let public = std::fs::read_to_string(data.join(format!("{file}.pub"))).map_err(|e| e.to_string())?;
    Ok(public.trim().into())
}

/// Identité présentée par la machine : (type de clé, empreinte). Elle reste à vérifier par l'utilisateur.
pub async fn identity(data: &Path, target: &Target<'_>) -> Result<(String, String), String> {
    let out = connect(data, target, "accept-new", "status").output().await.map_err(|e| format!("ssh: {e}"))?;
    let file = format!("keys/{}.host", target.id);
    let Ok(line) = std::fs::read_to_string(data.join(&file)) else {
        return Err(last_line(&String::from_utf8_lossy(&out.stderr)));
    };
    let kind = match line.split_whitespace().nth(1).unwrap_or_default() {
        "ssh-ed25519" => "ed25519",
        "ssh-rsa" => "rsa",
        _ => "ecdsa",
    };
    let shown = keygen(data, &["-l", "-f", &file]).await?;
    let fingerprint = shown.split_whitespace().find(|w| w.starts_with("SHA256:")).ok_or("no fingerprint")?;
    Ok((kind.into(), fingerprint.into()))
}

pub fn last_line(text: &str) -> String {
    text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().chars().take(300).collect()
}

/// Cause d'un échec, d'après ce qu'écrit ssh.
pub fn cause(stderr: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| stderr.contains(w));
    if has(&["HOST IDENTIFICATION HAS CHANGED", "Host key verification failed"]) {
        "identity"
    } else if has(&["Permission denied"]) {
        "denied"
    } else if has(&["command not found", "No such file or directory"]) {
        "no-podcontrol"
    } else {
        "unreachable"
    }
}
