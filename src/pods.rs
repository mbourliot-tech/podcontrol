//! Pods : groupes de conteneurs qui partagent le même réseau et se lancent ensemble.

use crate::backend::{Type, clear_killed, read_units, reload, remove_unit, run, service_state, stop};
use crate::quadlet::Unit;
use crate::resources::Resource;
use crate::timers;

/// Fichiers .pod du compte.
pub fn files() -> Vec<String> {
    let mut files: Vec<String> = read_units().into_iter().map(|(f, _)| f).filter(|f| f.ends_with(".pod")).collect();
    files.sort();
    files
}

pub fn list() -> Result<Vec<Resource>, String> {
    let units: Vec<(String, Unit)> = read_units().into_iter().map(|(f, text)| (f, Unit::parse(&text))).collect();
    let mut list = Vec::new();
    for file in files() {
        let Some((_, unit)) = units.iter().find(|(f, _)| *f == file) else { continue };
        let name = file.trim_end_matches(".pod").to_string();
        let service = unit.get("Pod", "ServiceName").pop().unwrap_or(format!("{name}-pod"));
        let service = format!("{service}.service");
        let mut used_by: Vec<String> = units
            .iter()
            .filter(|(_, u)| u.get("Container", "Pod").contains(&file))
            .map(|(f, _)| f.trim_end_matches(".container").to_string())
            .collect();
        used_by.sort();
        list.push(Resource {
            ty: Type::Pod,
            real: unit.get("Pod", "PodName").pop().unwrap_or(format!("systemd-{name}")),
            exists: false,
            driver: service_state(&run("systemctl", &["--user", "show", "-p", "LoadState,ActiveState,SubState", "--", &service])?),
            info: unit.get("Pod", "PublishPort").join(", "),
            used_by,
            note: service,
            file: Some(file),
            name,
        });
    }

    for line in run("podman", &["pod", "ps", "--format", "{{.Name}}\t{{.Status}}"])?.lines() {
        let Some((real, state)) = line.split_once('\t') else { continue };
        match list.iter_mut().find(|r| r.real == real) {
            Some(r) => r.exists = true,
            None => list.push(Resource {
                ty: Type::Pod,
                name: real.into(),
                file: None,
                real: real.into(),
                exists: true,
                driver: state.to_lowercase(),
                info: String::new(),
                used_by: Vec::new(),
                note: String::new(),
            }),
        }
    }

    let format = "{{.PodName}}\t{{.IsInfra}}\t{{.Names}}\t{{.Ports}}\t{{index .Labels \"PODMAN_SYSTEMD_UNIT\"}}";
    for line in run("podman", &["ps", "-a", "--format", format])?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [pod, infra, name, ports, service] = f[..] else { continue };
        let Some(r) = list.iter_mut().find(|r| r.real == pod) else { continue };
        if infra == "true" {
            r.info = ports.replace("0.0.0.0:", "");
        } else if service.is_empty() || r.file.is_none() {
            // Les autres sont déjà connus par leur fichier .container.
            r.used_by.push(name.into());
        }
    }
    Ok(list)
}

/// verb : start, stop ou restart ; agit sur tous les conteneurs du pod.
pub fn action(r: &Resource, verb: &str) -> Result<(), String> {
    if r.file.is_some() && verb == "stop" {
        stop(&r.note)?;
        return r.used_by.iter().try_for_each(|name| clear_killed(&format!("{name}.service")));
    }
    match r.file {
        Some(_) => run("systemctl", &["--user", "--no-block", verb, &r.note]),
        None => run("podman", &["pod", verb, &r.real]),
    }
    .map(|_| ())
}

pub fn delete(target: &Resource) -> Result<String, String> {
    // État relu maintenant : arrêter le pod arrêterait un conteneur ajouté entre-temps.
    let r = list()?
        .into_iter()
        .find(|r| r.real == target.real && r.file == target.file)
        .ok_or_else(|| t!("{} n'existe plus", "{} no longer exists", target.name))?;
    if !r.used_by.is_empty() {
        return Err(t!("{} contient {}", "{} contains {}", r.name, r.used_by.join(", ")));
    }
    if let Some(file) = &r.file {
        let timers = timers::using(&r.note);
        if !timers.is_empty() {
            return Err(t!("{} est lancé par le timer {}", "{} is started by the timer {}", r.name, timers.join(", ")));
        }
        if r.driver != "not-found" {
            run("systemctl", &["--user", "stop", &r.note])?;
        }
        remove_unit(file)?;
        reload()?;
    } else {
        run("podman", &["pod", "stop", &r.real])?;
        run("podman", &["pod", "rm", &r.real])?;
    }
    Ok(t!("{} supprimé", "{} deleted", r.name))
}
