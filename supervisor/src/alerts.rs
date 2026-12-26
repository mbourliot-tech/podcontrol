//! Ce que disent les alertes, leur regroupement, et leur envoi vers ntfy, Discord, Slack ou un webhook.

use crate::fleet::{Fleet, now};
use crate::replace_file;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep, sleep_until};

/// Les événements proches forment une seule alerte : une coupure du réseau touche tout le parc.
/// Elle part après 3 s de calme, et au plus tard 15 s après le premier événement.
const GROUP: Duration = Duration::from_secs(3);
const LONGEST: Duration = Duration::from_secs(15);
/// Une alerte qui ne part pas (Internet coupé) est réessayée pendant 6 heures.
const GIVE_UP: u64 = 6 * 3600;
const WAITING: usize = 100;
/// Discord refuse au-delà de 2000 caractères.
const MAX_TEXT: usize = 1500;

/// Attend les prochaines nouvelles du parc et renvoie leurs événements, parfois aucun. None à la fin du programme.
pub async fn next_events(news: &mut Receiver<Arc<str>>) -> Option<Vec<Value>> {
    let mut events = Vec::new();
    let (mut end, mut last) = (None, None);
    loop {
        let message = match end {
            None => news.recv().await,
            Some(end) => tokio::select! {
                _ = sleep_until(end) => return Some(events),
                message = news.recv() => message,
            },
        };
        match message {
            Ok(text) => {
                if let Ok(Value::Object(mut m)) = serde_json::from_str(&text)
                    && let Some(event) = m.remove("event")
                {
                    events.push(event);
                    let now = Instant::now();
                    end = Some((now + GROUP).min(*last.get_or_insert(now + LONGEST)));
                }
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
        end = end.or(Some(Instant::now() + GROUP));
    }
}

/// Ce qu'une alerte dit d'un événement.
pub struct Line {
    machine: String,
    text: String,
    /// Pour plusieurs machines dans le même cas : « 12 machines », puis ce texte. Vide si cela n'a pas de sens.
    many: &'static str,
    pub good: bool,
}

/// None si l'événement ne mérite pas d'alerte.
pub fn describe(event: &Value, fr: bool) -> Option<Line> {
    let say = |french: &'static str, english: &'static str| if fr { french } else { english };
    let subject = event["subject"].as_str().unwrap_or_default();
    let container = subject.split_once('/').map_or(subject, |(_, name)| name);
    let kind = event["kind"].as_str()?;
    let text = match kind {
        "failed" => format!("{container} {}", say("en échec", "failed")),
        "recovered" => format!("{container} {}", say("rétabli", "recovered")),
        "restarted" => format!("{container} {}", say("s'est arrêté seul, relancé", "stopped by itself, restarted")),
        // La machine répond, mais refuse : « injoignable » enverrait chercher une panne de réseau.
        "offline" if subject == "denied" => say("la machine refuse la clé du superviseur", "the machine refuses the supervisor's key").into(),
        "offline" if subject == "identity" => say("la machine a changé d'identité", "the machine's identity has changed").into(),
        "offline" => say("machine injoignable", "machine unreachable").into(),
        "online" => say("machine revenue", "machine back").into(),
        "disk-full" => format!("{} ({subject})", say("disque presque plein", "disk almost full")),
        "disk-ok" => say("disque revenu à la normale", "disk back to normal").into(),
        _ => return None,
    };
    let many = match kind {
        "offline" if !["denied", "identity"].contains(&subject) => say("injoignables", "unreachable"),
        "online" => say("revenues", "back"),
        _ => "",
    };
    let good = ["recovered", "online", "disk-ok"].contains(&kind);
    Some(Line { machine: event["name"].as_str().unwrap_or_default().into(), text, many, good })
}

/// Titre et texte d'une alerte, avec au plus `max` lignes d'événements.
pub fn summary(lines: &[Line], max: usize, fr: bool) -> (String, String) {
    let mut all: Vec<(String, &str)> = Vec::new();
    for line in lines {
        let same = lines.iter().filter(|l| !l.many.is_empty() && l.many == line.many).count();
        let entry = if same > 2 { (format!("{same} machines"), line.many) } else { (line.machine.clone(), &*line.text) };
        if same <= 2 || !all.contains(&entry) {
            all.push(entry);
        }
    }
    if let [(machine, text)] = &all[..] {
        return (machine.clone(), text.to_string());
    }
    let mut text: Vec<String> = all.iter().take(max).map(|(machine, text)| format!("{machine} : {text}")).collect();
    if all.len() > max {
        text.push(format!("{} {}", if fr { "et autres :" } else { "and others:" }, all.len() - max));
    }
    (format!("{} {}", lines.len(), if fr { "événements" } else { "events" }), text.join("\n"))
}

/// Adresse qui reçoit les alertes, et langue choisie sur la page qui l'a enregistrée.
pub struct Alerts {
    path: PathBuf,
    /// Pourquoi le dernier envoi a échoué, vide s'il a réussi.
    error: Mutex<String>,
}

impl Alerts {
    pub fn new(data: PathBuf) -> Self {
        Alerts { path: data.join("alerts.json"), error: Mutex::default() }
    }

    /// None si aucune adresse n'est enregistrée.
    fn target(&self) -> Option<(String, bool)> {
        let saved: Value = serde_json::from_str(&fs::read_to_string(&self.path).ok()?).ok()?;
        Some((saved["url"].as_str()?.into(), saved["fr"] == true))
    }

    /// L'adresse vaut un mot de passe : la page n'en montre que le début.
    pub fn state(&self) -> Value {
        let host = self.target().map(|(url, _)| url_host(&url));
        json!({"host": host, "error": *self.error.lock().unwrap()})
    }

    /// Envoie un essai à cette adresse et l'enregistre s'il part.
    pub async fn set(&self, url: &str, fr: bool) -> Result<(), String> {
        let host = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or_default();
        if host.is_empty() || url.len() > 1000 || url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"\\".contains(c)) {
            return Err(String::new());
        }
        self.send(url, if fr { "✅ podcontrol : essai réussi, les alertes du superviseur arriveront ici." } else { "✅ podcontrol: test passed, alerts from the supervisor will arrive here." }).await?;
        replace_file(self.path.clone(), &json!({"url": url, "fr": fr}).to_string()).map_err(|e| e.to_string())
    }

    /// Renvoie un essai à l'adresse enregistrée.
    pub async fn test(&self) -> Result<(), String> {
        let (url, fr) = self.target().ok_or("")?;
        self.set(&url, fr).await
    }

    pub fn clear(&self) -> Result<(), String> {
        self.error.lock().unwrap().clear();
        if self.path.exists() { fs::remove_file(&self.path).map_err(|e| e.to_string()) } else { Ok(()) }
    }

    async fn send(&self, url: &str, text: &str) -> Result<(), String> {
        let sent = post(url, text).await;
        *self.error.lock().unwrap() = sent.clone().err().unwrap_or_default();
        sent
    }

    /// Envoie les alertes une par une, dans l'ordre. L'adresse est relue à chaque essai : elle a pu changer.
    async fn deliver(&self, mut waiting: mpsc::Receiver<(u64, Vec<Value>)>) {
        while let Some((time, events)) = waiting.recv().await {
            let mut wait = 10;
            while let Some((url, fr)) = self.target() {
                let lines: Vec<Line> = events.iter().filter_map(|e| describe(e, fr)).collect();
                if lines.is_empty() || self.send(&url, &message(&lines, now().saturating_sub(time) / 60, fr)).await.is_ok() || now() > time + GIVE_UP {
                    break;
                }
                sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(600);
            }
        }
    }
}

/// Suit le parc et envoie ses alertes.
pub fn start(fleet: &Fleet, alerts: Arc<Alerts>) {
    let mut news = fleet.news.subscribe();
    let (queue, waiting) = mpsc::channel(WAITING);
    tokio::spawn(async move { alerts.deliver(waiting).await });
    tokio::spawn(async move {
        while let Some(events) = next_events(&mut news).await {
            if !events.is_empty() {
                // File pleine après une très longue coupure : les alertes en trop restent dans les événements de la page.
                let _ = queue.try_send((now(), events));
            }
        }
    });
}

fn message(lines: &[Line], late: u64, fr: bool) -> String {
    let (title, text) = summary(lines, 10, fr);
    let mark = if lines.iter().all(|l| l.good) { "✅" } else { "⚠️" };
    let between = if text.contains('\n') { "\n" } else { " : " };
    let late = match late {
        0 => String::new(),
        n if fr => format!("\n(il y a {n} min)"),
        n => format!("\n({n} min ago)"),
    };
    let text: String = format!("{mark} {title}{between}{text}").chars().filter(|c| *c == '\n' || !c.is_control()).take(MAX_TEXT).collect();
    text + &late
}

fn url_host(url: &str) -> String {
    let end = url.match_indices('/').nth(2).map_or(url.len(), |(i, _)| i);
    if end < url.len() { format!("{}/…", &url[..end]) } else { url.into() }
}

/// Corps du message et type, selon le service. Les noms viennent des machines : ils ne doivent appeler personne (@everyone).
fn body(url: &str, text: &str) -> (String, &'static str) {
    let host = url.split('/').nth(2).unwrap_or_default();
    if host.ends_with("discord.com") || host.ends_with("discordapp.com") {
        (json!({"content": text, "allowed_mentions": {"parse": []}}).to_string(), "application/json")
    } else if host == "hooks.slack.com" {
        let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        (json!({"text": text}).to_string(), "application/json")
    } else {
        (text.into(), "text/plain; charset=utf-8")
    }
}

async fn post(url: &str, text: &str) -> Result<(), String> {
    let (body, kind) = body(url, text);
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    // Par l'entrée standard, pour que l'adresse n'apparaisse pas dans les processus.
    let config = format!(
        "url = \"{}\"\ngloboff\nheader = \"Content-Type: {kind}\"\ndata-raw = \"{}\"\nsilent\nshow-error\nfail\nmax-time = 15\n",
        quote(url),
        quote(&body)
    );
    let run = async {
        let mut command = tokio::process::Command::new(program());
        #[cfg(windows)]
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        let mut child = command.args(["--config", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(true).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(config.as_bytes()).await?;
        }
        child.wait_with_output().await
    };
    let out = run.await.map_err(|e| format!("curl: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect()) }
}

/// Le curl de Windows, sans en chercher un autre dans le PATH.
fn program() -> PathBuf {
    match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => PathBuf::from(root).join("System32").join("curl.exe"),
        _ => "curl".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(i: usize, many: &'static str) -> Line {
        Line { machine: format!("m{i}"), text: "x".into(), many, good: false }
    }

    #[test]
    fn groups_events() {
        let one = |i| line(i, "");
        assert_eq!(summary(&[one(1)], 3, true), ("m1".into(), "x".into()));
        let (title, text) = summary(&[one(1), one(2), one(3), one(4), one(5)], 3, true);
        assert!(title.starts_with("5 ") && text.lines().count() == 4 && text.ends_with(": 2"));
        let down: Vec<Line> = (0..150).map(|i| line(i, "injoignables")).collect();
        assert_eq!(summary(&down, 3, true), ("150 machines".into(), "injoignables".into()));
        assert_eq!(summary(&[line(1, "down"), line(2, "down")], 3, true).1, "m1 : x\nm2 : x");
    }

    #[test]
    fn writes_messages_for_each_service() {
        assert_eq!(message(&[line(1, "")], 0, true), "⚠️ m1 : x");
        assert_eq!(message(&[line(1, ""), line(2, "")], 12, false), "⚠️ 2 events\nm1 : x\nm2 : x\n(12 min ago)");
        assert!(body("https://discord.com/api/webhooks/1/x", "@everyone").0.contains(r#""parse":[]"#));
        assert_eq!(body("https://hooks.slack.com/x", "<!channel>").0, r#"{"text":"&lt;!channel&gt;"}"#);
        assert_eq!(body("https://ntfy.sh/discord.com", "é").0, "é");
        assert_eq!(url_host("https://ntfy.sh/secret"), "https://ntfy.sh/…");
    }
}
