//! Accès à Podman et systemd, uniquement avec les droits du compte courant.

use crate::lang::tr;
use crate::quadlet::Unit;
use crate::timers;
use std::path::PathBuf;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Instant;
use std::{env, fs};

const GENERATOR: &str = "/usr/lib/systemd/user-generators/podman-user-generator";

#[derive(Clone, Copy, PartialEq)]
pub enum Type {
    Container,
    Pod,
    /// Image locale, avec ou sans recette.
    Image,
    Volume,
    Network,
    /// Stocké par Podman, sans fichier Quadlet.
    Secret,
    /// Identifiants de registre, dans un fichier auth.json.
    Registry,
    /// Timer systemd, hors du dossier Quadlet.
    Timer,
    /// Fichier relié à un conteneur ; seulement pour le formulaire d'ajout.
    File,
    /// Adresse des alertes, archive à importer : formulaires d'un seul champ.
    Alert,
    Import,
    /// Modèle de conteneur, à choisir avant le formulaire.
    Model,
}

impl Type {
    pub fn ext(self) -> &'static str {
        match self {
            Type::Container => "container",
            Type::Pod => "pod",
            Type::Image => "image",
            Type::Volume => "volume",
            Type::Network => "network",
            Type::Secret => "secret",
            Type::Registry => "registry",
            Type::Timer => "timer",
            Type::File => "file",
            Type::Alert | Type::Import | Type::Model => "",
        }
    }

    pub fn of(file: &str) -> Self {
        match file.rsplit('.').next() {
            Some("pod") => Type::Pod,
            Some("volume") => Type::Volume,
            Some("network") => Type::Network,
            Some("timer") => Type::Timer,
            _ => Type::Container,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Quadlet,
    /// Conteneur lancé à la main, sans fichier Quadlet.
    Podman,
    /// Fabrication d'une image, dont service donne le journal.
    Build,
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
    /// Nom du conteneur chez Podman, vide s'il n'existe pas.
    pub container: String,
    /// Temps CPU cumulé en nanosecondes, et instant de la mesure.
    pub cpu_time: Option<(Instant, u64)>,
    /// Part d'un cœur en %, calculée entre deux mesures.
    pub cpu: Option<f64>,
    /// Dernières valeurs de cpu, 1 = un cœur entier.
    pub cpu_history: Vec<f64>,
    pub mem: String,
    pub pids: String,
    /// Relances automatiques par systemd.
    pub restarts: u64,
}

impl Item {
    pub fn new(name: String, kind: Kind) -> Self {
        Item {
            name,
            kind,
            service: String::new(),
            image: String::new(),
            state: String::new(),
            status: String::new(),
            ports: String::new(),
            container: String::new(),
            cpu_time: None,
            cpu: None,
            cpu_history: Vec::new(),
            mem: String::new(),
            pids: String::new(),
            restarts: 0,
        }
    }

    /// Mémoire en octets, pour le tri (Podman affiche « 2.765MB »).
    pub fn mem_bytes(&self) -> f64 {
        let split = self.mem.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(self.mem.len());
        let (number, unit) = self.mem.split_at(split);
        let scale = match unit {
            "kB" => 1e3,
            "MB" => 1e6,
            "GB" => 1e9,
            "TB" => 1e12,
            _ => 1.0,
        };
        number.parse().unwrap_or(0.0) * scale
    }
}

pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd).args(args).output().map_err(|e| format!("{cmd} : {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if err.is_empty() { format!("{cmd} : {}", out.status) } else { err })
}

/// Lance podman en lui passant une valeur confidentielle par l'entrée standard :
/// elle n'apparaît pas dans la liste des processus.
pub fn podman_with_input(args: &[&str], input: &str) -> Result<(), String> {
    let out = (|| {
        let mut child = Command::new("podman")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input.as_bytes())?;
        }
        child.wait_with_output()
    })()
    .map_err(|e| format!("podman : {e}"))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

pub fn save_secret(name: &str, value: &str, replace: bool) -> Result<(), String> {
    let mut args = vec!["secret", "create"];
    if replace {
        args.push("--replace");
    }
    args.extend([name, "-"]);
    podman_with_input(&args, value)
}

pub fn config_dir() -> PathBuf {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("containers")
}

pub fn units_dir() -> PathBuf {
    config_dir().join("systemd")
}

fn unit_path(file: &str) -> PathBuf {
    if Type::of(file) == Type::Timer { timers::dir().join(file) } else { units_dir().join(file) }
}

/// Service systemd d'un fichier .container.
pub fn service_name(name: &str, unit: &Unit) -> String {
    format!("{}.service", unit.get("Container", "ServiceName").pop().unwrap_or(name.into()))
}

pub fn read_unit(file: &str) -> Result<String, String> {
    fs::read_to_string(unit_path(file)).map_err(|e| format!("{file} : {e}"))
}

/// Nom et contenu de tous les fichiers Quadlet du compte.
pub fn read_units() -> Vec<(String, String)> {
    let Ok(dir) = fs::read_dir(units_dir()) else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, fs::read_to_string(e.path()).ok()?)))
        .collect()
}

pub fn remove_unit(file: &str) -> Result<(), String> {
    fs::remove_file(unit_path(file)).map_err(|e| format!("{file} : {e}"))
}

pub fn reload() -> Result<(), String> {
    run("systemctl", &["--user", "daemon-reload"]).map(|_| ())
}

/// État d'un service d'après LoadState, ActiveState et SubState.
pub fn service_state(properties: &str) -> String {
    let prop = |key: &str| {
        properties.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).unwrap_or("")
    };
    match (prop("LoadState"), prop("SubState")) {
        ("loaded", "auto-restart") => "auto-restart".into(),
        ("loaded", _) => prop("ActiveState").into(),
        (load, _) => load.into(),
    }
}

/// Conteneurs du compte, avec leurs mesures.
pub fn list() -> Result<Vec<Item>, String> {
    let mut items = states()?;
    measure(&mut items);
    Ok(items)
}

/// Conteneurs du compte, sans les mesures, plus longues à obtenir.
pub fn states() -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    for (file, text) in read_units() {
        let Some(name) = file.strip_suffix(".container") else { continue };
        let unit = Unit::parse(&text);
        items.push(Item {
            service: service_name(name, &unit),
            image: unit.get("Container", "Image").pop().unwrap_or_default(),
            ..Item::new(name.into(), Kind::Quadlet)
        });
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));

    if !items.is_empty() {
        let mut args = vec!["--user", "show", "-p", "LoadState,ActiveState,SubState,NRestarts", "--"];
        args.extend(items.iter().map(|i| i.service.as_str()));
        let out = run("systemctl", &args)?;
        for (item, block) in items.iter_mut().zip(out.split("\n\n")) {
            item.state = service_state(block);
            item.restarts = block.lines().find_map(|l| l.strip_prefix("NRestarts=")?.parse().ok()).unwrap_or(0);
        }
    }

    let format = "{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}\t{{index .Labels \"PODMAN_SYSTEMD_UNIT\"}}\t{{.IsInfra}}";
    for line in run("podman", &["ps", "-a", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, image, state, status, ports, service, infra] = f[..] else { continue };
        // Conteneur technique d'un pod : il s'affiche dans l'onglet pods.
        if infra == "true" {
            continue;
        }
        if let Some(item) = items.iter_mut().find(|i| i.kind == Kind::Quadlet && i.service == service) {
            item.status = status.into();
            item.ports = ports.into();
            item.container = name.into();
        } else {
            items.push(Item {
                image: image.into(),
                state: state.into(),
                status: status.into(),
                ports: ports.into(),
                container: name.into(),
                ..Item::new(name.into(), Kind::Podman)
            });
        }
    }

    Ok(items)
}

pub fn measure(items: &mut [Item]) {
    // Un conteneur peut disparaître pendant la mesure : on garde alors la liste sans mesures.
    let format = "{{.Name}}\t{{.CPUNano}}\t{{.MemUsage}}\t{{.PIDs}}";
    let stats = run("podman", &["stats", "--no-stream", "--format", format]).unwrap_or_default();
    let now = Instant::now();
    for line in stats.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, cpu, mem, pids] = f[..] else { continue };
        if let Some(item) = items.iter_mut().find(|i| i.container == name) {
            item.cpu_time = cpu.parse().ok().map(|ns| (now, ns));
            item.mem = mem.split(" / ").next().unwrap_or_default().into();
            item.pids = pids.into();
        }
    }
}

/// Shell disponible dans un conteneur actif : bash si possible, sinon sh.
pub fn shell(container: &str) -> Result<String, String> {
    run("podman", &["exec", container, "sh", "-c", "command -v bash || echo sh"]).map(|s| s.trim().to_string())
}

/// Arrête un service. Un programme qui ignore la demande d'arrêt est tué au bout de 10 s :
/// systemd le note « en échec », alors que l'arrêt était voulu.
pub fn stop(service: &str) -> Result<(), String> {
    run("systemctl", &["--user", "stop", service])?;
    clear_killed(service)
}

pub fn clear_killed(service: &str) -> Result<(), String> {
    let state = run("systemctl", &["--user", "show", "-p", "ActiveState,ExecMainStatus", "--", service])?;
    if state.contains("ActiveState=failed") && ["137", "143"].iter().any(|c| state.contains(&format!("ExecMainStatus={c}\n"))) {
        run("systemctl", &["--user", "reset-failed", service])?;
    }
    Ok(())
}

/// verb : start, stop ou restart.
pub fn action(item: &Item, verb: &str) -> Result<(), String> {
    match item.kind {
        Kind::Quadlet if verb == "stop" => return stop(&item.service),
        // --no-block : le premier démarrage peut télécharger une image.
        Kind::Quadlet => run("systemctl", &["--user", "--no-block", verb, &item.service]),
        _ => run("podman", &[verb, &item.name]),
    }
    .map(|_| ())
}

pub fn logs(item: &Item) -> Result<String, String> {
    match item.kind {
        Kind::Build => fs::read_to_string(&item.service).map_err(|_| tr("Pas encore de journal pour cette image").into()),
        Kind::Quadlet => {
            run("journalctl", &["--user", "-u", &item.service, "-n", "500", "--no-pager"])
        }
        Kind::Podman => {
            run("sh", &["-c", "exec podman logs --tail 500 \"$1\" 2>&1", "sh", &item.name])
        }
    }
}

pub fn check_name(name: &str) -> Result<(), String> {
    let valid = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    if !valid {
        return Err(tr("Nom invalide : lettres, chiffres, « - », « _ » et « . » seulement").into());
    }
    Ok(())
}

/// Vérifie qu'un nouveau nom est utilisable et renvoie le nom de fichier.
pub fn check_new_name(name: &str, ty: Type) -> Result<String, String> {
    check_name(name)?;
    let file = format!("{name}.{}", ty.ext());
    if unit_path(&file).exists() {
        return Err(t!("{file} existe déjà", "{file} already exists"));
    }
    let service = match ty {
        Type::Container => format!("{name}.service"),
        Type::Timer => file.clone(),
        _ => format!("{name}-{}.service", ty.ext()),
    };
    let load = run("systemctl", &["--user", "show", "-p", "LoadState", "--value", "--", &service])?;
    if load.trim() != "not-found" {
        return Err(t!("Un service {service} existe déjà sur ce compte", "A service {service} already exists on this account"));
    }
    Ok(file)
}

/// Fait valider le contenu par le générateur Quadlet, à blanc, avec les autres
/// fichiers du compte pour que les références entre unités soient résolues.
fn validate(file: &str, content: &str) -> Result<(), String> {
    let runtime = env::var("XDG_RUNTIME_DIR").map_err(|_| tr("XDG_RUNTIME_DIR absent"))?;
    let tmp = PathBuf::from(runtime).join(format!("podcontrol-{}", std::process::id()));
    let result = (|| {
        fs::create_dir_all(&tmp)?;
        for entry in fs::read_dir(units_dir())?.flatten().filter(|e| e.path().is_file()) {
            fs::copy(entry.path(), tmp.join(entry.file_name()))?;
        }
        fs::write(tmp.join(file), content)?;
        Command::new(GENERATOR).args(["-dryrun", "-user"]).env("QUADLET_UNIT_DIRS", &tmp).output()
    })();
    let _ = fs::remove_dir_all(&tmp);
    let out = result.map_err(|e| t!("Validation impossible : {e}", "Validation failed to run: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    // Une erreur dans un autre fichier ne doit pas bloquer celui-ci.
    let errors: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| !l.contains("Loading source unit file") && !l.contains("Warning:"))
        .filter(|l| l.contains(&format!("\"{file}")) || l.contains(&format!("/{file}")))
        .map(|l| l.split_once("]: ").map_or(l, |(_, msg)| msg).to_string())
        .collect();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

pub fn save(file: &str, content: &str) -> Result<(), String> {
    if Type::of(file) == Type::Timer {
        return timers::save(file, content);
    }
    let unit = Unit::parse(content);
    let has = |key| !unit.get("Container", key).is_empty();
    // Quadlet l'accepte, mais Podman refuse ensuite de lancer le conteneur.
    if has("Pod") && has("PublishPort") && !has("Network") {
        return Err(tr("Dans un pod, les ports se déclarent sur le pod : retirez-les de ce conteneur").into());
    }
    fs::create_dir_all(units_dir()).map_err(|e| e.to_string())?;
    validate(file, content)?;
    fs::write(units_dir().join(file), content).map_err(|e| e.to_string())?;
    reload()
}

/// Arrête le service puis supprime son fichier. Volumes et images sont conservés.
pub fn delete(item: &Item) -> Result<(), String> {
    if item.state != "not-found" {
        run("systemctl", &["--user", "stop", &item.service])?;
    }
    remove_unit(&format!("{}.container", item.name))?;
    reload()
}
