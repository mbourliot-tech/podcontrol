//! Accès à Podman et systemd, uniquement avec les droits du compte courant.

use crate::quadlet::Unit;
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

const GENERATOR: &str = "/usr/lib/systemd/user-generators/podman-user-generator";

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Quadlet,
    /// Conteneur lancé à la main, sans fichier Quadlet.
    Podman,
}

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub service: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
}

pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd).args(args).output().map_err(|e| format!("{cmd} : {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if err.is_empty() { format!("{cmd} : {}", out.status) } else { err })
}

pub fn units_dir() -> PathBuf {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("containers/systemd")
}

fn unit_path(name: &str) -> PathBuf {
    units_dir().join(format!("{name}.container"))
}

pub fn read_unit(name: &str) -> Result<String, String> {
    fs::read_to_string(unit_path(name)).map_err(|e| format!("{name}.container : {e}"))
}

pub fn list() -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    if let Ok(dir) = fs::read_dir(units_dir()) {
        for path in dir.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|x| x != "container") {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let unit = Unit::parse(&fs::read_to_string(&path).unwrap_or_default());
            let last = |key| unit.get("Container", key).pop();
            items.push(Item {
                service: format!("{}.service", last("ServiceName").unwrap_or(name.clone())),
                image: last("Image").unwrap_or_default(),
                name,
                kind: Kind::Quadlet,
                state: String::new(),
                status: String::new(),
                ports: String::new(),
            });
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));

    if !items.is_empty() {
        let mut args = vec!["--user", "show", "-p", "LoadState,ActiveState,SubState", "--"];
        args.extend(items.iter().map(|i| i.service.as_str()));
        let out = run("systemctl", &args)?;
        for (item, block) in items.iter_mut().zip(out.split("\n\n")) {
            let prop = |key: &str| {
                block.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).unwrap_or("")
            };
            item.state = match (prop("LoadState"), prop("SubState")) {
                ("loaded", "auto-restart") => "auto-restart".into(),
                ("loaded", _) => prop("ActiveState").into(),
                (load, _) => load.into(),
            };
        }
    }

    let format = "{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}\t{{index .Labels \"PODMAN_SYSTEMD_UNIT\"}}";
    for line in run("podman", &["ps", "-a", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, image, state, status, ports, service] = f[..] else { continue };
        if let Some(item) = items.iter_mut().find(|i| i.kind == Kind::Quadlet && i.service == service) {
            item.status = status.into();
            item.ports = ports.into();
        } else {
            items.push(Item {
                name: name.into(),
                kind: Kind::Podman,
                service: String::new(),
                image: image.into(),
                state: state.into(),
                status: status.into(),
                ports: ports.into(),
            });
        }
    }
    Ok(items)
}

/// verb : start, stop ou restart.
pub fn action(item: &Item, verb: &str) -> Result<(), String> {
    match item.kind {
        // --no-block : le premier démarrage peut télécharger une image.
        Kind::Quadlet => run("systemctl", &["--user", "--no-block", verb, &item.service]),
        Kind::Podman => run("podman", &[verb, &item.name]),
    }
    .map(|_| ())
}

pub fn logs(item: &Item) -> Result<String, String> {
    match item.kind {
        Kind::Quadlet => {
            run("journalctl", &["--user", "-u", &item.service, "-n", "500", "--no-pager"])
        }
        Kind::Podman => {
            run("sh", &["-c", "exec podman logs --tail 500 \"$1\" 2>&1", "sh", &item.name])
        }
    }
}

/// Vérifie qu'un nouveau nom est utilisable.
pub fn check_new_name(name: &str) -> Result<(), String> {
    let valid = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    if !valid {
        return Err("Nom invalide : lettres, chiffres, « - », « _ » et « . » seulement".into());
    }
    if unit_path(name).exists() {
        return Err(format!("{name}.container existe déjà"));
    }
    let load = run("systemctl", &["--user", "show", "-p", "LoadState", "--value", "--", &format!("{name}.service")])?;
    if load.trim() != "not-found" {
        return Err(format!("Un service {name}.service existe déjà sur ce compte"));
    }
    Ok(())
}

/// Fait valider le contenu par le générateur Quadlet, à blanc, avec les autres
/// fichiers du compte pour que les références entre unités soient résolues.
fn validate(name: &str, content: &str) -> Result<(), String> {
    let runtime = env::var("XDG_RUNTIME_DIR").map_err(|_| "XDG_RUNTIME_DIR absent")?;
    let tmp = PathBuf::from(runtime).join(format!("podcontrol-{}", std::process::id()));
    let result = (|| {
        fs::create_dir_all(&tmp)?;
        for entry in fs::read_dir(units_dir())?.flatten().filter(|e| e.path().is_file()) {
            fs::copy(entry.path(), tmp.join(entry.file_name()))?;
        }
        fs::write(tmp.join(format!("{name}.container")), content)?;
        Command::new(GENERATOR).args(["-dryrun", "-user"]).env("QUADLET_UNIT_DIRS", &tmp).output()
    })();
    let _ = fs::remove_dir_all(&tmp);
    let out = result.map_err(|e| format!("Validation impossible : {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    // Une erreur dans un autre fichier ne doit pas bloquer celui-ci.
    let errors: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| !l.contains("Loading source unit file") && !l.contains("Warning:"))
        .filter(|l| l.contains(&format!("\"{name}.container")) || l.contains(&format!("/{name}.container")))
        .map(|l| l.split_once("]: ").map_or(l, |(_, msg)| msg).to_string())
        .collect();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

pub fn save(name: &str, content: &str) -> Result<(), String> {
    fs::create_dir_all(units_dir()).map_err(|e| e.to_string())?;
    validate(name, content)?;
    fs::write(unit_path(name), content).map_err(|e| e.to_string())?;
    run("systemctl", &["--user", "daemon-reload"]).map(|_| ())
}

/// Arrête le service puis supprime son fichier. Volumes et images sont conservés.
pub fn delete(item: &Item) -> Result<(), String> {
    if item.state != "not-found" {
        run("systemctl", &["--user", "stop", &item.service])?;
    }
    fs::remove_file(unit_path(&item.name)).map_err(|e| e.to_string())?;
    run("systemctl", &["--user", "daemon-reload"]).map(|_| ())
}
