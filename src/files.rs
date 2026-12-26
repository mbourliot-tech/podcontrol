//! Fichiers d'un conteneur gardés sur le serveur et reliés par une ligne Volume= :
//! leurs modifications survivent quand Quadlet recrée le conteneur.

use crate::lang::tr;
use crate::backend::{self, Item, run};
use crate::images;
use crate::quadlet::Unit;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[derive(Clone)]
pub struct Link {
    pub host: PathBuf,
    /// Chemin dans le conteneur.
    pub target: String,
}

fn home() -> String {
    env::var("HOME").unwrap_or_default()
}

fn dir(name: &str) -> PathBuf {
    backend::config_dir().join("files").join(name)
}

/// Sépare « hôte:conteneur[:options] » si l'hôte est un chemin.
fn parse(volume: &str) -> Option<Link> {
    let mut parts = volume.split(':');
    let (host, target) = (parts.next()?, parts.next()?);
    let host = match host.strip_prefix("%h") {
        Some(rest) => PathBuf::from(home() + rest),
        None if host.starts_with('/') => host.into(),
        None if host.starts_with('.') => backend::units_dir().join(host),
        None => return None,
    };
    Some(Link { host, target: target.into() })
}

fn unit_file(item: &Item) -> String {
    format!("{}.container", item.name)
}

pub fn list(item: &Item) -> Result<Vec<Link>, String> {
    let unit = Unit::parse(&backend::read_unit(&unit_file(item))?);
    Ok(unit.get("Container", "Volume").iter().filter_map(|v| parse(v)).filter(|l| l.host.is_file()).collect())
}

/// Chemins proposés pour compléter celui qui est tapé.
pub fn browse(item: &Item, typed: &str) -> Result<Vec<String>, String> {
    let dir = &typed[..typed.rfind('/').map_or(0, |i| i + 1)];
    let dir = if dir.is_empty() { "/" } else { dir };
    if !matches!(item.state.as_str(), "active" | "running") {
        return Err(t!("Lancez {} pour parcourir ses fichiers, ou tapez le chemin", "Start {} to browse its files, or type the path", item.name));
    }
    let out = run("podman", &["exec", "--user", "0", &item.container, "ls", "-1Ap", "--", dir])?;
    // Le dossier parent en premier, pour pouvoir remonter.
    let parent = dir.trim_end_matches('/').rfind('/').map(|i| dir[..=i].to_string());
    Ok(parent.into_iter().chain(out.lines().map(|l| format!("{dir}{l}"))).collect())
}

fn check_target(target: &str) -> Result<(), String> {
    let valid = target.starts_with('/')
        && !target.ends_with('/')
        && !target.split('/').any(|p| p == "..")
        && !target.contains(|c: char| c.is_whitespace() || c.is_control() || ":%\\\"'".contains(c));
    if valid { Ok(()) } else { Err(tr("Indiquez un chemin complet vers un fichier, par exemple /etc/nginx/nginx.conf").into()) }
}

/// Copie un fichier du conteneur, ou de son image s'il est arrêté. Renvoie false s'il n'existe pas.
fn fetch(item: &Item, target: &str, to: &Path) -> Result<bool, String> {
    let to = to.to_string_lossy();
    let copy = |container: &str| match run("podman", &["cp", &format!("{container}:{target}"), &to]) {
        Ok(_) => Ok(true),
        Err(e) if e.contains("could not be found") => Ok(false),
        Err(e) => Err(e),
    };
    if !item.container.is_empty() {
        return copy(&item.container);
    }
    let id = run("podman", &["create", "--pull=never", &item.image, "true"])
        .map_err(|_| t!("Image pas encore téléchargée : lancez {} une première fois", "Image not downloaded yet: start {} once", item.name))?;
    let result = copy(id.trim());
    let _ = run("podman", &["rm", id.trim()]);
    result
}

/// Garde une ancienne copie plutôt que de l'écraser.
fn set_aside(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let mut old = path.as_os_str().to_owned();
    old.push(".ancien");
    fs::rename(path, old).map_err(|e| e.to_string())
}

/// Relie un fichier au conteneur. Son contenu vient de source (sur le serveur) ou, à défaut,
/// du conteneur ; il est vide si le fichier n'existe pas encore.
pub fn add(item: &Item, target: &str, source: &str) -> Result<Link, String> {
    check_target(target)?;
    let file = unit_file(item);
    let mut unit = Unit::parse(&backend::read_unit(&file)?);
    let mut volumes = unit.get("Container", "Volume");
    if volumes.iter().any(|v| v.split(':').nth(1) == Some(target)) {
        return Err(t!("{target} est déjà relié à ce conteneur", "{target} is already linked to this container"));
    }

    let root = dir(&item.name);
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    // Dossier fermé aux autres comptes : ses fichiers peuvent rester lisibles pour le conteneur.
    run("chmod", &["700", &root.to_string_lossy()])?;
    let tmp = root.join(".nouveau");
    let _ = fs::remove_dir_all(&tmp).or_else(|_| fs::remove_file(&tmp));
    if source.is_empty() {
        if !fetch(item, target, &tmp)? {
            fs::write(&tmp, "").map_err(|e| e.to_string())?;
        }
    } else {
        let path = source.strip_prefix('~').map_or(source.to_string(), |rest| home() + rest);
        fs::copy(&path, &tmp).map_err(|e| format!("{source} : {e}"))?;
    }
    if tmp.is_dir() {
        let _ = fs::remove_dir_all(&tmp);
        return Err(t!("{target} est un dossier : choisissez un fichier", "{target} is a folder: choose a file"));
    }
    // Le programme du conteneur ne tourne pas toujours avec le propriétaire du fichier.
    run("chmod", &["a+r,u+w", &tmp.to_string_lossy()])?;

    let host = root.join(&target[1..]);
    if let Some(parent) = host.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    set_aside(&host)?;
    fs::rename(&tmp, &host).map_err(|e| e.to_string())?;
    let shown = host.to_string_lossy();
    let shown = shown.strip_prefix(&home()).map_or(shown.to_string(), |rest| format!("%h{rest}"));
    volumes.push(format!("{shown}:{target}"));
    unit.set("Container", "Volume", &volumes);
    backend::save(&file, &unit.text())?;
    Ok(Link { host, target: target.into() })
}

/// Le conteneur retrouve le fichier de son image ; la copie modifiée est mise de côté.
pub fn remove(item: &Item, link: &Link) -> Result<(), String> {
    let file = unit_file(item);
    let mut unit = Unit::parse(&backend::read_unit(&file)?);
    let mut volumes = unit.get("Container", "Volume");
    volumes.retain(|v| parse(v).is_none_or(|l| l.target != link.target || l.host != link.host));
    unit.set("Container", "Volume", &volumes);
    backend::save(&file, &unit.text())?;
    if link.host.starts_with(dir(&item.name)) { set_aside(&link.host) } else { Ok(()) }
}

/// Met les fichiers reliés dans une image propre au conteneur, puis recrée celui-ci avec elle.
/// En cas d'échec, le conteneur garde son image et ses liens.
pub fn bake(item: &Item) -> Result<String, String> {
    let file = unit_file(item);
    let unit = Unit::parse(&backend::read_unit(&file)?);
    let volumes = unit.get("Container", "Volume");
    let links = own_links(&item.name, &volumes);
    if links.is_empty() {
        return Err(tr("Aucun fichier à valider").into());
    }
    if let Some((target, volume)) = hidden(&links, &volumes) {
        return Err(t!("Le volume {volume} cacherait ce fichier, gardez-le relié : {target}", "The volume {volume} would hide this file, keep it linked: {target}"));
    }
    let base = unit.get("Container", "Image").pop().unwrap_or_default();
    if base.ends_with(".image") || base.ends_with(".build") {
        return Err(t!("{base} est géré par Quadlet : indiquez une image classique dans le conteneur", "{base} is managed by Quadlet: set a regular image in the container"));
    }
    let name = images::name_for(&item.name);
    let real = format!("localhost/{name}:latest");
    // Déjà validé une fois : on complète sa recette.
    let created = base != real && format!("{base}:latest") != real;
    if created {
        images::create(&name, &base, "")?;
    }
    let recipe = images::recipe(&name);
    let before = fs::read_to_string(&recipe).map_err(|e| t!("Recette {name} : {e}", "Recipe {name}: {e}"))?;
    let result = (|| {
        let mut text = before.clone();
        for link in &links {
            let source = format!("fichiers{}", link.target);
            let copy = recipe.with_file_name(&source);
            if let Some(parent) = copy.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(&link.host, copy).map_err(|e| e.to_string())?;
            let line = format!("COPY {}", serde_json::json!([source, link.target]));
            if !text.lines().any(|l| l == line) {
                text = format!("{}\n{line}\n", text.trim_end());
            }
        }
        fs::write(&recipe, text).map_err(|e| e.to_string())?;
        let image = images::list()?.into_iter().find(|r| r.real == real).ok_or(tr("Recette introuvable"))?;
        images::build(&image, false)?;
        // Relu : le fichier a pu changer pendant la fabrication.
        let mut unit = Unit::parse(&backend::read_unit(&file)?);
        let mut volumes = unit.get("Container", "Volume");
        volumes.retain(|v| parse(v).is_none_or(|l| links.iter().all(|k| k.target != l.target || k.host != l.host)));
        unit.set("Container", "Volume", &volumes);
        unit.set("Container", "Image", std::slice::from_ref(&real));
        backend::save(&file, &unit.text())
    })();
    if let Err(e) = result {
        let _ = if created { fs::remove_dir_all(recipe.with_file_name("")) } else { fs::write(&recipe, before) };
        return Err(t!("{} inchangé. {}", "{} unchanged. {}", item.name, e.replace(tr(" (détail avec F8)"), "")));
    }
    for link in &links {
        set_aside(&link.host)?;
    }
    // Un conteneur arrêté le reste.
    run("systemctl", &["--user", "try-restart", &item.service])?;
    Ok(t!("{} validé avec l'image {real}", "{} confirmed with the image {real}", item.name))
}

/// Fichiers reliés par podcontrol, sans les volumes ajoutés à la main.
fn own_links(name: &str, volumes: &[String]) -> Vec<Link> {
    volumes.iter().filter_map(|v| parse(v)).filter(|l| l.host.starts_with(dir(name)) && l.host.is_file()).collect()
}

/// Premier fichier placé dans un autre volume du conteneur.
fn hidden(links: &[Link], volumes: &[String]) -> Option<(String, String)> {
    let targets: Vec<&str> = volumes.iter().map(|v| v.split(':').nth(1).unwrap_or(v).trim_end_matches('/')).collect();
    links.iter().find_map(|l| {
        let volume = targets.iter().find(|t| l.target.strip_prefix(**t).is_some_and(|rest| rest.starts_with('/')))?;
        Some((l.target.clone(), volume.to_string()))
    })
}

/// « /home/compte/x » devient « ~/x ».
pub fn short(path: &Path) -> String {
    let path = path.to_string_lossy();
    path.strip_prefix(&home()).map_or(path.to_string(), |rest| format!("~{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_host_paths() {
        assert_eq!(parse("/srv/a.conf:/etc/a.conf:ro").unwrap().target, "/etc/a.conf");
        assert!(parse("%h/a:/b").unwrap().host.ends_with("a"));
        assert!(parse("data.volume:/data").is_none() && parse("/anonyme").is_none());
    }

    #[test]
    fn finds_files_hidden_by_a_volume() {
        let links = [Link { host: "/h".into(), target: "/data/a.conf".into() }];
        let hides = |v: &str| hidden(&links, &[v.to_string(), "/h:/data/a.conf".into()]).is_some();
        assert!(hides("d.volume:/data") && hides("d.volume:/data/:Z") && hides("/data"));
        assert!(!hides("d.volume:/dat") && !hides("d.volume:/data/a.conf.d"));
    }

    #[test]
    fn refuses_unsafe_targets() {
        assert!(check_target("/etc/nginx/nginx.conf").is_ok());
        for bad in ["etc/a", "/etc/", "/a/../b", "/a:b", "/a b", "/a%h", ""] {
            assert!(check_target(bad).is_err(), "{bad}");
        }
    }
}
