//! Superviseur : une page web qui surveille plusieurs machines podcontrol à travers SSH.
//! La page n'est servie qu'à cette machine (127.0.0.1), sauf si l'utilisateur l'ouvre au réseau local.
// Pas de fenêtre de terminal : sous Windows, le programme vit dans une icône près de l'horloge.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod alerts;
mod fleet;
mod network;
#[cfg(target_os = "linux")]
mod service;
mod ssh;
#[cfg(windows)]
mod tray;
mod web;

use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::time::Duration;
use std::{env, fs, io};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const USAGE: &str = if cfg!(target_os = "linux") {
    "podcontrol-supervisor [--port N] [--data DIR] [--no-browser]\npodcontrol-supervisor install [--port N]\npodcontrol-supervisor uninstall"
} else {
    "podcontrol-supervisor [--port N] [--data DIR] [--no-browser]"
};

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0; bytes];
    getrandom::fill(&mut buffer).expect("no random source");
    hex(&buffer)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Remplace un fichier d'un seul coup : une coupure ne laisse jamais un fichier à moitié écrit.
pub fn replace_file(path: PathBuf, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, path)
}

fn data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("podcontrol-supervisor"));
    }
    let state = env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    Some(state.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state")))?.join("podcontrol-supervisor"))
}

fn create_private(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir.join("keys"))?;
    fs::create_dir_all(dir.join("history"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub fn open_browser(url: &str) {
    let (program, args): (&str, &[&str]) =
        if cfg!(windows) { ("rundll32", &["url.dll,FileProtocolHandler", url]) } else { ("xdg-open", &[url]) };
    let _ = Command::new(program).args(args).spawn();
}

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    tray::attach_console();
    let (mut port, mut data, mut browser) = (8095u16, data_dir(), true);
    let mut args = env::args().skip(1).peekable();
    #[cfg(windows)]
    if args.next_if(|a| a == "--open").is_some() {
        // Appelé par Windows pour un lien d'une page web : rien d'autre n'est accepté sur la ligne.
        let (Some(link), None, Some(data)) = (args.next(), args.next(), data) else { usage() };
        tray::open_link(&data, &link).unwrap_or_else(|e| fail(&e));
        return;
    }
    #[cfg(target_os = "linux")]
    let command = args.next_if(|a| a == "install" || a == "uninstall");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|n| n.parse().ok()).unwrap_or_else(|| usage()),
            "--data" => data = Some(args.next().unwrap_or_else(|| usage()).into()),
            "--no-browser" => browser = false,
            _ => usage(),
        }
    }
    let url = format!("http://127.0.0.1:{port}/");
    let Some(data) = data else { usage() };
    #[cfg(target_os = "linux")]
    if let Some(command) = command {
        // Le service utilise toujours le dossier habituel.
        if Some(&data) != data_dir().as_ref() {
            usage();
        }
        let done = match (command.as_str(), create_private(&data)) {
            (_, Err(e)) => Err(format!("{}: {e}", data.display())),
            ("install", _) => service::install(&data, port).await,
            _ => service::uninstall(&data),
        };
        done.unwrap_or_else(|e| fail(&e));
        return;
    }

    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            let Some(listener) = take_over(port).await else {
                println!("Port {port} is already in use, probably by podcontrol-supervisor: {url}");
                if browser {
                    open_browser(&url);
                }
                exit(0);
            };
            listener
        }
        Err(e) => fail(&format!("{url}: {e}")),
    };
    if let Err(e) = create_private(&data) {
        fail(&format!("{}: {e}", data.display()));
    }
    let fleet = fleet::Fleet::load(data.clone()).unwrap_or_else(|e| fail(&e));
    let app = web::App::new(fleet, data.clone(), port);

    println!("podcontrol-supervisor {}\n\n  {url}\n", env!("CARGO_PKG_VERSION"));
    if let Some(code) = app.setup_code() {
        println!("  First start, setup code: {code}\n");
    }
    alerts::start(&app.fleet, app.alerts.clone());
    if browser {
        open_browser(&app.page());
    }
    #[cfg(windows)]
    tray::start(app.clone(), data);
    #[cfg(not(windows))]
    println!("Ctrl+C to stop.");
    network::resume(&app).await;
    if let Err(e) = axum::serve(listener, web::router(app, false)).await {
        fail(&e.to_string());
    }
}

/// Une autre version occupe le port : la remplace si l'utilisateur accepte.
async fn take_over(port: u16) -> Option<tokio::net::TcpListener> {
    let running = running_version(port).await?;
    if running == env!("CARGO_PKG_VERSION") {
        return None;
    }
    println!("Version {running} is running.");
    #[cfg(windows)]
    if tray::replace(port, &running) {
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
                return Some(listener);
            }
        }
    }
    None
}

/// Version du superviseur qui répond sur ce port. None si c'est un autre programme.
async fn running_version(port: u16) -> Option<String> {
    let ask = async {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        let request = format!("GET /api/session HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.ok()?;
        let mut answer = Vec::new();
        stream.take(64 * 1024).read_to_end(&mut answer).await.ok()?;
        let answer = String::from_utf8(answer).ok()?;
        let body: serde_json::Value = serde_json::from_str(answer.split_once("\r\n\r\n")?.1).ok()?;
        body.get("min_password")?;
        // La version 0.2.0 ne donnait pas son numéro.
        Some(body["version"].as_str().unwrap_or("0.2.0").to_string())
    };
    tokio::time::timeout(Duration::from_secs(3), ask).await.ok()?
}

fn usage() -> ! {
    fail(USAGE)
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    #[cfg(windows)]
    if !std::io::IsTerminal::is_terminal(&io::stderr()) {
        tray::show_error(message);
    }
    exit(1)
}
