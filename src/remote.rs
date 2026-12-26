//! Commandes sans interface pour un superviseur : une ligne de JSON par message.
//! Une clé SSH peut y être limitée ; les logs et les actions demandent alors une autorisation.
//! Le format est décrit dans docs/remote.md ; PROTOCOL change s'il devient incompatible.

use crate::backend::{self, Item, Kind};
use crate::host::Host;
use crate::lang::tr;
use crate::watch;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use std::{collections::HashMap, env, thread};

const PROTOCOL: u32 = 1;
/// Recherche des changements d'état.
const POLL: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq)]
enum Request {
    Status,
    /// Secondes entre deux mesures.
    Follow(u64),
    Logs(String),
    /// start, stop ou restart, puis le conteneur.
    Action(&'static str, String),
}

#[derive(Clone, Copy)]
struct Rights {
    logs: bool,
    actions: bool,
}

fn parse(words: &[&str]) -> Result<Request, String> {
    match words {
        ["status"] => Ok(Request::Status),
        ["follow"] => Ok(Request::Follow(30)),
        ["follow", "--interval", n] => match n.parse() {
            Ok(n @ 5..=300) => Ok(Request::Follow(n)),
            _ => Err("--interval: 5 to 300 seconds".into()),
        },
        ["logs", name] => Ok(Request::Logs(name.to_string())),
        ["start", name] => Ok(Request::Action("start", name.to_string())),
        ["stop", name] => Ok(Request::Action("stop", name.to_string())),
        ["restart", name] => Ok(Request::Action("restart", name.to_string())),
        _ => Err("expected: status | follow [--interval SECONDS] | logs NAME | start NAME | stop NAME | restart NAME".into()),
    }
}

/// Lance la commande et renvoie le code de sortie.
/// « remote » sert de commande imposée à une clé SSH : la demande vient alors du client.
pub fn main(args: &[String]) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let asked = env::var("SSH_ORIGINAL_COMMAND").unwrap_or_default();
    let remote = args.first() == Some(&"remote") && args[1..].iter().all(|a| ["--logs", "--actions"].contains(a));
    let (words, rights) = if remote {
        (client_words(&asked), Rights { logs: args.contains(&"--logs"), actions: args.contains(&"--actions") })
    } else {
        (args, Rights { logs: true, actions: true })
    };
    let result = match parse(&words) {
        Err(e) => Err(("bad-request", e)),
        Ok(Request::Action(..)) if !rights.actions => {
            Err(("actions-not-allowed", "actions are not allowed for this key".into()))
        }
        Ok(Request::Action(verb, name)) => action(verb, &name, remote),
        Ok(Request::Logs(_)) if !rights.logs => Err(("logs-not-allowed", "logs are not allowed for this key".into())),
        Ok(Request::Logs(name)) => logs(&name),
        Ok(Request::Status) => Feed::default().status(rights).map_err(|e| ("failed", e)).map(|s| send(&s).is_ok()),
        Ok(Request::Follow(interval)) => follow(Duration::from_secs(interval), rights).map_err(|e| ("failed", e)).map(|_| true),
    };
    match result {
        Ok(_) => 0,
        Err((code, message)) => {
            let _ = send(&json!({"type": "error", "code": code, "message": message}));
            1
        }
    }
}

/// Mots de la demande, jamais confiés à un shell. Le nom du programme en tête est accepté.
fn client_words(asked: &str) -> Vec<&str> {
    let mut words: Vec<&str> = asked.split_whitespace().collect();
    if words.first().is_some_and(|w| w.rsplit('/').next() == Some("podcontrol")) {
        words.remove(0);
    }
    words
}

fn send(message: &Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{message}")?;
    out.flush()
}

fn find(name: &str) -> Result<Item, (&'static str, String)> {
    let items = backend::states().map_err(|e| ("failed", e))?;
    let item = items.iter().find(|i| id(i) == name).or_else(|| items.iter().find(|i| i.name == name));
    item.cloned().ok_or_else(|| ("unknown-container", format!("no container {name}")))
}

fn action(verb: &'static str, name: &str, remote: bool) -> Result<bool, (&'static str, String)> {
    let item = find(name)?;
    if remote {
        // La machine garde sa propre trace, même si celle du superviseur disparaît.
        let what = match verb {
            "start" => tr("lancement demandé par le superviseur"),
            "stop" => tr("arrêt demandé par le superviseur"),
            _ => tr("relance demandée par le superviseur"),
        };
        watch::record(&format!("{} : {what}", item.name)).map_err(|e| ("failed", e))?;
    }
    backend::action(&item, verb).map_err(|e| ("failed", e))?;
    Ok(send(&json!({"type": "done", "time": watch::now(), "id": id(&item), "action": verb})).is_ok())
}

fn logs(name: &str) -> Result<bool, (&'static str, String)> {
    let item = &find(name)?;
    let text = backend::logs(item).map_err(|e| ("failed", e))?;
    let lines: Vec<&str> = text.lines().collect();
    Ok(send(&json!({"type": "logs", "time": watch::now(), "id": id(item), "lines": lines})).is_ok())
}

/// Un conteneur manuel peut porter le même nom qu'un Quadlet.
fn id(item: &Item) -> String {
    format!("{}/{}", if item.kind == Kind::Quadlet { "quadlet" } else { "manual" }, item.name)
}

fn state(item: &Item) -> Value {
    json!({
        "state": item.state,
        "failed": watch::is_failed(item),
        "image": item.image,
        "ports": item.ports,
        "restarts": item.restarts,
    })
}

type States = BTreeMap<String, Value>;

fn states(items: &[Item]) -> States {
    items.iter().map(|i| (id(i), state(i))).collect()
}

/// Conteneurs nouveaux ou modifiés, et identifiants de ceux qui ont disparu. None si rien ne change.
fn diff(old: &States, new: &States) -> Option<(Value, Vec<String>)> {
    let changed: Map<String, Value> =
        new.iter().filter(|(k, v)| old.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let removed: Vec<String> = old.keys().filter(|k| !new.contains_key(*k)).cloned().collect();
    (!changed.is_empty() || !removed.is_empty()).then(|| (changed.into(), removed))
}

fn round(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// Garde la mesure précédente : l'occupation du cpu se calcule entre deux mesures.
#[derive(Default)]
struct Feed {
    host: Host,
    cpu: HashMap<String, (Instant, u64)>,
    states: States,
}

impl Feed {
    fn metrics(&mut self, items: &[Item]) -> (Value, Value) {
        self.host.refresh();
        let host = &self.host;
        let machine = json!({
            "cpu": round(host.cpu() * 100.0),
            "cores": host.cores.len(),
            "load": host.load.split(' ').filter_map(|v| v.parse().ok()).collect::<Vec<f64>>(),
            "mem_used": host.mem.0 * 1024,
            "mem_total": host.mem.1 * 1024,
            "swap_used": host.swap.0 * 1024,
            "swap_total": host.swap.1 * 1024,
            "disk": watch::disk_used().ok(),
        });
        let mut now = HashMap::new();
        let mut containers = Map::new();
        for item in items {
            let Some((time, ns)) = item.cpu_time else { continue };
            let cpu = self.cpu.get(&id(item)).and_then(|(then, old)| {
                // Le compteur repart de zéro quand le conteneur est recréé.
                Some(round(ns.checked_sub(*old)? as f64 / (time - *then).as_nanos().max(1) as f64 * 100.0))
            });
            containers.insert(id(item), json!({"cpu": cpu, "mem": item.mem_bytes() as u64, "pids": item.pids.parse::<u64>().ok()}));
            now.insert(id(item), (time, ns));
        }
        self.cpu = now;
        (machine, containers.into())
    }

    /// État complet. Deux mesures à une seconde d'écart, pour connaître l'occupation du cpu.
    fn status(&mut self, rights: Rights) -> Result<Value, String> {
        self.metrics(&backend::list()?);
        thread::sleep(Duration::from_secs(1));
        let items = backend::list()?;
        let (machine, metrics) = self.metrics(&items);
        self.states = states(&items);
        Ok(json!({
            "type": "status",
            "protocol": PROTOCOL,
            "version": env!("CARGO_PKG_VERSION"),
            "time": watch::now(),
            "host": watch::host_name(),
            "account": env::var("USER").unwrap_or_default(),
            "logs_allowed": rights.logs,
            "actions_allowed": rights.actions,
            "machine": machine,
            "containers": self.states,
            "metrics": metrics,
        }))
    }
}

/// Envoie l'état complet, puis les changements dès qu'ils sont vus et les mesures à intervalle fixe.
/// S'arrête quand la connexion est fermée : l'envoi échoue alors.
fn follow(interval: Duration, rights: Rights) -> Result<(), String> {
    let mut feed = Feed::default();
    if send(&feed.status(rights)?).is_err() {
        return Ok(());
    }
    let mut measured = Instant::now();
    let mut last_error = String::new();
    loop {
        thread::sleep(POLL);
        let mut items = match backend::states() {
            Ok(items) => items,
            // Une erreur passagère ne coupe pas la connexion ; elle n'est signalée qu'une fois.
            Err(e) => {
                if e != last_error && send(&json!({"type": "error", "code": "failed", "message": e})).is_err() {
                    return Ok(());
                }
                last_error = e;
                continue;
            }
        };
        last_error.clear();
        let states = states(&items);
        if let Some((changed, removed)) = diff(&feed.states, &states) {
            if send(&json!({"type": "change", "time": watch::now(), "changed": changed, "removed": removed})).is_err() {
                return Ok(());
            }
            feed.states = states;
        }
        if measured.elapsed() >= interval {
            measured = Instant::now();
            backend::measure(&mut items);
            let (machine, metrics) = feed.metrics(&items);
            if send(&json!({"type": "metrics", "time": watch::now(), "machine": machine, "metrics": metrics})).is_err() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_known_requests() {
        assert_eq!(parse(&client_words("podcontrol status")), Ok(Request::Status));
        assert_eq!(parse(&client_words(".local/bin/podcontrol follow --interval 60")), Ok(Request::Follow(60)));
        assert_eq!(parse(&client_words("logs quadlet/web")), Ok(Request::Logs("quadlet/web".into())));
        assert_eq!(parse(&client_words("restart quadlet/web")), Ok(Request::Action("restart", "quadlet/web".into())));
        for bad in ["", "start", "stop a b", "kill web", "bash", "status; id", "status && id", "follow --interval 1", "logs", "logs a b", "remote --logs", "collecte", "podcontrol podcontrol status"] {
            assert!(parse(&client_words(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn sends_only_differences() {
        let states = |list: &[(&str, &str)]| -> States { list.iter().map(|(k, v)| (k.to_string(), json!(v))).collect() };
        let old = states(&[("a", "active"), ("b", "active"), ("c", "active")]);
        assert!(diff(&old, &old).is_none());
        let (changed, removed) = diff(&old, &states(&[("a", "active"), ("b", "failed"), ("d", "active")])).unwrap();
        assert_eq!((changed, removed), (json!({"b": "failed", "d": "active"}), vec!["c".to_string()]));
    }
}
