//! Images du compte et recettes (Containerfile) pour fabriquer les siennes.
//!
//! Les recettes n'utilisent pas les fichiers .build de Quadlet : avec eux, une recette
//! cassée empêche ses conteneurs de démarrer. Ici, l'ancienne image reste en service.

use crate::lang::{self, tr};
use crate::backend::{Type, config_dir, read_units, run};
use crate::quadlet::Unit;
use crate::resources::Resource;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::{env, fs};

/// Images en cours de fabrication ou de téléchargement.
static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn busy() -> std::sync::MutexGuard<'static, Vec<String>> {
    BUSY.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_busy(real: &str) -> bool {
    busy().iter().any(|b| b == real)
}

fn dir() -> PathBuf {
    config_dir().join("images")
}

pub fn recipe(name: &str) -> PathBuf {
    dir().join(name).join("Containerfile")
}

/// Journal de la dernière fabrication, perdu au redémarrage.
pub fn log_path(real: &str) -> String {
    let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    format!("{runtime}/podcontrol-image-{}.log", real.replace(['/', ':'], "_"))
}

fn short(real: &str) -> String {
    real.trim_start_matches("docker.io/library/").trim_start_matches("localhost/").trim_end_matches(":latest").into()
}

pub fn list() -> Result<Vec<Resource>, String> {
    let resource = |name: String, file: Option<String>, real: String| Resource {
        ty: Type::Image,
        name,
        file,
        real,
        exists: false,
        driver: String::new(),
        info: String::new(),
        used_by: Vec::new(),
        note: String::new(),
    };
    let mut list: Vec<Resource> = fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| recipe(name).is_file())
        .map(|name| resource(name.clone(), Some(name.clone()), format!("localhost/{name}:latest")))
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));

    let mut ids = vec![String::new(); list.len()];
    let format = "{{.Repository}}:{{.Tag}}\t{{.ID}}\t{{.Size}}\t{{.CreatedAt}}";
    for line in run("podman", &["images", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [real, id, size, created] = f[..] else { continue };
        if real.starts_with("localhost/podman-pause:") {
            continue;
        }
        let unnamed = real.starts_with("<none>");
        let index = list.iter().position(|r| r.real == real).unwrap_or_else(|| {
            let name = if unnamed { format!("{}{id}", tr("sans nom ")) } else { short(real) };
            list.push(resource(name, None, if unnamed { id } else { real }.into()));
            ids.push(String::new());
            list.len() - 1
        });
        ids[index] = id.into();
        let day: Vec<&str> = created.get(..10).unwrap_or_default().split('-').collect();
        let r = &mut list[index];
        (r.exists, r.driver) = (true, size.into());
        r.info = if lang::en() { day.join("-") } else { day.into_iter().rev().collect::<Vec<_>>().join("/") };
    }

    for (file, text) in read_units() {
        let Some(name) = file.strip_suffix(".container") else { continue };
        let image = Unit::parse(&text).get("Container", "Image").pop().unwrap_or_default();
        if let Some(r) = list.iter_mut().find(|r| r.real == image || r.real == format!("{image}:latest")) {
            r.used_by.push(name.into());
        }
    }
    let format = "{{.Names}}\t{{.Image}}\t{{.ImageID}}\t{{index .Labels \"PODMAN_SYSTEMD_UNIT\"}}";
    for line in run("podman", &["ps", "-a", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, image, id, service] = f[..] else { continue };
        let name = service.strip_suffix(".service").unwrap_or(name);
        for (r, current) in list.iter_mut().zip(&ids) {
            let same = !current.is_empty() && id.starts_with(current.as_str());
            if same && !r.used_by.iter().any(|u| u == name) {
                r.used_by.push(name.into());
            }
            // Le conteneur tourne encore avec l'ancienne version.
            if !same && r.exists && r.real == image {
                r.note = if r.note.is_empty() { name.into() } else { format!("{}, {name}", r.note) };
            }
        }
    }
    for r in &mut list {
        r.used_by.sort();
    }
    Ok(list)
}

/// Images proposées dans les formulaires.
pub fn names() -> Result<Vec<String>, String> {
    Ok(list()?.into_iter().filter(|r| !r.name.starts_with(tr("sans nom "))).map(|r| r.real).collect())
}

/// Installe des programmes avec l'outil de la distribution de l'image.
fn install(packages: &str) -> String {
    format!(
        "RUN if command -v apk; then apk add --no-cache {packages}; \\\n    elif command -v apt-get; then apt-get update && apt-get install -y --no-install-recommends {packages} && rm -rf /var/lib/apt/lists/*; \\\n    elif command -v dnf; then dnf install -y {packages} && dnf clean all; \\\n    else echo '{}'; exit 1; fi\n",
        tr("Aucun outil pour installer des programmes dans cette image")
    )
}

/// Nom d'image valable pour un conteneur.
pub fn name_for(container: &str) -> String {
    let name = container.to_lowercase().replace(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit(), "-");
    name.trim_matches('-').into()
}

pub fn create(name: &str, base: &str, packages: &str) -> Result<(), String> {
    let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.ends_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(tr("Nom invalide : minuscules, chiffres et « - » seulement").into());
    }
    if recipe(name).exists() {
        return Err(t!("La recette {name} existe déjà", "The recipe {name} already exists"));
    }
    if base.is_empty() || base.ends_with('/') || base.contains(char::is_whitespace) {
        return Err(tr("Indiquez l'image de départ (F3 pour choisir)").into());
    }
    if !packages.chars().all(|c| c.is_ascii_alphanumeric() || " +-._:".contains(c)) {
        return Err(tr("Programmes : des noms séparés par des espaces").into());
    }
    let base = if base.contains('/') { base.into() } else { format!("docker.io/library/{base}") };
    let install = if packages.is_empty() { String::new() } else { format!("\n{}", install(packages)) };
    let text = t!(
        "# Recette de l'image localhost/{name}:latest\nFROM {base}\n{install}\n# Pour ajouter un fichier, placez-le à côté de cette recette :\n# COPY mon-fichier /chemin/dans/image\n",
        "# Recipe of the image localhost/{name}:latest\nFROM {base}\n{install}\n# To add a file, place it next to this recipe:\n# COPY my-file /path/in/image\n"
    );
    let path = recipe(name);
    fs::create_dir_all(dir().join(name)).and_then(|_| fs::write(path, text)).map_err(|e| e.to_string())
}

/// Fabrique la recette, ou télécharge l'image. fresh : reprend tout à zéro pour avoir les mises à jour.
pub fn build(r: &Resource, fresh: bool) -> Result<String, String> {
    if is_busy(&r.real) {
        return Err(t!("{} est déjà en cours", "{} is already in progress", r.name));
    }
    busy().push(r.real.clone());
    let result = (|| {
        let log = fs::File::create(log_path(&r.real))?;
        let mut command = Command::new("podman");
        match &r.file {
            Some(name) => {
                command.args(["build", "--label", "podcontrol=recette", "-t", &r.real]);
                if fresh {
                    // Une image faite ici n'existe sur aucun registre : « always » échouerait.
                    let local = fs::read_to_string(recipe(name))?.lines().any(|l| l.starts_with("FROM localhost/"));
                    command.args(["--no-cache", if local { "--pull=newer" } else { "--pull=always" }]);
                }
                command.arg(dir().join(name));
            }
            None => {
                command.args(["pull", &r.real]);
            }
        }
        command.stdin(std::process::Stdio::null()).stdout(log.try_clone()?).stderr(log).status()
    })();
    busy().retain(|b| *b != r.real);
    let done = if r.file.is_some() { tr("fabriquée") } else { tr("à jour") };
    match result {
        Ok(status) if status.success() => {
            // Anciennes versions de nos recettes, sauf celles encore utilisées.
            let _ = run("podman", &["image", "prune", "-f", "--filter", "label=podcontrol=recette"]);
            Ok(t!("Image {} {done} — F7 sur ses conteneurs pour l'utiliser", "Image {} {done} — F7 on its containers to use it", r.name))
        }
        Ok(_) => {
            let log = fs::read_to_string(log_path(&r.real)).unwrap_or_default();
            let error = log.lines().rev().find(|l| l.contains("rror")).unwrap_or(tr("échec")).trim();
            Err(t!("{}, échec (détail avec F8) : {error}", "{}, failed (F8 for details): {error}", r.name))
        }
        Err(e) => Err(format!("podman : {e}")),
    }
}

pub fn delete(target: &Resource) -> Result<String, String> {
    let r = list()?
        .into_iter()
        .find(|r| r.real == target.real)
        .ok_or_else(|| t!("{} n'existe plus", "{} no longer exists", target.name))?;
    if !r.used_by.is_empty() {
        return Err(t!("{} est utilisée par {}", "{} is used by {}", r.name, r.used_by.join(", ")));
    }
    if is_busy(&r.real) {
        return Err(t!("{} est en cours de fabrication", "{} is being built", r.name));
    }
    if r.exists {
        run("podman", &["rmi", &r.real])?;
    }
    if let Some(name) = &r.file {
        fs::remove_dir_all(dir().join(name)).map_err(|e| e.to_string())?;
    }
    Ok(t!("{} supprimée", "{} deleted", r.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_names() {
        assert_eq!(short("docker.io/library/nginx:alpine"), "nginx:alpine");
        assert_eq!(short("localhost/mon-app:latest"), "mon-app");
        assert_eq!(short("ghcr.io/a/b:1"), "ghcr.io/a/b:1");
    }

    #[test]
    fn refuses_bad_recipes() {
        for (name, base, packages) in [("Mon", "a", ""), ("a b", "a", ""), ("a", "", ""), ("a", "docker.io/library/", ""), ("a", "b", "x; rm")] {
            assert!(create(name, base, packages).is_err(), "{name}");
        }
    }
}
