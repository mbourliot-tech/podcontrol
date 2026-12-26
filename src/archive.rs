//! Export et import de la configuration du compte dans une archive tar.gz.

use crate::lang::tr;
use crate::backend::{config_dir, reload, run};
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Dossiers de ~/.config repris dans l'archive. Ni secrets ni identifiants de registre.
const PARTS: [&str; 5] = ["containers/systemd", "containers/files", "containers/images", "systemd/user", "podcontrol"];
/// Contient une adresse confidentielle.
const PRIVATE: &str = "podcontrol/alertes.conf";

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn root() -> PathBuf {
    config_dir().parent().map(Path::to_path_buf).unwrap_or_default()
}

pub fn export(host: &str) -> Result<String, String> {
    let date = run("date", &["+%Y-%m-%d-%H%M%S"])?;
    let user = env::var("USER").unwrap_or_default();
    let name = format!("podcontrol-{user}-{host}-{}.tar.gz", date.trim());
    let path = home().join(&name);
    let root = root();
    let parts: Vec<&str> = PARTS.into_iter().filter(|p| root.join(p).is_dir()).collect();
    if parts.is_empty() {
        return Err(tr("Rien à exporter").into());
    }
    // Les fichiers peuvent contenir des mots de passe en clair dans leurs variables.
    let script = "umask 077; out=$1 root=$2 skip=$3; shift 3; exec tar -czf \"$out\" -C \"$root\" --exclude=\"$skip\" --exclude='*.wants' --exclude='podcontrol-collecte.*' -- \"$@\"";
    let (path, root) = (path.to_string_lossy(), root.to_string_lossy());
    let mut args = vec!["-c", script, "bash", &path, &root, PRIVATE];
    args.extend(parts);
    run("bash", &args)?;
    Ok(t!("Exporté dans ~/{name} — sans les secrets ni les données des volumes", "Exported to ~/{name} — without secrets or volume data"))
}

/// Fichiers d'un dossier, sans suivre les liens.
fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(&entry.path(), found),
            Ok(t) if t.is_file() => found.push(entry.path()),
            _ => {}
        }
    }
}

/// Ajoute le contenu de l'archive. Un fichier déjà présent n'est jamais remplacé.
pub fn import(source: &str) -> Result<String, String> {
    let path = source.strip_prefix("~/").map_or(PathBuf::from(source), |rest| home().join(rest));
    if !path.is_file() {
        return Err(t!("{source} : fichier introuvable", "{source}: file not found"));
    }
    let root = root();
    let tmp = root.join(format!("podcontrol-import-{}", std::process::id()));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        run("tar", &["-xzf", &path.to_string_lossy(), "-C", &tmp.to_string_lossy(), "--no-same-owner"])
            .map_err(|_| t!("{source} n'est pas une archive de podcontrol", "{source} is not a podcontrol archive"))?;
        let mut files = Vec::new();
        for part in PARTS {
            walk(&tmp.join(part), &mut files);
        }
        if files.is_empty() {
            return Err(t!("{source} n'est pas une archive de podcontrol", "{source} is not a podcontrol archive"));
        }
        let (mut added, mut kept, mut timers) = (0, Vec::new(), Vec::new());
        for file in files {
            let Ok(relative) = file.strip_prefix(&tmp) else { continue };
            let to = root.join(relative);
            if to.exists() {
                if fs::read(&to).ok() != fs::read(&file).ok() {
                    kept.push(relative.file_name().unwrap_or_default().to_string_lossy().into_owned());
                }
                continue;
            }
            fs::create_dir_all(to.with_file_name("")).and_then(|_| fs::copy(&file, &to)).map_err(|e| e.to_string())?;
            added += 1;
            if relative.starts_with("systemd/user") && to.extension().is_some_and(|e| e == "timer") {
                timers.push(relative.file_name().unwrap_or_default().to_string_lossy().into_owned());
            }
        }
        let files_dir = root.join("containers/files");
        if files_dir.is_dir() {
            run("chmod", &["700", &files_dir.to_string_lossy()])?;
        }
        reload()?;
        let mut text = t!("Fichiers ajoutés : {added}", "Files added: {added}");
        if !kept.is_empty() {
            text += &t!(" ; déjà là, gardés : {}", "; already there, kept: {}", kept.join(", "));
        }
        if !timers.is_empty() {
            text += &t!(" ; à activer : {}", "; to enable: {}", timers.join(", "));
        }
        Ok(text)
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}
