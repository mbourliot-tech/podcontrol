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

/// Nom de la machine dans son fichier d'identité. Il ne dépend pas de l'adresse : après un changement d'adresse,
/// c'est toujours la même identité qui est exigée.
pub const ALIAS: &str = "podcontrol";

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
        &format!("HostKeyAlias={ALIAS}"),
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

/// Ouvre podcontrol dans un terminal, avec l'accès SSH de l'utilisateur : sa clé, sa configuration ou son mot de
/// passe. La clé du superviseur, limitée, ne sert pas ici. Sans id, la machine est inconnue ici : ssh demande à
/// l'utilisateur de vérifier son identité, puis la retient dans ses propres fichiers.
#[cfg(windows)]
pub fn open_terminal(data: &Path, target: &Target, user_key: &str) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::*;
    let wide = |text: &std::ffi::OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
    // Les valeurs passent par des variables lues en dernier (!NOM!) : cmd ne les interprète jamais.
    let key = if user_key.is_empty() { "" } else { "-o IdentitiesOnly=yes -i \"!PC_KEY!\" " };
    let identity = match target.id {
        "" => String::new(),
        id => format!("-o HostKeyAlias={ALIAS} -o StrictHostKeyChecking=yes -o UpdateHostKeys=no -o UserKnownHostsFile=keys/{id}.host "),
    };
    let line = format!(
        "cmd.exe /d /v:on /s /c \"title podcontrol !PC_TARGET!& \"!SystemRoot!\\System32\\OpenSSH\\ssh.exe\" -t {key}{identity}\
         -p {} !PC_TARGET! .local/bin/podcontrol& if errorlevel 1 pause\"",
        target.port
    );
    let mut variables: Vec<_> = std::env::vars_os().filter(|(name, _)| !name.is_empty()).collect();
    variables.push(("PC_KEY".into(), user_key.into()));
    variables.push(("PC_TARGET".into(), format!("{}@{}", target.account, target.address).into()));
    let mut block: Vec<u16> = Vec::new();
    for (name, value) in variables {
        block.extend(name.encode_wide().chain([b'=' as u16]).chain(value.encode_wide()).chain([0]));
    }
    block.push(0);
    unsafe {
        let mut start: STARTUPINFOW = std::mem::zeroed();
        start.cb = size_of::<STARTUPINFOW>() as u32;
        let mut process: PROCESS_INFORMATION = std::mem::zeroed();
        let (mut line, folder) = (wide(line.as_ref()), wide(data.as_os_str()));
        let flags = CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT;
        if CreateProcessW(null(), line.as_mut_ptr(), null(), null(), 0, flags, block.as_ptr().cast(), folder.as_ptr(), &start, &mut process) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    Ok(())
}

/// La même chose sur le bureau Linux de ce compte. Faux s'il n'y a pas de bureau ouvert ou pas de terminal connu.
#[cfg(target_os = "linux")]
pub fn open_terminal(data: &Path, target: &Target, user_key: &str) -> bool {
    use std::process::Command;
    // Le service démarre avant le bureau : c'est systemd qui connaît l'écran, et qui lance le terminal hors du service.
    let systemctl = |args: &[&str]| Command::new("systemctl").arg("--user").args(args).output().ok();
    let screen = systemctl(&["show-environment"]).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    if !screen.lines().any(|l| l.starts_with("DISPLAY=") || l.starts_with("WAYLAND_DISPLAY=")) {
        return false;
    }
    let mut ssh: Vec<String> = ["ssh", "-t"].map(String::from).into();
    if !user_key.is_empty() {
        ssh.extend(["-o", "IdentitiesOnly=yes", "-i", user_key].map(String::from));
    }
    let known = format!("UserKnownHostsFile=\"{}\"", data.join("keys").join(format!("{}.host", target.id)).display());
    for option in [&format!("HostKeyAlias={ALIAS}"), "StrictHostKeyChecking=yes", "UpdateHostKeys=no", &known] {
        ssh.extend(["-o".into(), option.to_string()]);
    }
    ssh.extend(["-p".into(), target.port.to_string(), format!("{}@{}", target.account, target.address), ".local/bin/podcontrol".into()]);

    let folders = std::env::var_os("PATH").unwrap_or_default();
    let exists = |name: &str| std::env::split_paths(&folders).any(|f| f.join(name).exists());
    let terminals = [("xdg-terminal-exec", ""), ("x-terminal-emulator", "-e"), ("gnome-terminal", "--"), ("ptyxis", "--"), ("konsole", "-e"), ("xfce4-terminal", "-x"), ("xterm", "-e")];
    for (terminal, option) in terminals.into_iter().filter(|(name, _)| exists(name)) {
        let unit = format!("podcontrol-terminal-{}", crate::random_hex(4));
        let mut command = Command::new("systemd-run");
        command.args(["--user", "--quiet", "--unit", &unit, terminal]).args(Some(option).filter(|o| !o.is_empty()));
        // En cas d'erreur, la fenêtre reste ouverte pour qu'on puisse la lire.
        command.args(["sh", "-c", "\"$@\" || { echo; printf '[Enter] '; read -r _; }", "sh"]).args(&ssh);
        if !command.status().is_ok_and(|s| s.success()) {
            continue;
        }
        // Un écran fermé entre-temps, par exemple : le terminal s'arrête aussitôt.
        std::thread::sleep(std::time::Duration::from_millis(700));
        let failed = systemctl(&["is-failed", "--quiet", &unit]).is_some_and(|o| o.status.success());
        if !failed {
            return true;
        }
        systemctl(&["reset-failed", &unit]);
    }
    false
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
