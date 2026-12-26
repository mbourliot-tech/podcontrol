//! Modèles de conteneurs prêts à l'emploi, et ceux du dossier ~/.config/podcontrol/modeles.

use crate::lang::tr;
use crate::backend::{config_dir, run};
use crate::quadlet::Unit;
use std::fs;

const BUILTIN: [(&str, &str); 7] = [
    ("nginx", "[Unit]\nDescription=Serveur web nginx\n\n[Container]\nImage=docker.io/library/nginx:alpine\nPublishPort=8080:80\n"),
    (
        "mariadb",
        "[Unit]\nDescription=Base de données MariaDB\n\n[Container]\nImage=docker.io/library/mariadb:lts\nPublishPort=127.0.0.1:3306:3306\nVolume=mariadb-data:/var/lib/mysql\nSecret=mariadb-pass,type=env,target=MARIADB_ROOT_PASSWORD\n",
    ),
    (
        "postgres",
        "[Unit]\nDescription=Base de données PostgreSQL\n\n[Container]\nImage=docker.io/library/postgres:17-alpine\nPublishPort=127.0.0.1:5432:5432\nVolume=postgres-data:/var/lib/postgresql/data\nSecret=postgres-pass,type=env,target=POSTGRES_PASSWORD\n",
    ),
    (
        "redis",
        "[Unit]\nDescription=Cache Redis\n\n[Container]\nImage=docker.io/library/redis:7-alpine\nPublishPort=127.0.0.1:6379:6379\nVolume=redis-data:/data\n",
    ),
    ("adminer", "[Unit]\nDescription=Interface web pour bases de données\n\n[Container]\nImage=docker.io/library/adminer:latest\nPublishPort=8081:8080\n"),
    (
        "uptime-kuma",
        "[Unit]\nDescription=Surveillance de sites web\n\n[Container]\nImage=docker.io/louislam/uptime-kuma:1\nPublishPort=3001:3001\nVolume=uptime-kuma-data:/app/data\n",
    ),
    (
        "vaultwarden",
        "[Unit]\nDescription=Gestionnaire de mots de passe (à placer derrière du HTTPS)\n\n[Container]\nImage=docker.io/vaultwarden/server:latest\nPublishPort=127.0.0.1:8082:80\nVolume=vaultwarden-data:/data\n",
    ),
];

const COMMON: &str = "\n[Service]\nRestart=on-failure\nTimeoutStartSec=900\n\n[Install]\nWantedBy=default.target\n";

/// Nom et contenu de chaque modèle.
pub fn all() -> Vec<(String, String)> {
    let mut models: Vec<(String, String)> =
        BUILTIN
            .iter()
            .map(|(name, text)| {
                let description = text.lines().find_map(|l| l.strip_prefix("Description=")).unwrap_or_default();
                (name.to_string(), format!("{}{COMMON}", text.replace(description, tr(description))))
            })
            .collect();
    let dir = config_dir().with_file_name("podcontrol").join("modeles");
    let mut own: Vec<(String, String)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?.strip_suffix(".container")?.to_string();
            Some((name, fs::read_to_string(e.path()).ok()?))
        })
        .collect();
    own.sort();
    models.extend(own);
    models
}

/// Secrets cités par un conteneur mais absents chez Podman : il ne pourrait pas démarrer.
pub fn missing_secrets(text: &str) -> Vec<String> {
    let mut missing: Vec<String> = Unit::parse(text)
        .get("Container", "Secret")
        .iter()
        .filter_map(|s| s.split(',').next().map(str::to_string))
        .filter(|name| run("podman", &["secret", "inspect", name]).is_err())
        .collect();
    missing.dedup();
    missing
}
