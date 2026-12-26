//! Les machines surveillées : une connexion SSH ouverte par machine, l'état reçu et les événements.

use crate::ssh::{self, Target};
use crate::{random_hex, replace_file};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::{Semaphore, broadcast};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

const PROTOCOL: u64 = 1;
/// Une machine envoie ses mesures toutes les 30 s : au-delà, la connexion est considérée comme morte.
const SILENCE: Duration = Duration::from_secs(100);
/// Taille maximale d'un message, pour qu'une machine ne puisse pas remplir la mémoire.
const MAX_MESSAGE: u64 = 4 * 1024 * 1024;
const MAX_EVENTS: usize = 500;
/// Un conteneur qui redémarre en boucle n'est signalé qu'une fois pendant cette durée.
const REPEAT: u64 = 600;
const DISK_LIMIT: f64 = 90.0;
/// Mesures gardées par machine : environ 2 heures.
const MAX_HISTORY: usize = 240;

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub account: String,
    pub public_key: String,
    pub key_type: String,
    pub fingerprint: String,
    /// L'utilisateur a vérifié l'empreinte.
    pub trusted: bool,
}

impl Config {
    fn target(&self) -> Target<'_> {
        Target { id: &self.id, address: &self.address, port: self.port, account: &self.account }
    }
}

struct Machine {
    config: Config,
    /// pending, connecting, online ou offline.
    link: &'static str,
    cause: &'static str,
    detail: String,
    since: u64,
    /// Derniers éléments reçus, gardés quand la machine devient injoignable.
    info: Map<String, Value>,
    containers: Map<String, Value>,
    /// Mesures passées : (heure, cpu en %, mémoire en %).
    history: VecDeque<(u64, f64, f64)>,
    /// Absence déjà signalée dans les événements.
    reported: bool,
    disk_full: bool,
    restarted: HashMap<String, u64>,
    task: Option<JoinHandle<()>>,
}

impl Machine {
    fn new(config: Config) -> Self {
        Machine {
            link: if config.trusted { "connecting" } else { "pending" },
            config,
            cause: "",
            detail: String::new(),
            since: now(),
            info: Map::new(),
            containers: Map::new(),
            history: VecDeque::new(),
            reported: false,
            disk_full: false,
            restarted: HashMap::new(),
            task: None,
        }
    }

    fn view(&self) -> Value {
        json!({
            "config": self.config,
            "link": self.link,
            "cause": self.cause,
            "detail": self.detail,
            "since": self.since,
            "info": self.info,
            "containers": self.containers,
        })
    }

    fn set_link(&mut self, link: &'static str, cause: &'static str, detail: String) {
        if self.link != link {
            self.since = now();
        }
        (self.link, self.cause, self.detail) = (link, cause, detail);
    }

    /// Applique un message reçu et renvoie les événements (genre, conteneur) qu'il révèle.
    fn receive(&mut self, message: Value) -> Vec<(&'static str, String)> {
        let Value::Object(mut message) = message else { return Vec::new() };
        let mut events = Vec::new();
        match message.get("type").and_then(Value::as_str) {
            Some("status") => {
                if let Some(Value::Object(containers)) = message.remove("containers") {
                    events = self.compare(&containers);
                    self.containers = containers;
                }
                self.info = message;
            }
            Some("change") => {
                if let Some(Value::Object(changed)) = message.remove("changed") {
                    events = self.compare(&changed);
                    self.containers.extend(changed);
                }
                for id in message.get("removed").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    self.containers.remove(id);
                }
            }
            Some("metrics") => {
                for key in ["time", "machine", "metrics"] {
                    if let Some(value) = message.remove(key) {
                        self.info.insert(key.into(), value);
                    }
                }
            }
            _ => return events,
        }
        self.remember();
        if let Some(disk) = self.info.get("machine").and_then(|m| m["disk"].as_f64()) {
            let full = disk > DISK_LIMIT;
            if full != self.disk_full {
                events.push((if full { "disk-full" } else { "disk-ok" }, format!("{disk} %")));
            }
            self.disk_full = full;
        }
        events
    }

    /// Ajoute la dernière mesure à l'historique, si elle est nouvelle.
    fn remember(&mut self) {
        let (Some(time), Some(machine)) = (self.info.get("time").and_then(Value::as_u64), self.info.get("machine")) else { return };
        let (cpu, used, total) = (machine["cpu"].as_f64(), machine["mem_used"].as_f64(), machine["mem_total"].as_f64());
        let (Some(cpu), Some(used), Some(total)) = (cpu, used, total) else { return };
        if self.history.back().is_some_and(|last| last.0 >= time) {
            return;
        }
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back((time, cpu, (used / total.max(1.0) * 1000.0).round() / 10.0));
    }

    fn compare(&mut self, new: &Map<String, Value>) -> Vec<(&'static str, String)> {
        let mut events = Vec::new();
        for (id, container) in new {
            let old = self.containers.get(id);
            let failed = |c: &Value| c["failed"] == true;
            let restarts = |c: &Value| c["restarts"].as_u64().unwrap_or(0);
            match (old.is_some_and(failed), failed(container)) {
                (false, true) => events.push(("failed", id.clone())),
                (true, false) => events.push(("recovered", id.clone())),
                _ => {}
            }
            let last = self.restarted.get(id).copied().unwrap_or(0);
            if old.is_some_and(|old| restarts(container) > restarts(old)) && now() >= last + REPEAT {
                self.restarted.insert(id.clone(), now());
                events.push(("restarted", id.clone()));
            }
        }
        events
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Fleet {
    data: PathBuf,
    machines: Mutex<BTreeMap<String, Machine>>,
    events: Mutex<Vec<Value>>,
    /// Messages pour les pages ouvertes.
    pub news: broadcast::Sender<Arc<str>>,
    /// Connexions en cours d'ouverture : un gros parc ne se connecte pas d'un seul coup.
    opening: Semaphore,
}

impl Fleet {
    pub fn load(data: PathBuf) -> Result<Arc<Self>, String> {
        let configs: Vec<Config> = match fs::read_to_string(data.join("machines.json")) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("machines.json: {e}"))?,
            Err(_) => Vec::new(),
        };
        let text = fs::read_to_string(data.join("events.jsonl")).unwrap_or_default();
        let mut events: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        events.drain(..events.len().saturating_sub(MAX_EVENTS));
        // Le fichier ne fait que s'allonger ensuite : on le raccourcit à chaque démarrage.
        let short: String = events.iter().map(|e| format!("{e}\n")).collect();
        replace_file(data.join("events.jsonl"), &short).map_err(|e| format!("events.jsonl: {e}"))?;

        let fleet = Arc::new(Fleet {
            data,
            machines: Mutex::new(configs.into_iter().map(|c| (c.id.clone(), Machine::new(c))).collect()),
            events: Mutex::new(events),
            news: broadcast::channel(1024).0,
            opening: Semaphore::new(20),
        });
        let ids: Vec<String> = fleet.machines().keys().cloned().collect();
        for id in ids {
            fleet.watch(&id);
        }
        Ok(fleet)
    }

    fn machines(&self) -> MutexGuard<'_, BTreeMap<String, Machine>> {
        self.machines.lock().unwrap()
    }

    /// Tout, historique compris. Les nouvelles suivantes ne le répètent pas : la page le prolonge.
    pub fn state(&self) -> Value {
        let full = |m: &Machine| {
            let mut view = m.view();
            view["history"] = json!(m.history);
            view
        };
        let machines: Vec<Value> = self.machines().values().map(full).collect();
        json!({"machines": machines, "events": *self.events.lock().unwrap()})
    }

    /// (machines en ligne, machines, problèmes).
    #[cfg(windows)]
    pub fn summary(&self) -> (usize, usize, usize) {
        let machines = self.machines();
        let problems = |m: &Machine| match m.link {
            "online" => m.containers.values().filter(|c| c["failed"] == true).count() + usize::from(m.disk_full),
            "offline" => 1,
            _ => 0,
        };
        let online = machines.values().filter(|m| m.link == "online").count();
        (online, machines.len(), machines.values().map(problems).sum())
    }

    fn publish(&self, message: Value) {
        // Une erreur veut seulement dire qu'aucune page n'est ouverte.
        let _ = self.news.send(message.to_string().into());
    }

    fn save(&self) -> Result<(), String> {
        let configs: Vec<Config> = self.machines().values().map(|m| m.config.clone()).collect();
        let text = serde_json::to_string_pretty(&configs).map_err(|e| e.to_string())?;
        replace_file(self.data.join("machines.json"), &text).map_err(|e| format!("machines.json: {e}"))
    }

    fn record(&self, config: &Config, kind: &str, subject: &str) {
        let event = json!({"time": now(), "machine": config.id, "name": config.name, "kind": kind, "subject": subject});
        if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(self.data.join("events.jsonl")) {
            let _ = writeln!(file, "{event}");
        }
        let mut events = self.events.lock().unwrap();
        if events.len() >= MAX_EVENTS {
            events.remove(0);
        }
        events.push(event.clone());
        drop(events);
        self.publish(json!({"type": "event", "event": event}));
    }

    /// Modifie une machine, puis prévient les pages. None si elle a été retirée.
    fn update<T>(&self, id: &str, change: impl FnOnce(&mut Machine) -> T) -> Option<T> {
        let mut machines = self.machines();
        let machine = machines.get_mut(id)?;
        let result = change(machine);
        let view = machine.view();
        drop(machines);
        self.publish(json!({"type": "machine", "machine": view}));
        Some(result)
    }

    /// Prépare une machine : crée sa clé et lit son identité, que l'utilisateur doit encore vérifier.
    pub async fn add(&self, name: &str, address: &str, port: u16, account: &str) -> Result<Value, (&'static str, String)> {
        let (address, account) = (address.trim(), account.trim());
        if !is_address(address) || !is_account(account) || port == 0 {
            return Err(("invalid", String::new()));
        }
        if self.machines().values().any(|m| (&*m.config.address, m.config.port, &*m.config.account) == (address, port, account)) {
            return Err(("duplicate", String::new()));
        }
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        let mut config = Config {
            id: random_hex(8),
            name: if name.is_empty() { address.into() } else { name },
            address: address.into(),
            port,
            account: account.into(),
            public_key: String::new(),
            key_type: String::new(),
            fingerprint: String::new(),
            trusted: false,
        };
        config.public_key = ssh::create_key(&self.data, &config.id).await.map_err(|e| ("failed", e))?;
        match ssh::identity(&self.data, &config.target()).await {
            Ok((kind, fingerprint)) => (config.key_type, config.fingerprint) = (kind, fingerprint),
            Err(e) => {
                self.remove_keys(&config.id);
                return Err(("unreachable", e));
            }
        }
        let machine = Machine::new(config.clone());
        let view = machine.view();
        self.machines().insert(config.id, machine);
        self.save().map_err(|e| ("failed", e))?;
        self.publish(json!({"type": "machine", "machine": view}));
        Ok(view)
    }

    /// L'utilisateur confirme l'empreinte qu'il a vue : la surveillance commence si la clé est autorisée.
    pub async fn trust(self: &Arc<Self>, id: &str, fingerprint: &str) -> Result<(), (&'static str, String)> {
        let config = self.machines().get(id).map(|m| m.config.clone()).filter(|c| c.fingerprint == fingerprint);
        let config = config.ok_or(("failed", String::new()))?;
        let test = ssh::connect(&self.data, &config.target(), "yes", "podcontrol status").output().await;
        let test = test.map_err(|e| ("no-ssh", e.to_string()))?;
        if !test.status.success() {
            let text = String::from_utf8_lossy(&test.stderr);
            return Err((ssh::cause(&text), ssh::last_line(&text)));
        }
        let trusted = self.update(id, |m| {
            let same = m.config.fingerprint == fingerprint && !m.config.trusted;
            if same {
                m.config.trusted = true;
                m.set_link("connecting", "", String::new());
            }
            same
        });
        if trusted != Some(true) {
            return Err(("failed", String::new()));
        }
        self.save().map_err(|e| ("failed", e))?;
        self.watch(id);
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let Some(machine) = self.machines().remove(id) else { return Ok(false) };
        if let Some(task) = machine.task {
            task.abort();
        }
        self.remove_keys(id);
        self.save()?;
        self.publish(json!({"type": "removed", "id": id}));
        Ok(true)
    }

    fn remove_keys(&self, id: &str) {
        for file in [id.to_string(), format!("{id}.pub"), format!("{id}.host")] {
            let _ = fs::remove_file(self.data.join("keys").join(file));
        }
    }

    fn watch(self: &Arc<Self>, id: &str) {
        let mut machines = self.machines();
        let Some(machine) = machines.get_mut(id).filter(|m| m.config.trusted) else { return };
        machine.task = Some(tokio::spawn(self.clone().keep_connected(machine.config.clone())));
    }

    async fn keep_connected(self: Arc<Self>, config: Config) {
        let mut failures = 0u32;
        loop {
            let (cause, detail, was_online) = self.follow(&config).await;
            failures = if was_online { 1 } else { failures + 1 };
            // Une coupure brève, rétablie au premier essai, ne crée pas d'événement.
            let report = self.update(&config.id, |m| {
                m.set_link("offline", cause, detail);
                failures >= 2 && !std::mem::replace(&mut m.reported, true)
            });
            match report {
                Some(true) => self.record(&config, "offline", cause),
                Some(false) => {}
                None => return,
            }
            // 5, 10, 20, 40 puis 60 s, avec un décalage pour que les machines ne reviennent pas toutes ensemble.
            let wait = (5 << (failures - 1).min(4)).min(60);
            let spread = u64::from_str_radix(&config.id[..2], 16).unwrap_or(0) * 10;
            sleep(Duration::from_secs(wait) + Duration::from_millis(spread)).await;
        }
    }

    /// Suit une machine jusqu'à la coupure. Renvoie la cause, son détail et si un état a été reçu.
    async fn follow(&self, config: &Config) -> (&'static str, String, bool) {
        let mut opening = self.opening.acquire().await.ok();
        let mut child = match ssh::connect(&self.data, &config.target(), "yes", "podcontrol follow").spawn() {
            Ok(child) => child,
            Err(e) => return ("no-ssh", e.to_string(), false),
        };
        #[cfg(windows)]
        ssh::die_with_us(&child);
        let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return ("no-ssh", String::new(), false);
        };
        let errors = tokio::spawn(async move {
            let mut start = Vec::new();
            let _ = (&mut stderr).take(16 * 1024).read_to_end(&mut start).await;
            // Le reste est lu et oublié, pour ne pas bloquer ssh.
            let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            String::from_utf8_lossy(&start).into_owned()
        });

        let mut reader = BufReader::new(stdout);
        let mut online = false;
        loop {
            let mut line = Vec::new();
            match timeout(SILENCE, (&mut reader).take(MAX_MESSAGE).read_until(b'\n', &mut line)).await {
                Err(_) => return ("silent", String::new(), online),
                Ok(Ok(n)) if n > 0 => {}
                Ok(_) => break,
            }
            let Ok(message) = serde_json::from_slice::<Value>(&line) else {
                return ("bad-answer", ssh::last_line(&String::from_utf8_lossy(&line)), online);
            };
            if message["type"] == "error" {
                let detail: String = message["message"].as_str().unwrap_or_default().chars().take(300).collect();
                if !online {
                    return ("refused", detail, false);
                }
                self.update(&config.id, |m| m.detail = detail);
                continue;
            }
            if !online {
                if message["type"] != "status" || message["protocol"] != PROTOCOL {
                    return ("protocol", message["protocol"].to_string(), false);
                }
                online = true;
                opening = None;
                if self.update(&config.id, |m| std::mem::take(&mut m.reported)) == Some(true) {
                    self.record(config, "online", "");
                }
            }
            let events = self.update(&config.id, |m| {
                m.set_link("online", "", String::new());
                m.receive(message)
            });
            for (kind, subject) in events.unwrap_or_default() {
                self.record(config, kind, &subject);
            }
        }
        drop(opening);
        let _ = child.wait().await;
        let text = errors.await.unwrap_or_default();
        (if online { "closed" } else { ssh::cause(&text) }, ssh::last_line(&text), online)
    }
}

/// Ces deux valeurs sont passées à ssh : un tiret en tête serait lu comme une option.
fn is_address(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 253
        && !text.starts_with('-')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c))
}

fn is_account(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 32
        && !text.starts_with('-')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        let text = |s: &str| s.to_string();
        Machine::new(Config {
            id: text("00"), name: text("m"), address: text("m"), port: 22, account: text("a"),
            public_key: text(""), key_type: text(""), fingerprint: text(""), trusted: true,
        })
    }

    fn container(failed: bool, restarts: u64) -> Value {
        json!({"state": if failed { "failed" } else { "active" }, "failed": failed, "restarts": restarts})
    }

    #[test]
    fn merges_messages_and_finds_events() {
        let mut m = machine();
        let status = json!({"type": "status", "protocol": 1, "machine": {"disk": 50},
            "containers": {"quadlet/a": container(false, 0), "quadlet/b": container(true, 0)}});
        assert_eq!(m.receive(status.clone()), vec![("failed", "quadlet/b".to_string())]);
        // Le même état après une reconnexion ne répète rien.
        assert!(m.receive(status).is_empty());

        let change = json!({"type": "change", "changed": {"quadlet/a": container(false, 1)}, "removed": ["quadlet/b"]});
        assert_eq!(m.receive(change), vec![("restarted", "quadlet/a".to_string())]);
        assert_eq!(m.containers.keys().collect::<Vec<_>>(), ["quadlet/a"]);
        // Relance en boucle : signalée une seule fois.
        assert!(m.receive(json!({"type": "change", "changed": {"quadlet/a": container(false, 2)}, "removed": []})).is_empty());

        assert_eq!(m.receive(json!({"type": "metrics", "machine": {"disk": 95}})), vec![("disk-full", "95 %".to_string())]);
        // Une mesure déjà connue n'est pas répétée dans l'historique.
        for time in [100, 100, 130] {
            m.receive(json!({"type": "metrics", "time": time, "machine": {"cpu": 5.0, "mem_used": 1, "mem_total": 4}}));
        }
        assert_eq!(m.history, [(100, 5.0, 25.0), (130, 5.0, 25.0)]);

        assert!(m.receive(json!({"type": "future", "x": 1})).is_empty());
        assert!(m.receive(json!([1, 2])).is_empty());
    }

    #[test]
    fn refuses_what_ssh_could_read_as_an_option() {
        for good in ["192.0.2.1", "srv-1.example.org", "2001:db8::1"] {
            assert!(is_address(good), "{good}");
        }
        for bad in ["", "-oProxyCommand=x", "a b", "a;b", "a@b", "é"] {
            assert!(!is_address(bad), "{bad}");
            assert!(!is_account(bad), "{bad}");
        }
    }
}
