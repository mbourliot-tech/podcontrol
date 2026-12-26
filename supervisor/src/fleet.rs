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
/// Une machine muette ne garde pas plus longtemps sa place parmi les connexions en cours : les autres attendraient.
const OPENING: Duration = Duration::from_secs(1);
/// Un conteneur qui redémarre en boucle n'est signalé qu'une fois pendant cette durée.
const REPEAT: u64 = 600;
const DISK_LIMIT: f64 = 90.0;
/// Mesures gardées telles quelles : environ 2 heures.
const MAX_HISTORY: usize = 240;
/// Au-delà, une moyenne toutes les 5 minutes, pendant 7 jours. Elles sont aussi écrites sur le disque.
const STEP: u64 = 300;
const MAX_AVERAGES: usize = 7 * 24 * 12;
/// Une demande de logs ou une action. Un arrêt peut prendre plus de 10 s.
const ANSWER: Duration = Duration::from_secs(90);

/// (heure, cpu en %, mémoire en %).
type Point = (u64, f64, f64);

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
    /// Clé SSH de l'utilisateur pour ouvrir podcontrol dans un terminal ; vide : celle de sa configuration.
    #[serde(default)]
    pub user_key: String,
    #[serde(default)]
    pub group: String,
}

impl Config {
    pub fn target(&self) -> Target<'_> {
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
    history: VecDeque<Point>,
    averages: VecDeque<Point>,
    /// Moyenne en cours : (tranche de 5 minutes, nombre, somme du cpu, somme de la mémoire).
    current: (u64, u32, f64, f64),
    /// Moyenne terminée, à écrire sur le disque.
    finished: Option<Point>,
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
            averages: VecDeque::new(),
            current: (0, 0, 0.0, 0.0),
            finished: None,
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

    /// Arrête la surveillance jusqu'à une nouvelle autorisation. Les courbes restent.
    fn forget(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.config.trusted = false;
        self.set_link("pending", "", String::new());
        self.info.clear();
        self.containers.clear();
        self.reported = false;
    }

    /// Applique un message reçu et renvoie les événements (genre, conteneur) qu'il révèle.
    fn receive(&mut self, message: Value, now: u64) -> Vec<(&'static str, String)> {
        let Value::Object(mut message) = message else { return Vec::new() };
        let mut events = Vec::new();
        match message.get("type").and_then(Value::as_str) {
            Some("status") => {
                if let Some(Value::Object(containers)) = message.remove("containers") {
                    events = self.compare(&containers);
                    self.containers = containers;
                }
                self.info = message.clone();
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
        if message.get("type").and_then(Value::as_str) != Some("change") {
            self.remember(now);
        }
        if let Some(disk) = self.info.get("machine").and_then(|m| m["disk"].as_f64()) {
            let full = disk > DISK_LIMIT;
            if full != self.disk_full {
                events.push((if full { "disk-full" } else { "disk-ok" }, format!("{disk} %")));
            }
            self.disk_full = full;
        }
        events
    }

    /// Ajoute la dernière mesure à l'historique, à l'heure du superviseur : les horloges des machines diffèrent.
    fn remember(&mut self, now: u64) {
        let Some(machine) = self.info.get("machine") else { return };
        let (cpu, used, total) = (machine["cpu"].as_f64(), machine["mem_used"].as_f64(), machine["mem_total"].as_f64());
        let (Some(cpu), Some(used), Some(total)) = (cpu, used, total) else { return };
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let mem = round(used / total.max(1.0) * 100.0);
        self.info.insert("time".into(), now.into());
        push(&mut self.history, (now, cpu, mem), MAX_HISTORY);

        let (slot, count, cpus, mems) = self.current;
        if slot != now / STEP {
            if count > 0 {
                let point = (slot * STEP + STEP / 2, round(cpus / count as f64), round(mems / count as f64));
                push(&mut self.averages, point, MAX_AVERAGES);
                self.finished = Some(point);
            }
            self.current = (now / STEP, 1, cpu, mem);
        } else {
            self.current = (slot, count + 1, cpus + cpu, mems + mem);
        }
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

fn push(points: &mut VecDeque<Point>, point: Point, max: usize) {
    if points.len() >= max {
        points.pop_front();
    }
    points.push_back(point);
}

fn write_points<'a>(points: impl IntoIterator<Item = &'a Point>) -> String {
    points.into_iter().map(|(time, cpu, mem)| format!("{time},{cpu},{mem}\n")).collect()
}

fn read_points(text: &str, after: u64) -> VecDeque<Point> {
    let parse = |line: &str| {
        let mut f = line.split(',');
        Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?))
    };
    text.lines().filter_map(parse).filter(|p: &Point| p.0 > after).collect()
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
    opening: Arc<Semaphore>,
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

        let mut machines = BTreeMap::new();
        for config in configs {
            let mut machine = Machine::new(config);
            let id = machine.config.id.clone();
            keep_identity(&data, &id);
            let file = data.join("history").join(format!("{id}.csv"));
            machine.averages = read_points(&fs::read_to_string(file).unwrap_or_default(), now().saturating_sub(7 * 86400));
            machines.insert(id, machine);
        }
        let fleet = Arc::new(Fleet {
            data,
            machines: Mutex::new(machines),
            events: Mutex::new(events),
            news: broadcast::channel(1024).0,
            opening: Arc::new(Semaphore::new(20)),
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

    /// Moyennes de 5 minutes des 7 derniers jours.
    pub fn averages(&self, id: &str) -> Option<Value> {
        self.machines().get(id).map(|m| json!(m.averages))
    }

    /// Écrit une moyenne terminée. Le fichier est raccourci quand il devient deux fois trop long.
    fn keep(&self, id: &str, point: Point) {
        let file = self.data.join("history").join(format!("{id}.csv"));
        if fs::metadata(&file).is_ok_and(|m| m.len() > 40 * MAX_AVERAGES as u64) {
            let text = self.machines().get(id).map(|m| write_points(&m.averages));
            let _ = text.map(|t| replace_file(file, &t));
        } else if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(file) {
            let _ = file.write_all(write_points([&point]).as_bytes());
        }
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
    pub async fn add(&self, name: &str, address: &str, port: u16, account: &str, group: &str) -> Result<Value, (&'static str, String)> {
        let (address, account) = (address.trim(), account.trim());
        if !is_address(address) || !is_account(account) || port == 0 {
            return Err(("invalid", String::new()));
        }
        if self.is_known("", address, port, account) {
            return Err(("duplicate", String::new()));
        }
        let name = clean_name(name);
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
            user_key: String::new(),
            group: clean_name(group),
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

    fn is_known(&self, except: &str, address: &str, port: u16, account: &str) -> bool {
        let same = |c: &Config| (&*c.address, c.port, &*c.account) == (address, port, account);
        self.machines().values().any(|m| m.config.id != except && same(&m.config))
    }

    /// Modifie une machine en gardant ses courbes et son identité vérifiée. Un autre compte doit être autorisé.
    pub fn edit(self: &Arc<Self>, id: &str, new: &Edit) -> Result<Value, (&'static str, String)> {
        let (address, account) = (new.address.trim(), new.account.trim());
        if !is_address(address) || !is_account(account) || new.port == 0 {
            return Err(("invalid", String::new()));
        }
        if self.is_known(id, address, new.port, account) {
            return Err(("duplicate", String::new()));
        }
        let user_key = user_key(&new.user_key)?;
        let name = clean_name(&new.name);
        let result = self.update(id, |m| {
            let c = &mut m.config;
            let moved = (&*c.address, c.port) != (address, new.port);
            let other_account = c.account != account;
            c.group = clean_name(&new.group);
            c.name = if name.is_empty() { address.into() } else { name };
            (c.address, c.port, c.account, c.user_key) = (address.into(), new.port, account.into(), user_key);
            if other_account {
                m.forget();
            }
            (moved && !other_account && m.config.trusted, m.view())
        });
        let (moved, view) = result.ok_or(("failed", String::new()))?;
        self.save().map_err(|e| ("failed", e))?;
        if moved {
            self.reconnect(id);
        }
        Ok(view)
    }

    /// Relit l'identité d'une machine qui en a changé. Elle devra être vérifiée et autorisée comme une nouvelle.
    pub async fn renew(&self, id: &str) -> Result<Value, (&'static str, String)> {
        let config = self.machines().get(id).filter(|m| m.cause == "identity").map(|m| m.config.clone());
        let config = config.ok_or(("failed", String::new()))?;
        let (file, old) = (self.data.join("keys").join(format!("{id}.host")), self.data.join("keys").join(format!("{id}.old")));
        fs::rename(&file, &old).map_err(|e| ("failed", e.to_string()))?;
        let (kind, fingerprint) = match ssh::identity(&self.data, &config.target()).await {
            Ok(found) => found,
            Err(e) => {
                let _ = fs::rename(&old, &file);
                return Err(("unreachable", e));
            }
        };
        let _ = fs::remove_file(old);
        let view = self.update(id, |m| {
            m.forget();
            (m.config.key_type, m.config.fingerprint) = (kind, fingerprint);
            m.view()
        });
        self.save().map_err(|e| ("failed", e))?;
        self.record(&config, "identity", "");
        view.ok_or(("failed", String::new()))
    }

    /// Ouvre podcontrol dans un terminal de cet ordinateur, ou renvoie la commande à y lancer.
    pub fn terminal(&self, id: &str, here: bool) -> Result<Value, String> {
        let config = self.machines().get(id).filter(|m| m.config.trusted).map(|m| m.config.clone()).ok_or("")?;
        #[cfg(windows)]
        if here {
            return ssh::open_terminal(&self.data, &config.target(), &config.user_key).map(|_| json!({})).map_err(|e| e.to_string());
        }
        // Sans bureau ouvert ou sans terminal connu, la page donne la commande.
        #[cfg(target_os = "linux")]
        if here && ssh::open_terminal(&self.data, &config.target(), &config.user_key) {
            return Ok(json!({}));
        }
        Ok(json!({"command": format!("ssh -t -p {} {}@{} .local/bin/podcontrol", config.port, config.account, config.address)}))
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

    /// Rouvre la connexion, pour relire ce que la machine autorise.
    pub fn reconnect(self: &Arc<Self>, id: &str) -> bool {
        let old = self.update(id, |m| {
            m.set_link("connecting", "", String::new());
            m.task.take()
        });
        let Some(Some(old)) = old else { return false };
        old.abort();
        self.watch(id);
        true
    }

    pub async fn logs(&self, id: &str, container: &str) -> Result<Value, (String, String)> {
        self.ask(id, "logs", container).await
    }

    /// Lance, arrête ou relance un conteneur, et en garde une trace.
    pub async fn act(&self, id: &str, verb: &str, container: &str) -> Result<(), (String, String)> {
        if !["start", "stop", "restart"].contains(&verb) {
            return Err(("failed".into(), String::new()));
        }
        let result = self.ask(id, verb, container).await;
        let config = self.machines().get(id).map(|m| m.config.clone());
        if let Some(config) = config {
            self.record(&config, if result.is_ok() { verb } else { "action-failed" }, container);
        }
        result.map(|_| ())
    }

    /// Une demande sur un conteneur connu, dans sa propre connexion.
    async fn ask(&self, id: &str, request: &str, container: &str) -> Result<Value, (String, String)> {
        let failed = |code: &str, detail: String| (code.to_string(), detail);
        let config = self.machines().get(id).filter(|m| m.config.trusted && m.containers.contains_key(container)).map(|m| m.config.clone());
        // Le nom vient de la machine et repart vers elle : si sa clé n'était pas limitée, un shell le lirait.
        let safe = container.chars().all(|c| c.is_ascii_alphanumeric() || "/_.-@".contains(c));
        let config = config.filter(|_| safe).ok_or_else(|| failed("unknown-container", String::new()))?;
        let mut child = ssh::connect(&self.data, &config.target(), "yes", &format!("podcontrol {request} {container}"))
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| failed("no-ssh", e.to_string()))?;
        #[cfg(windows)]
        ssh::die_with_us(&child);
        let mut text = Vec::new();
        let read = async {
            if let Some(stdout) = child.stdout.take() {
                let _ = stdout.take(MAX_MESSAGE).read_to_end(&mut text).await;
            }
        };
        timeout(ANSWER, read).await.map_err(|_| failed("silent", String::new()))?;
        let answer: Value = serde_json::from_slice(&text).map_err(|_| failed("unreachable", String::new()))?;
        if answer["type"] == "error" {
            let detail = answer["message"].as_str().unwrap_or_default().chars().take(300).collect();
            return Err(failed(answer["code"].as_str().unwrap_or("failed"), detail));
        }
        Ok(answer)
    }

    fn remove_keys(&self, id: &str) {
        let _ = fs::remove_file(self.data.join("history").join(format!("{id}.csv")));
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
        let place = self.opening.clone().acquire_owned().await;
        let opening = tokio::spawn(async move {
            sleep(OPENING).await;
            drop(place);
        });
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
                opening.abort();
                if self.update(&config.id, |m| std::mem::take(&mut m.reported)) == Some(true) {
                    self.record(config, "online", "");
                }
            }
            let events = self.update(&config.id, |m| {
                m.set_link("online", "", String::new());
                (m.receive(message, now()), m.finished.take())
            });
            let (events, finished) = events.unwrap_or_default();
            if let Some(point) = finished {
                self.keep(&config.id, point);
            }
            for (kind, subject) in events {
                self.record(config, kind, &subject);
            }
        }
        opening.abort();
        let _ = child.wait().await;
        let text = errors.await.unwrap_or_default();
        (if online { "closed" } else { ssh::cause(&text) }, ssh::last_line(&text), online)
    }
}

/// Valeurs modifiables d'une machine.
#[derive(Deserialize)]
pub struct Edit {
    name: String,
    address: String,
    port: u16,
    account: String,
    user_key: String,
    group: String,
}

fn clean_name(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control()).take(60).collect()
}

/// Chemin d'une clé SSH de l'utilisateur. « ~ » désigne son dossier personnel.
fn user_key(text: &str) -> Result<String, (&'static str, String)> {
    let text = text.trim().trim_matches('"');
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let path = match text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")) {
        Some(rest) => PathBuf::from(home).join(rest).to_string_lossy().into_owned(),
        None => text.to_string(),
    };
    if !path.is_empty() && (path.contains('"') || !std::path::Path::new(&path).is_absolute() || !std::path::Path::new(&path).is_file()) {
        return Err(("no-key", String::new()));
    }
    Ok(path)
}

/// Les premières versions rangeaient l'identité sous l'adresse de la machine, et non sous ssh::ALIAS.
fn keep_identity(data: &std::path::Path, id: &str) {
    let file = data.join("keys").join(format!("{id}.host"));
    let Ok(text) = fs::read_to_string(&file) else { return };
    if let Some((name, key)) = text.split_once(' ')
        && name != ssh::ALIAS
    {
        let _ = replace_file(file, &format!("{} {key}", ssh::ALIAS));
    }
}

/// Machine d'un lien « podcontrol:open/compte/port/adresse ». N'importe quel site peut en fabriquer un : rien n'est
/// accepté sans contrôle. Si ce superviseur connaît la machine, sa clé et son identité vérifiée servent aussi.
#[cfg(windows)]
pub fn read_link(data: &std::path::Path, link: &str) -> Option<Config> {
    let mut parts = link.strip_prefix("podcontrol:open/")?.splitn(3, '/');
    let (account, port, address) = (parts.next()?, parts.next()?.parse().ok().filter(|p| *p != 0)?, parts.next()?);
    if !is_account(account) || !is_address(address) {
        return None;
    }
    let known: Vec<Config> = fs::read_to_string(data.join("machines.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let known = known.into_iter().find(|c| c.trusted && (&*c.address, c.port, &*c.account) == (address, port, account));
    Some(known.unwrap_or_else(|| Config {
        id: String::new(),
        name: String::new(),
        address: address.into(),
        port,
        account: account.into(),
        public_key: String::new(),
        key_type: String::new(),
        fingerprint: String::new(),
        trusted: false,
        user_key: String::new(),
        group: String::new(),
    }))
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
            public_key: text(""), key_type: text(""), fingerprint: text(""), trusted: true, user_key: text(""), group: text(""),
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
        assert_eq!(m.receive(status.clone(), 1), vec![("failed", "quadlet/b".to_string())]);
        // Le même état après une reconnexion ne répète rien.
        assert!(m.receive(status, 2).is_empty());

        let change = json!({"type": "change", "changed": {"quadlet/a": container(false, 1)}, "removed": ["quadlet/b"]});
        assert_eq!(m.receive(change, 3), vec![("restarted", "quadlet/a".to_string())]);
        assert_eq!(m.containers.keys().collect::<Vec<_>>(), ["quadlet/a"]);
        // Relance en boucle : signalée une seule fois.
        assert!(m.receive(json!({"type": "change", "changed": {"quadlet/a": container(false, 2)}, "removed": []}), 4).is_empty());

        assert_eq!(m.receive(json!({"type": "metrics", "machine": {"disk": 95}}), 5), vec![("disk-full", "95 %".to_string())]);
        // Trois mesures dans la même tranche de 5 minutes, puis une dans la suivante.
        for (now, cpu) in [(600, 2.0), (630, 4.0), (660, 9.0), (900, 1.0)] {
            m.receive(json!({"type": "metrics", "machine": {"cpu": cpu, "mem_used": 1, "mem_total": 4}}), now);
        }
        assert_eq!(m.history.len(), 4);
        assert_eq!(m.averages, [(750, 5.0, 25.0)]);
        assert_eq!(m.finished.take(), Some((750, 5.0, 25.0)));
        assert_eq!(read_points(&write_points(&m.averages), 700), m.averages);
        assert!(read_points("750,5,25\nabc\n", 800).is_empty());

        assert!(m.receive(json!({"type": "future", "x": 1}), 6).is_empty());
        assert!(m.receive(json!([1, 2]), 7).is_empty());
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

    #[cfg(windows)]
    #[test]
    fn reads_only_plain_links() {
        let read = |link| read_link(std::path::Path::new("absent"), link).map(|c| (c.account, c.port, c.address));
        assert_eq!(read("podcontrol:open/web/22/192.0.2.1"), Some(("web".into(), 22, "192.0.2.1".into())));
        for bad in ["", "podcontrol:", "podcontrol:open/web/22", "podcontrol:open/web/0/a", "podcontrol:open/web/22/a/b", "podcontrol:open/-oX/22/a",
            "podcontrol:open/web/22/-oX", "podcontrol:open/web/22/a b", "podcontrol:open/web/22/a%20b", "podcontrol:open/web/22/a\"&calc", "http://a"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
