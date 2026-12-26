//! Surveillance : mesures chaque minute, événements et alertes.
//!
//! Un timer systemd du compte lance « podcontrol collecte ». Rien ne tourne en permanence.

use crate::lang::tr;
use crate::backend::{self, Item, Kind, config_dir, reload, run};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

pub const UNIT: &str = "podcontrol-collecte";
/// Sept jours de mesures, une par minute.
const KEEP: usize = 7 * 24 * 60;
const DISK_LIMIT: u32 = 90;
/// Ne peut pas être le nom d'un conteneur.
const DISK: &str = "/disque";

fn state_dir() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state"))
        .join("podcontrol")
}

fn units_dir() -> PathBuf {
    config_dir().with_file_name("systemd").join("user")
}

fn url_path() -> PathBuf {
    config_dir().with_file_name("podcontrol").join("alertes.conf")
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn is_active() -> bool {
    run("systemctl", &["--user", "is-active", &format!("{UNIT}.timer")]).is_ok()
}

pub fn enable() -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    // Le binaire peut avoir été remplacé pendant que l'interface est ouverte.
    let exe = exe.to_string_lossy().trim_end_matches(" (deleted)").to_string();
    let description = tr("Mesures et alertes de podcontrol");
    let service = format!(
        "[Unit]\nDescription={description}\n\n[Service]\nType=oneshot\nExecStart=\"{exe}\" collecte\nTimeoutStartSec=50\n# Sans cela, le journal recevrait trois lignes par minute.\nLogLevelMax=notice\n"
    );
    let timer = format!(
        "[Unit]\nDescription={description}\n\n[Timer]\nOnCalendar=minutely\nAccuracySec=5s\n\n[Install]\nWantedBy=timers.target\n"
    );
    fs::create_dir_all(units_dir())
        .and_then(|_| fs::write(units_dir().join(format!("{UNIT}.service")), service))
        .and_then(|_| fs::write(units_dir().join(format!("{UNIT}.timer")), timer))
        .map_err(|e| e.to_string())?;
    reload()?;
    run("systemctl", &["--user", "enable", "--now", &format!("{UNIT}.timer")]).map(|_| ())
}

pub fn disable() -> Result<(), String> {
    run("systemctl", &["--user", "disable", "--now", &format!("{UNIT}.timer")])?;
    for ext in ["timer", "service"] {
        let _ = fs::remove_file(units_dir().join(format!("{UNIT}.{ext}")));
    }
    reload()
}

/// Adresse qui reçoit les alertes, vide si aucune.
pub fn url() -> String {
    fs::read_to_string(url_path()).unwrap_or_default().trim().into()
}

pub fn set_url(url: &str) -> Result<(), String> {
    let path = url_path();
    if url.is_empty() {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    let host = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or("");
    if host.is_empty() || url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"\\".contains(c)) {
        return Err(tr("Indiquez une adresse complète, par exemple https://ntfy.sh/mon-sujet").into());
    }
    fs::create_dir_all(path.with_file_name("")).and_then(|_| fs::write(&path, format!("{url}\n"))).map_err(|e| e.to_string())?;
    // L'adresse vaut un mot de passe chez Discord ou Slack.
    run("chmod", &["600", &path.to_string_lossy()]).map(|_| ())
}

/// Partie affichable de l'adresse : la suite peut être confidentielle.
pub fn url_host(url: &str) -> String {
    let end = url.match_indices('/').nth(2).map_or(url.len(), |(i, _)| i);
    if end < url.len() { format!("{}/…", &url[..end]) } else { url.into() }
}

/// Corps du message et type, selon le service qui le reçoit.
fn body(url: &str, text: &str) -> (String, &'static str) {
    let key = if url.contains("discord") {
        "content"
    } else if url.contains("hooks.slack.com") {
        "text"
    } else {
        return (text.into(), "text/plain; charset=utf-8");
    };
    let mut map = serde_json::Map::new();
    map.insert(key.into(), text.into());
    (serde_json::Value::Object(map).to_string(), "application/json")
}

pub fn notify(text: &str) -> Result<(), String> {
    let url = url();
    if url.is_empty() {
        return Err(tr("Aucune adresse d'alerte : F2 pour en choisir une").into());
    }
    let (body, kind) = body(&url, text);
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    // Par l'entrée standard, pour que l'adresse n'apparaisse pas dans les processus.
    let config = format!(
        "url = \"{}\"\nheader = \"Content-Type: {kind}\"\ndata-raw = \"{}\"\nsilent\nshow-error\nfail\nmax-time = 15\noutput = \"/dev/null\"\n",
        quote(&url),
        quote(&body)
    );
    let out = (|| {
        let mut child = Command::new("curl").args(["--config", "-"]).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(config.as_bytes())?;
        }
        child.wait_with_output()
    })()
    .map_err(|e| format!("curl : {e}"))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

pub fn host_name() -> String {
    fs::read_to_string("/etc/hostname").unwrap_or_default().trim().into()
}

/// Derniers événements, les plus récents d'abord.
pub fn events() -> Vec<String> {
    let text = fs::read_to_string(state_dir().join("evenements.txt")).unwrap_or_default();
    text.lines().rev().map(str::to_string).collect()
}

fn append(path: PathBuf, line: &str, keep: usize) -> Result<(), String> {
    let mut lines: Vec<String> = fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_string).collect();
    lines.push(line.into());
    // On ne réécrit tout le fichier que de temps en temps.
    let result = if lines.len() > keep + keep / 10 {
        fs::write(&path, lines[lines.len() - keep..].join("\n") + "\n")
    } else {
        fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| writeln!(f, "{line}"))
    };
    result.map_err(|e| format!("{} : {e}", path.display()))
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Seen {
    failed: bool,
    restarts: u64,
}

pub fn is_failed(item: &Item) -> bool {
    match item.kind {
        Kind::Quadlet => matches!(item.state.as_str(), "failed" | "auto-restart" | "not-found"),
        // 137 et 143 : arrêt demandé.
        _ => item.state == "exited" && !["(0)", "(137)", "(143)"].iter().any(|code| item.status.contains(code)),
    }
}

/// Message à envoyer quand l'état change.
fn change(name: &str, old: Option<Seen>, new: Seen) -> Option<String> {
    let was_failed = old.is_some_and(|o| o.failed);
    match (was_failed, new.failed) {
        (false, true) if name == DISK => Some(t!("Le disque est plein à plus de {DISK_LIMIT} %", "The disk is over {DISK_LIMIT}% full")),
        (true, false) if name == DISK => Some(tr("L'espace disque est rétabli").into()),
        (false, true) => Some(t!("{name} est en échec", "{name} has failed")),
        (true, false) => Some(t!("{name} est rétabli", "{name} has recovered")),
        (false, false) if old.is_some_and(|o| new.restarts > o.restarts) => {
            Some(t!("{name} s'est arrêté tout seul, systemd l'a relancé", "{name} stopped by itself, systemd restarted it"))
        }
        _ => None,
    }
}

/// Occupation du disque du compte, en %.
pub fn disk_used() -> Result<u32, String> {
    let used = run("df", &["--output=pcent", &env::var("HOME").unwrap_or_default()])?;
    Ok(used.lines().last().and_then(|l| l.trim().trim_end_matches('%').parse().ok()).unwrap_or(0))
}

/// Ajoute une ligne aux événements de ce compte.
pub fn record(message: &str) -> Result<(), String> {
    fs::create_dir_all(state_dir()).map_err(|e| e.to_string())?;
    let date = run("date", &[tr("+%d/%m %H:%M")])?;
    append(state_dir().join("evenements.txt"), &format!("{}  {message}", date.trim()), 500)
}

/// Une mesure : lancée chaque minute par systemd.
pub fn collect() -> Result<(), String> {
    let history = state_dir().join("historique");
    fs::create_dir_all(&history).map_err(|e| e.to_string())?;
    let items = backend::list()?;
    let time = now();
    for item in &items {
        if let Some((_, ns)) = item.cpu_time {
            append(history.join(&item.name), &format!("{time} {ns} {:.0}", item.mem_bytes()), KEEP)?;
        }
    }

    let state = state_dir().join("etat.txt");
    let old: HashMap<String, Seen> = fs::read_to_string(&state)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some((f.next()?.into(), Seen { failed: f.next()? == "echec", restarts: f.next()?.parse().ok()? }))
        })
        .collect();
    let mut seen: Vec<(String, Seen)> =
        items.iter().map(|i| (i.name.clone(), Seen { failed: is_failed(i), restarts: i.restarts })).collect();
    seen.push((DISK.into(), Seen { failed: disk_used()? > DISK_LIMIT, restarts: 0 }));

    let messages: Vec<String> = seen.iter().filter_map(|(name, new)| change(name, old.get(name).copied(), *new)).collect();
    let lines: Vec<String> = seen
        .iter()
        .map(|(name, s)| format!("{name}\t{}\t{}\n", if s.failed { "echec" } else { "ok" }, s.restarts))
        .collect();
    fs::write(state, lines.concat()).map_err(|e| e.to_string())?;
    if messages.is_empty() {
        return Ok(());
    }
    let date = run("date", &[tr("+%d/%m %H:%M")])?;
    let journal = state_dir().join("evenements.txt");
    for message in &messages {
        append(journal.clone(), &format!("{}  {message}", date.trim()), 500)?;
    }
    if !url().is_empty()
        && let Err(e) = notify(&format!("{} : {}", host_name(), messages.join("\n")))
    {
        append(journal, &t!("{}  alerte non envoyée : {}", "{}  alert not sent: {}", date.trim(), e.replace('\n', " ")), 500)?;
    }
    Ok(())
}

pub struct History {
    /// Part d'un cœur, 1 = un cœur entier.
    pub cpu: Vec<f64>,
    /// Mémoire en octets.
    pub mem: Vec<f64>,
}

/// Mesures des dernières heures, réparties en points réguliers.
pub fn history(name: &str, hours: u64, points: usize) -> History {
    let text = fs::read_to_string(state_dir().join("historique").join(name)).unwrap_or_default();
    spread(&text, now(), hours * 3600, points)
}

fn spread(text: &str, now: u64, span: u64, points: usize) -> History {
    let start = now.saturating_sub(span);
    let (mut cpu, mut mem) = (vec![(0.0, 0); points], vec![(0.0, 0); points]);
    let mut previous: Option<(u64, u64)> = None;
    for line in text.lines() {
        let f: Vec<u64> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        let [time, ns, bytes] = f[..] else { continue };
        if time > start && time <= now && points > 0 {
            let i = ((time - start - 1) as usize * points / span as usize).min(points - 1);
            mem[i] = (mem[i].0 + bytes as f64, mem[i].1 + 1);
            // Le compteur repart de zéro quand le conteneur est recréé.
            if let Some((t, n)) = previous
                && time > t
                && ns >= n
            {
                cpu[i] = (cpu[i].0 + (ns - n) as f64 / 1e9 / (time - t) as f64, cpu[i].1 + 1);
            }
        }
        previous = Some((time, ns));
    }
    let mean = |v: Vec<(f64, u32)>| v.into_iter().map(|(sum, n)| if n == 0 { 0.0 } else { sum / n as f64 }).collect();
    History { cpu: mean(cpu), mem: mean(mem) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_only_on_changes() {
        let s = |failed, restarts| Seen { failed, restarts };
        assert!(change("a", None, s(true, 0)).unwrap().contains("échec"));
        assert!(change("a", Some(s(true, 0)), s(true, 3)).is_none());
        assert!(change("a", Some(s(true, 0)), s(false, 0)).unwrap().contains("rétabli"));
        assert!(change(DISK, None, s(true, 0)).unwrap().contains("90 %"));
        assert!(change("a", Some(s(false, 1)), s(false, 2)).unwrap().contains("relancé"));
        assert!(change("a", Some(s(false, 2)), s(false, 0)).is_none() && change("a", None, s(false, 5)).is_none());
    }

    #[test]
    fn spreads_measures_and_ignores_counter_resets() {
        let h = spread("60 0 100\n120 30000000000 300\n180 5 200\n", 180, 120, 2);
        assert_eq!((h.cpu, h.mem), (vec![0.5, 0.0], vec![300.0, 200.0]));
    }

    #[test]
    fn formats_messages_and_hides_tokens() {
        assert_eq!(body("https://discord.com/api/webhooks/1/x", "a\"b").0, r#"{"content":"a\"b"}"#);
        assert_eq!(body("https://ntfy.sh/x", "é").0, "é");
        assert_eq!(url_host("https://ntfy.sh/secret"), "https://ntfy.sh/…");
    }
}
