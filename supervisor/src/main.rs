//! Superviseur : une page web qui surveille plusieurs machines podcontrol à travers SSH, en lecture seule.
//! La page n'est servie qu'à cette machine (127.0.0.1).

mod fleet;
mod ssh;
mod web;

use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::{env, fs, io};

const USAGE: &str = "podcontrol-supervisor [--port N] [--data DIR] [--no-browser]";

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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn open_browser(url: &str) {
    let (program, args): (&str, &[&str]) =
        if cfg!(windows) { ("rundll32", &["url.dll,FileProtocolHandler", url]) } else { ("xdg-open", &[url]) };
    let _ = Command::new(program).args(args).spawn();
}

#[tokio::main]
async fn main() {
    let (mut port, mut data, mut browser) = (8095u16, data_dir(), true);
    let mut args = env::args().skip(1);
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

    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            println!("Port {port} is already in use, probably by podcontrol-supervisor: {url}");
            if browser {
                open_browser(&url);
            }
            exit(1);
        }
        Err(e) => fail(&format!("{url}: {e}")),
    };
    if let Err(e) = create_private(&data) {
        fail(&format!("{}: {e}", data.display()));
    }
    let fleet = fleet::Fleet::load(data.clone()).unwrap_or_else(|e| fail(&e));
    let app = web::App::new(fleet, data, port);

    println!("podcontrol-supervisor {}\n\n  {url}\n", env!("CARGO_PKG_VERSION"));
    let mut page = url;
    if let Some(code) = app.setup_code() {
        println!("  First start, setup code: {code}\n");
        page = format!("{page}#setup={code}");
    }
    println!("Keep this window open. Ctrl+C to stop.");
    if browser {
        open_browser(&page);
    }
    if let Err(e) = axum::serve(listener, web::router(app)).await {
        fail(&e.to_string());
    }
}

fn usage() -> ! {
    fail(USAGE)
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    exit(1)
}
