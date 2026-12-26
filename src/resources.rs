//! Volumes, réseaux et secrets : fichiers Quadlet et objets existants chez Podman.

use crate::lang::tr;
use crate::backend::{Type, read_units, reload, remove_unit, run};
use crate::quadlet::Unit;
use crate::{images, pods, registries, timers};

#[derive(Clone)]
pub struct Resource {
    pub ty: Type,
    pub name: String,
    /// Fichier Quadlet, ou None si l'objet a été créé à la main.
    pub file: Option<String>,
    /// Nom chez Podman.
    pub real: String,
    /// Quadlet ne crée l'objet qu'au premier lancement d'un conteneur qui l'utilise.
    pub exists: bool,
    pub driver: String,
    /// Dossier du volume, sous-réseau, ou date de modification du secret.
    pub info: String,
    pub used_by: Vec<String>,
    /// Horaires d'un timer.
    pub note: String,
}

impl Resource {
    /// Réseau fourni par Podman, impossible à supprimer.
    pub fn is_builtin(&self) -> bool {
        self.ty == Type::Network && self.real == "podman"
    }
}

struct Container {
    label: String,
    volumes: String,
    networks: String,
    /// Commande de création en JSON : Podman n'indique pas ailleurs les secrets passés en variable.
    command: String,
}

fn containers() -> Result<Vec<Container>, String> {
    let ids = run("podman", &["ps", "-aq"])?;
    if ids.trim().is_empty() {
        return Ok(Vec::new());
    }
    let format = "{{.Name}}\t{{index .Config.Labels \"PODMAN_SYSTEMD_UNIT\"}}\t{{range .Mounts}}{{.Name}} {{end}}\t{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}\t{{json .Config.CreateCommand}}\t{{.IsInfra}}";
    let mut args = vec!["container", "inspect", "--format", format];
    args.extend(ids.split_whitespace());
    let out = run("podman", &args)?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let [name, unit, volumes, networks, command, infra] = f[..] else { return None };
            let label = unit.strip_suffix(".service").unwrap_or(name);
            // Le réseau d'un pod est porté par son conteneur technique.
            let label = match label.strip_suffix("-pod") {
                Some(pod) if infra == "true" => format!("{pod}.pod"),
                _ => label.into(),
            };
            Some(Container {
                label,
                volumes: volumes.into(),
                networks: networks.into(),
                command: command.into(),
            })
        })
        .collect())
}

/// Le texte d'un fichier Quadlet cite-t-il ce volume ou ce réseau ?
fn refers(text: &str, target: &str) -> bool {
    let needle = format!("={target}");
    text.lines().map(str::trim).filter(|l| !l.starts_with(['#', ';'])).any(|line| {
        line.match_indices(&needle).any(|(i, _)| {
            line[i + needle.len()..].chars().next().is_none_or(|c| ":, ".contains(c))
        })
    })
}

/// Le fichier utilise-t-il ce secret ? (Secret=nom,type=env,target=X)
fn uses_secret(text: &str, name: &str) -> bool {
    let unit = Unit::parse(text);
    ["Container", "Build"]
        .iter()
        .flat_map(|section| unit.get(section, "Secret"))
        .any(|value| value.split(',').next() == Some(name))
}

fn command_uses_secret(json: &str, name: &str) -> bool {
    ["\"--secret\",\"", "\"--secret="].iter().any(|option| {
        json.split(option).skip(1).any(|rest| rest.split(['"', ',']).next() == Some(name))
    })
}

pub fn list(ty: Type) -> Result<Vec<Resource>, String> {
    if ty == Type::Registry {
        return Ok(registries::list());
    }
    if ty == Type::Timer {
        return timers::list();
    }
    if ty == Type::Pod {
        return pods::list();
    }
    if ty == Type::Image {
        return images::list();
    }
    let (command, format, section, name_key) = match ty {
        Type::Network => ("network", "{{.Name}}\t{{.Driver}}\t{{range .Subnets}}{{.Subnet}} {{end}}", "Network", "NetworkName"),
        Type::Secret => ("secret", "{{.Name}}\t{{.Driver}}\t{{.UpdatedAt}}", "", ""),
        _ => ("volume", "{{.Name}}\t{{.Driver}}\t{{.Mountpoint}}", "Volume", "VolumeName"),
    };
    let units = read_units();
    let suffix = format!(".{}", ty.ext());
    let mut list: Vec<Resource> = units
        .iter()
        .filter_map(|(file, text)| {
            let name = file.strip_suffix(&suffix)?;
            let real = Unit::parse(text).get(section, name_key).pop().unwrap_or(format!("systemd-{name}"));
            Some(Resource {
                ty,
                name: name.into(),
                file: Some(file.clone()),
                real,
                exists: false,
                driver: String::new(),
                info: String::new(),
                used_by: Vec::new(),
                note: String::new(),
            })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));

    for line in run("podman", &[command, "ls", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [real, driver, info] = f[..] else { continue };
        let index = list.iter().position(|r| r.real == real).unwrap_or_else(|| {
            list.push(Resource {
                ty,
                name: real.into(),
                file: None,
                real: real.into(),
                exists: true,
                driver: String::new(),
                info: String::new(),
                used_by: Vec::new(),
                note: String::new(),
            });
            list.len() - 1
        });
        let r = &mut list[index];
        (r.exists, r.driver, r.info) = (true, driver.into(), info.trim().into());
    }

    // Un conteneur peut disparaître entre la liste et l'inspection : on réessaie une fois.
    let containers = containers().or_else(|_| containers())?;
    for r in &mut list {
        let mut users: Vec<String> = units
            .iter()
            .filter(|(file, text)| {
                if ty == Type::Secret {
                    return uses_secret(text, &r.real);
                }
                Some(file) != r.file.as_ref()
                    && (refers(text, &r.real) || r.file.as_ref().is_some_and(|f| refers(text, f)))
            })
            .map(|(file, _)| file.strip_suffix(".container").unwrap_or(file).to_string())
            .collect();
        for c in &containers {
            let used = match ty {
                Type::Network => c.networks.split(' ').any(|n| n == r.real),
                Type::Secret => command_uses_secret(&c.command, &r.real),
                _ => c.volumes.split(' ').any(|n| n == r.real),
            };
            if used && !users.contains(&c.label) {
                users.push(c.label.clone());
            }
        }
        r.used_by = users;
    }
    Ok(list)
}

/// Valeurs proposées par F3 dans un formulaire.
pub fn choices(ty: Type) -> Result<Vec<String>, String> {
    match ty {
        Type::Container => return Ok(timers::services()),
        Type::Pod => return Ok(pods::files()),
        Type::Image => return images::names(),
        Type::Timer => return Ok(timers::SCHEDULES.map(|s| tr(s).into()).to_vec()),
        _ => {}
    }
    let mut names: Vec<String> = list(ty)?.into_iter().map(|r| r.file.unwrap_or(r.real)).collect();
    if ty == Type::Network {
        names.extend(["pasta", "host", "none"].map(String::from));
    }
    Ok(names)
}

/// Supprime le fichier Quadlet et l'objet Podman ; pour un volume, l'objet seulement si
/// erase_data est vrai.
pub fn delete(target: &Resource, erase_data: bool) -> Result<String, String> {
    if target.ty == Type::Registry {
        return registries::logout(target);
    }
    if target.ty == Type::Timer {
        return timers::delete(target);
    }
    if target.ty == Type::Pod {
        return pods::delete(target);
    }
    if target.ty == Type::Image {
        return images::delete(target);
    }
    // État relu maintenant : arrêter le service d'un élément utilisé arrêterait ses conteneurs.
    let r = list(target.ty)?
        .into_iter()
        .find(|r| r.real == target.real && r.file == target.file)
        .ok_or_else(|| t!("{} n'existe plus", "{} no longer exists", target.name))?;
    if !r.used_by.is_empty() {
        return Err(t!("{} est utilisé par {}", "{} is used by {}", r.name, r.used_by.join(", ")));
    }
    if r.exists && (erase_data || r.ty != Type::Volume) {
        run("podman", &[r.ty.ext(), "rm", &r.real])?;
    }
    if let Some(file) = &r.file {
        let section = if r.ty == Type::Network { "Network" } else { "Volume" };
        let text = crate::backend::read_unit(file)?;
        let service = Unit::parse(&text).get(section, "ServiceName").pop();
        let service = service.unwrap_or(format!("{}-{}", r.name, r.ty.ext()));
        // Échoue si le service n'a jamais été chargé, ce qui est sans conséquence.
        let _ = run("systemctl", &["--user", "stop", &format!("{service}.service")]);
        remove_unit(file)?;
        reload()?;
    }
    Ok(match (r.ty, erase_data, r.exists) {
        (Type::Volume, true, _) => t!("{} et ses données supprimés", "{} and its data deleted", r.name),
        (Type::Volume, false, true) => t!("{} supprimé, données conservées dans {}", "{} deleted, data kept in {}", r.name, r.real),
        _ => t!("{} supprimé", "{} deleted", r.name),
    })
}

#[cfg(test)]
mod tests {
    use super::{command_uses_secret, refers, uses_secret};

    #[test]
    fn finds_secrets_in_create_command() {
        let json = r#"["podman","run","--secret","db,type=env","--secret=cert","-e","X=non","img"]"#;
        assert!(command_uses_secret(json, "db") && command_uses_secret(json, "cert"));
        assert!(!command_uses_secret(json, "d") && !command_uses_secret(json, "non"));
    }

    #[test]
    fn finds_secrets_by_exact_name() {
        let text = "[Container]\nSecret=db,type=env,target=DB\nSecret=cert\nEnvironment=X=autre\n";
        assert!(uses_secret(text, "db") && uses_secret(text, "cert"));
        assert!(!uses_secret(text, "d") && !uses_secret(text, "autre") && !uses_secret(text, "env"));
    }

    #[test]
    fn finds_exact_references_only() {
        let text = "Volume=data.volume:/d\n#Volume=old.volume:/o\nMount=type=volume,source=m.volume,destination=/m\nNetwork=lan.network\n";
        for used in ["data.volume", "m.volume", "lan.network"] {
            assert!(refers(text, used), "{used}");
        }
        for unused in ["old.volume", "ata.volume", "data.vol", "lan"] {
            assert!(!refers(text, unused), "{unused}");
        }
    }
}
