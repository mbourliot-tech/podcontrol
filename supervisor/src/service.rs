//! Installation sous Linux : un service du compte qui lance la commande, sans root.

use crate::network::Network;
use crate::web::{MIN_PASSWORD, store_password};
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs};

const NAME: &str = "podcontrol-supervisor";

fn say(french: &'static str, english: &'static str) -> &'static str {
    let language = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| env::var(n).ok().filter(|v| !v.is_empty()));
    if language.is_some_and(|l| l.starts_with("fr")) { french } else { english }
}

fn home() -> Result<PathBuf, String> {
    env::var_os("HOME").map(PathBuf::from).ok_or_else(|| "HOME ?".into())
}

fn unit(home: &Path) -> PathBuf {
    home.join(".config/systemd/user").join(format!("{NAME}.service"))
}

/// Lance une commande et renvoie sa sortie, ou son message d'erreur.
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(format!("{program} {}: {}", args.join(" "), text(&out.stderr))) }
}

/// Pose une question. Un mot de passe ne s'affiche pas pendant la frappe.
fn ask(question: &str, hidden: bool) -> Result<String, String> {
    print!("{question} ");
    let _ = io::stdout().flush();
    let hidden = hidden && io::stdin().is_terminal();
    let echo = |mode| Command::new("stty").arg(mode).status().is_ok_and(|s| s.success());
    if hidden && !echo("-echo") {
        return Err("stty -echo".into());
    }
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line);
    if hidden {
        echo("echo");
        println!();
    }
    match read {
        Ok(n) if n > 0 => Ok(line.trim_end_matches(['\n', '\r']).to_string()),
        _ => Err(say("réponse attendue", "answer expected").into()),
    }
}

/// Règle le mot de passe et l'accès au réseau, puis installe et lance le service. Peut être relancée : pour
/// changer l'accès au réseau, ou depuis un nouveau programme pour mettre à jour.
pub async fn install(data: &Path, port: u16) -> Result<(), String> {
    let error = |e: io::Error| e.to_string();
    let id = fs::metadata("/proc/self").map_err(error)?.uid();
    if id == 0 {
        return Err(say("À lancer avec un compte ordinaire, sans root ni sudo.", "Run this with an ordinary account, without root or sudo.").into());
    }
    if Command::new("ssh").arg("-V").output().is_err() {
        return Err(say("Le programme ssh est absent : installez le paquet openssh-client.", "ssh is missing: install the openssh-client package.").into());
    }
    if env::var_os("XDG_RUNTIME_DIR").is_none() {
        // Absent après « su » ; systemctl --user en a besoin.
        unsafe { env::set_var("XDG_RUNTIME_DIR", format!("/run/user/{id}")) };
    }
    run("systemctl", &["--user", "show-environment"])?;

    if fs::read_to_string(data.join("password")).unwrap_or_default().trim().is_empty() {
        println!("{}", say("Choisissez le mot de passe de la page web.", "Choose the password of the web page."));
        let password = loop {
            let password = ask(say("Mot de passe (10 caractères ou plus) :", "Password (10 characters or more):"), true)?;
            if password.chars().count() < MIN_PASSWORD {
                println!("{}", say("Trop court.", "Too short."));
            } else if ask(say("Le même, encore une fois :", "Same password again:"), true)? != password {
                println!("{}", say("Les deux sont différents.", "They are different."));
            } else {
                break password;
            }
        };
        store_password(data, &password).await?;
    }

    let network = Network::new(data.to_path_buf(), port);
    let open = network.choice().exists();
    println!("\n{}", say("La page peut s'ouvrir depuis les autres appareils du réseau local, en HTTPS.", "The page can open from the other devices of the local network, over HTTPS."));
    let question = if open { say("Garder cet accès ouvert ? [O/n]", "Keep this access open? [Y/n]") } else { say("Ouvrir cet accès ? [o/N]", "Open this access? [y/N]") };
    let answer = ask(question, false)?.trim().to_lowercase();
    let open = if answer.is_empty() { open } else { answer.starts_with(['o', 'y']) };
    if open {
        fs::write(network.choice(), "").map_err(error)?;
    } else if network.choice().exists() {
        fs::remove_file(network.choice()).map_err(error)?;
    }

    let home = home()?;
    let (program, unit) = (home.join(".local/bin").join(NAME), unit(&home));
    for file in [&program, &unit] {
        fs::create_dir_all(file.parent().unwrap_or(&home)).map_err(error)?;
    }
    let current = env::current_exe().map_err(error)?;
    if fs::canonicalize(&program).ok() != fs::canonicalize(&current).ok() {
        // Le programme en marche ne peut pas être modifié, mais il peut être remplacé.
        let new = program.with_extension("new");
        fs::copy(&current, &new).map_err(error)?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).map_err(error)?;
        fs::rename(&new, &program).map_err(error)?;
    }
    let text = format!(
        "[Unit]\nDescription=Supervisor for podcontrol machines\n\n[Service]\nExecStart=%h/.local/bin/{NAME} --no-browser --port {port}\n\
         Restart=on-failure\nRestartSec=5\nUMask=0077\nNoNewPrivileges=yes\n\n[Install]\nWantedBy=default.target\n"
    );
    fs::write(unit, text).map_err(error)?;
    run("systemctl", &["--user", "daemon-reload"])?;
    run("systemctl", &["--user", "enable", NAME])?;
    run("systemctl", &["--user", "restart", NAME])?;
    if !answers(port).await || (open && !answers(network.port).await) {
        return Err(format!("{}\n  journalctl --user -u {NAME} -n 20", say("Le service ne répond pas. Pour comprendre :", "The service does not answer. To find out why:")));
    }

    let user = env::var("USER").unwrap_or_default();
    println!("\n{}", say("Le superviseur est installé et en marche.", "The supervisor is installed and running."));
    let state = network.state();
    if open {
        for address in state["addresses"].as_array().into_iter().flatten().filter_map(|a| a.as_str()) {
            println!("  {address}");
        }
        println!("\n{}", say("Le navigateur affichera un avertissement la première fois. Vérifiez l'empreinte SHA-256 du certificat :", "The browser will show a warning the first time. Check the SHA-256 fingerprint of the certificate:"));
        println!("  {}", state["fingerprint"].as_str().unwrap_or_default());
    } else {
        println!("{}", say("Depuis votre ordinateur, ouvrez un passage SSH, puis la page :", "From your computer, open an SSH tunnel, then the page:"));
        let host = state["addresses"][0].as_str().and_then(|a| a.strip_prefix("https://")?.split(':').next()).unwrap_or("?");
        // Le port habituel peut être pris sur cet ordinateur, par un autre superviseur.
        let free = port.saturating_add(100);
        println!("  ssh -L {free}:127.0.0.1:{port} {user}@{host}\n  http://127.0.0.1:{free}/");
    }
    let lingers = || run("loginctl", &["show-user", &id.to_string(), "-p", "Linger", "--value"]).is_ok_and(|v| v == "yes");
    if !lingers() && (run("loginctl", &["--no-ask-password", "enable-linger"]).is_err() || !lingers()) {
        println!("\n{}\n  sudo loginctl enable-linger {user}", say("Pour qu'il tourne aussi quand vous n'êtes pas connecté :", "To keep it running when you are not logged in:"));
    }
    Ok(())
}

/// Attend que le service réponde, 10 s au plus.
async fn answers(port: u16) -> bool {
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }
    }
    false
}

/// Arrête et retire le service. Les machines, les clés et le mot de passe restent.
pub fn uninstall(data: &Path) -> Result<(), String> {
    let unit = unit(&home()?);
    if unit.exists() {
        run("systemctl", &["--user", "disable", "--now", NAME])?;
        fs::remove_file(unit).map_err(|e| e.to_string())?;
        run("systemctl", &["--user", "daemon-reload"])?;
    }
    println!("{}\n  {}", say("Service retiré. Les réglages et les clés sont gardés ici :", "Service removed. Settings and keys are kept here:"), data.display());
    Ok(())
}
