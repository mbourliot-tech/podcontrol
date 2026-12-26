//! Timers systemd du compte, qui lancent le service d'un conteneur à heure fixe.
//!
//! Ils sont dans ~/.config/systemd/user : ce ne sont pas des fichiers Quadlet.

use crate::lang::tr;
use crate::backend::{Type, config_dir, read_units, reload, remove_unit, run, service_name};
use crate::quadlet::Unit;
use crate::resources::Resource;
use crate::watch;
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

pub const INVALID: &str = "invalide";

/// Horaires proposés avec F3 ; seul ce qui précède le tiret est gardé.
pub const SCHEDULES: [&str; 5] = [
    "*-*-* 03:00  — chaque nuit à 3 h",
    "hourly  — toutes les heures",
    "*:0/15  — toutes les 15 minutes",
    "Mon *-*-* 08:00  — chaque lundi à 8 h",
    "*-*-01 04:00  — le 1er du mois à 4 h",
];

pub fn dir() -> PathBuf {
    config_dir().with_file_name("systemd").join("user")
}

fn show(unit: &str, properties: &str) -> Result<String, String> {
    run("systemctl", &["--user", "show", "-p", properties, "--", unit])
}

fn prop<'a>(output: &'a str, key: &str) -> &'a str {
    output.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).unwrap_or("")
}

/// « Sat 2026-12-26 03:00:00 CET » devient « 26/12 03:00 ».
fn short_date(date: &str) -> String {
    let mut words = date.split_whitespace().skip(1);
    let (Some(day), Some(time)) = (words.next(), words.next()) else { return String::new() };
    let day: Vec<&str> = day.split('-').collect();
    let [_, month, day] = day[..] else { return String::new() };
    t!("{day}/{month} {}", "{month}-{day} {}", time.get(..5).unwrap_or(time))
}

fn target(name: &str, unit: &Unit) -> String {
    unit.get("Timer", "Unit").pop().unwrap_or(format!("{name}.service"))
}

fn files() -> Vec<(String, Unit)> {
    let Ok(dir) = fs::read_dir(dir()) else { return Vec::new() };
    let mut files: Vec<_> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?.strip_suffix(".timer")?.to_string();
            // La surveillance se règle dans l'écran des alertes.
            if name == watch::UNIT {
                return None;
            }
            Some((name, Unit::parse(&fs::read_to_string(e.path()).ok()?)))
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn last_run(service: &str, last_trigger: &str) -> Result<String, String> {
    let s = show(service, "ActiveState,Result,ExecMainStatus,ExecMainStartTimestamp")?;
    let start = short_date(prop(&s, "ExecMainStartTimestamp"));
    Ok(match (prop(&s, "ActiveState"), prop(&s, "Result")) {
        ("active" | "activating", _) => tr("en cours").into(),
        // systemd oublie le résultat au redémarrage, mais pas toujours la date.
        _ if start.is_empty() && last_trigger.is_empty() => tr("jamais").into(),
        _ if start.is_empty() => short_date(last_trigger),
        (_, "success") => t!("{start} réussi", "{start} succeeded"),
        _ => t!("{start} échec ({})", "{start} failed ({})", prop(&s, "ExecMainStatus")),
    })
}

fn next_run(timer: &str) -> String {
    if prop(timer, "LoadState") != "loaded" {
        return INVALID.into();
    }
    let date = short_date(prop(timer, "NextElapseUSecRealtime"));
    match prop(timer, "NextElapseUSecMonotonic") {
        _ if prop(timer, "ActiveState") != "active" => "-".into(),
        _ if !date.is_empty() => date,
        "" | "0" | "infinity" => "-".into(),
        after_boot => format!("boot + {after_boot}"),
    }
}

const PROPERTIES: &str = "LoadState,ActiveState,NextElapseUSecRealtime,NextElapseUSecMonotonic,LastTriggerUSec";

pub fn list() -> Result<Vec<Resource>, String> {
    files()
        .into_iter()
        .map(|(name, unit)| {
            let file = format!("{name}.timer");
            let service = target(&name, &unit);
            let timer = show(&file, PROPERTIES)?;
            let mut schedule = unit.get("Timer", "OnCalendar");
            schedule.extend(unit.get("Timer", "OnBootSec").iter().map(|d| t!("{d} après le boot", "{d} after boot")));
            Ok(Resource {
                ty: Type::Timer,
                file: Some(file),
                exists: prop(&timer, "ActiveState") == "active",
                driver: last_run(&service, prop(&timer, "LastTriggerUSec"))?,
                info: next_run(&timer),
                used_by: vec![service.strip_suffix(".service").unwrap_or(&service).into()],
                real: service,
                note: schedule.join(", "),
                name,
            })
        })
        .collect()
}

/// Timers qui lancent ce service.
pub fn using(service: &str) -> Vec<String> {
    files().into_iter().filter(|(name, unit)| target(name, unit) == service).map(|(name, _)| name).collect()
}

/// Services des conteneurs Quadlet du compte.
pub fn services() -> Vec<String> {
    let mut services: Vec<String> = read_units()
        .iter()
        .filter_map(|(file, text)| Some(service_name(file.strip_suffix(".container")?, &Unit::parse(text))))
        .collect();
    services.sort();
    services
}

fn validate(file: &str, content: &str) -> Result<(), String> {
    let unit = Unit::parse(content);
    let service = target(file.strip_suffix(".timer").unwrap_or(file), &unit);
    let times = unit.get("Timer", "OnCalendar");
    if times.is_empty() && unit.get("Timer", "OnBootSec").is_empty() && !content.contains("Sec=") {
        return Err(tr("Indiquez un horaire ou un délai après le boot").into());
    }
    for time in &times {
        if run("systemd-analyze", &["calendar", "--", time]).is_err() {
            return Err(t!("Horaire incompris : {time} (F3 propose des exemples)", "Schedule not understood: {time} (F3 offers examples)"));
        }
    }
    if prop(&show(&service, "LoadState")?, "LoadState") != "loaded" {
        return Err(t!("{service} n'existe pas : choisissez un conteneur avec F3", "{service} does not exist: choose a container with F3"));
    }

    let runtime = env::var("XDG_RUNTIME_DIR").map_err(|_| tr("XDG_RUNTIME_DIR absent"))?;
    let tmp = PathBuf::from(runtime).join(format!("podcontrol-{}", std::process::id()));
    let result = (|| {
        fs::create_dir_all(&tmp)?;
        fs::write(tmp.join(file), content)?;
        Command::new("systemd-analyze").args(["--user", "verify"]).arg(tmp.join(file)).output()
    })();
    let _ = fs::remove_dir_all(&tmp);
    let out = result.map_err(|e| t!("Validation impossible : {e}", "Validation failed to run: {e}"))?;
    // Une clé inconnue n'est qu'un avertissement pour systemd ; ici c'est une faute de frappe.
    let errors: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.contains(file))
        .map(|l| l.replace(&format!("{}/", tmp.display()), ""))
        .collect();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

pub fn save(file: &str, content: &str) -> Result<(), String> {
    validate(file, content)?;
    let path = dir().join(file);
    let is_new = !path.exists();
    let active = !is_new && prop(&show(file, "ActiveState")?, "ActiveState") == "active";
    if active {
        run("systemctl", &["--user", "stop", file])?;
    }
    if !is_new {
        forget_last_run(file);
    }
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| e.to_string())?;
    reload()?;
    match (is_new, active) {
        (true, _) => run("systemctl", &["--user", "enable", "--now", file]).map(|_| ()),
        (_, true) => run("systemctl", &["--user", "start", file]).map(|_| ()),
        // Un timer suspendu le reste.
        _ => Ok(()),
    }
}

/// Sans cela, un nouvel horaire déjà passé aujourd'hui serait « rattrapé » aussitôt.
fn forget_last_run(file: &str) {
    let _ = run("systemctl", &["--user", "clean", "--what=state", file]);
}

/// Prochaine exécution, et avertissement si le conteneur s'y prête mal.
pub fn summary(file: &str) -> String {
    let next = show(file, PROPERTIES).map(|t| next_run(&t)).unwrap_or_default();
    let next = if next == "-" { tr("suspendu").into() } else { t!("prochaine exécution : {next}", "next run: {next}") };
    let text = crate::backend::read_unit(file).unwrap_or_default();
    let service = target(file.strip_suffix(".timer").unwrap_or(file), &Unit::parse(&text));
    let name = service.strip_suffix(".service").unwrap_or(&service);
    let active = show(&service, "ActiveState").is_ok_and(|s| prop(&s, "ActiveState") == "active");
    let at_boot = read_units().iter().any(|(file, text)| {
        let unit = Unit::parse(text);
        file.strip_suffix(".container").is_some_and(|n| service_name(n, &unit) == service)
            && !unit.get("Install", "WantedBy").is_empty()
    });
    if active {
        t!("attention, {name} tourne déjà : sans effet tant qu'il est actif", "warning, {name} is already running: no effect while it is active")
    } else if at_boot {
        t!("{next} — attention, {name} se lance aussi au boot", "{next} — warning, {name} also starts at boot")
    } else {
        next
    }
}

pub fn action(r: &Resource, verb: &str) -> Result<String, String> {
    let file = format!("{}.timer", r.name);
    match verb {
        "enable" => {
            run("systemctl", &["--user", "enable", "--now", &file])?;
            Ok(t!("{} activé, {}", "{} enabled, {}", r.name, summary(&file)))
        }
        "disable" => {
            run("systemctl", &["--user", "disable", "--now", &file])?;
            Ok(t!("{} suspendu", "{} suspended", r.name))
        }
        _ => {
            run("systemctl", &["--user", "--no-block", "start", &r.real])?;
            Ok(t!("Exécution de {} demandée", "Run of {} requested", r.used_by.join("")))
        }
    }
}

pub fn delete(r: &Resource) -> Result<String, String> {
    let file = format!("{}.timer", r.name);
    // Échoue pour un fichier invalide ou sans section [Install] : il n'y a alors rien à désactiver.
    let _ = run("systemctl", &["--user", "disable", "--now", &file]);
    forget_last_run(&file);
    remove_unit(&file)?;
    reload()?;
    Ok(t!("{} supprimé", "{} deleted", r.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_dates() {
        assert_eq!(short_date("Sat 2026-12-26 03:00:00 CET"), "26/12 03:00");
        assert_eq!(short_date(""), "");
    }

    #[test]
    fn next_run_depends_on_state() {
        let timer = |state: &str, date: &str, boot: &str| {
            next_run(&format!("LoadState=loaded\nActiveState={state}\nNextElapseUSecRealtime={date}\nNextElapseUSecMonotonic={boot}\n"))
        };
        assert_eq!(timer("active", "Sat 2026-12-26 03:00:00 CET", "0"), "26/12 03:00");
        assert_eq!(timer("active", "", "10h"), "boot + 10h");
        assert_eq!(timer("inactive", "", "infinity"), "-");
        assert_eq!(next_run("LoadState=bad-setting\n"), INVALID);
    }
}
