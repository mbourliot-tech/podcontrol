//! Connexions aux registres d'images.
//!
//! Par défaut, "podman login" écrit dans un dossier vidé au redémarrage. On utilise
//! ~/.config/containers/auth.json, que Podman relit aussi, y compris pour les Quadlet.

use crate::lang::tr;
use crate::backend::{Type, config_dir, podman_with_input, read_units, run};
use crate::quadlet::Unit;
use crate::resources::Resource;
use std::path::PathBuf;
use std::{env, fs};

pub const DURABLE: &str = "durable";
const SESSION: &str = "session";

fn auth_file(kind: &str) -> PathBuf {
    if kind == DURABLE {
        return config_dir().join("auth.json");
    }
    PathBuf::from(env::var_os("XDG_RUNTIME_DIR").unwrap_or_default()).join("containers/auth.json")
}

fn registries(json: &str) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    value["auths"].as_object().map(|auths| auths.keys().cloned().collect()).unwrap_or_default()
}

pub fn list() -> Vec<Resource> {
    let images: Vec<(String, String)> = read_units()
        .into_iter()
        .flat_map(|(file, text)| {
            let unit = Unit::parse(&text);
            let label = file.strip_suffix(".container").unwrap_or(&file).to_string();
            let images = [unit.get("Container", "Image"), unit.get("Image", "Image")].concat();
            images.into_iter().map(move |image| (label.clone(), image))
        })
        .collect();
    let mut list = Vec::new();
    for kind in [DURABLE, SESSION] {
        let path = auth_file(kind);
        for name in registries(&fs::read_to_string(&path).unwrap_or_default()) {
            let authfile = format!("--authfile={}", path.display());
            let user = run("podman", &["login", "--get-login", &authfile, &name]).unwrap_or_default();
            let mut used_by: Vec<String> =
                images.iter().filter(|(_, i)| i.starts_with(&format!("{name}/"))).map(|(l, _)| l.clone()).collect();
            used_by.sort();
            list.push(Resource {
                ty: Type::Registry,
                real: name.clone(),
                name,
                file: None,
                exists: true,
                driver: kind.into(),
                info: user.trim().into(),
                used_by,
                note: String::new(),
            });
        }
    }
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// Vérifie les identifiants auprès du registre puis les enregistre. Peut durer 30 s.
pub fn login(registry: &str, user: &str, password: &str) -> Result<(), String> {
    fs::create_dir_all(config_dir()).map_err(|e| e.to_string())?;
    let authfile = format!("--authfile={}", auth_file(DURABLE).display());
    let user = format!("--username={user}");
    podman_with_input(&["login", &authfile, &user, "--password-stdin", registry], password)?;
    // Une connexion de session serait prioritaire sur celle qu'on vient d'enregistrer.
    if auth_file(SESSION).exists() {
        let session = format!("--authfile={}", auth_file(SESSION).display());
        let _ = run("podman", &["logout", &session, registry]);
    }
    Ok(())
}

pub fn logout(r: &Resource) -> Result<String, String> {
    let authfile = format!("--authfile={}", auth_file(&r.driver).display());
    run("podman", &["logout", &authfile, &r.name])?;
    Ok(t!("Déconnecté de {}", "Logged out of {}", r.name))
}

pub fn check(registry: &str, user: &str, password: &str) -> Result<(), String> {
    let valid = registry.starts_with(|c: char| c.is_ascii_alphanumeric())
        && registry.chars().all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c))
        && !registry.contains("://");
    if !valid {
        return Err(tr("Registre invalide : écrivez par exemple docker.io ou registre.local:5000, sans https://").into());
    }
    if user.is_empty() || password.is_empty() {
        return Err(tr("L'utilisateur et le mot de passe sont obligatoires").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_registry_names() {
        let json = r#"{"auths": {"docker.io": {"auth": "eA=="}, "ghcr.io/org": {}}}"#;
        assert_eq!(registries(json), ["docker.io", "ghcr.io/org"]);
        assert!(registries("").is_empty() && registries("{}").is_empty());
    }

    #[test]
    fn rejects_urls_and_options() {
        assert!(check("localhost:5000", "u", "p").is_ok());
        for bad in ["https://docker.io", "-x", "", "a b"] {
            assert!(check(bad, "u", "p").is_err(), "{bad}");
        }
    }
}
