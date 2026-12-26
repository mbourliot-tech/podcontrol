mod backend;
mod form;
mod host;
mod pods;
mod quadlet;
mod registries;
mod resources;
mod theme;
mod timers;

use backend::{Item, Kind, Type};
use form::Form;
use host::Host;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Clear, Paragraph, Row, Table, TableState, Wrap};
use ratatui::{DefaultTerminal, Frame};
use resources::Resource;
use std::io::IsTerminal;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};
use theme::*;

const REFRESH: Duration = Duration::from_secs(2);

const TABS: [(Type, &str); 7] = [
    (Type::Container, "conteneurs"),
    (Type::Pod, "pods"),
    (Type::Volume, "volumes"),
    (Type::Network, "réseaux"),
    (Type::Secret, "secrets"),
    (Type::Registry, "registres"),
    (Type::Timer, "timers"),
];

const HELP: &str = "\
F1  h    cette aide
F2  n    créer un conteneur (formulaire)
F3  e    éditer avec le formulaire
F4  t    éditer le fichier Quadlet en texte
F5  s    lancer
F6  x    arrêter
F7  r    relancer (applique les modifications)
F8  l    logs en direct
F9  d    supprimer
F10 q    quitter
    c    console dans le conteneur (exit pour revenir)

Tab         onglet suivant (Maj+Tab : précédent)
P / M / N   trier par CPU / mémoire / nom

CPU% : 100 % correspond à un cœur entier.
Type « quadlet » : géré par un fichier .container.
Type « manuel » : créé à la main, pas d'édition ici.";

type Job = Box<dyn FnOnce() -> Msg + Send>;

enum Msg {
    Items(Result<Vec<Item>, String>),
    Resources(Type, Result<Vec<Resource>, String>),
    Logs(String, Result<String, String>),
    Done(Result<String, String>),
    Login(Result<String, String>),
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Cpu,
    Mem,
}

enum Mode {
    List,
    Help,
    /// up : lignes remontées depuis la fin ; 0 = suivi en direct.
    Logs { item: Item, text: String, up: usize, left: u16 },
    Form(Form),
    ConfirmDelete(Item),
    ConfirmResource(Resource),
    /// Effacer les données demande de retaper le nom du volume.
    ConfirmData { volume: Resource, typed: String },
    /// Texte refusé par Quadlet, gardé pour ne pas perdre la saisie.
    Invalid { file: String, text: String, error: String },
}

struct App {
    mode: Mode,
    items: Vec<Item>,
    table: TableState,
    tab: Type,
    /// Contenu de l'onglet affiché, sauf celui des conteneurs.
    resources: Vec<Resource>,
    resource_table: TableState,
    sort: Sort,
    host: Host,
    status: Result<String, String>,
    account: String,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Actions exécutées une par une : un lancement attend la fin de l'arrêt précédent.
    jobs: Sender<Job>,
    refreshing: bool,
    last_refresh: Instant,
    last_host: Instant,
}

fn main() -> io::Result<()> {
    if backend::run("id", &["-u"]).is_ok_and(|uid| uid.trim() == "0") {
        eprintln!("podcontrol est rootless : lancez-le avec le compte des conteneurs, pas en root.");
        process::exit(1);
    }
    if env::var_os("XDG_RUNTIME_DIR").is_none() {
        eprintln!("Pas de session systemd utilisateur : connectez-vous directement en SSH à ce compte (pas via su).");
        process::exit(1);
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("podcontrol a besoin d'un terminal : ajoutez -t à ssh (ssh -t compte@serveur .local/bin/podcontrol).");
        process::exit(1);
    }
    let mut terminal = ratatui::init();
    let result = App::new().run(&mut terminal);
    ratatui::restore();
    result
}

impl App {
    fn new() -> Self {
        let (tx, rx) = channel();
        let (jobs, queue) = channel::<Job>();
        let done = tx.clone();
        thread::spawn(move || queue.iter().try_for_each(|job| done.send(job())));
        let host = fs::read_to_string("/etc/hostname").unwrap_or_default();
        App {
            mode: Mode::List,
            items: Vec::new(),
            table: TableState::default(),
            tab: Type::Container,
            resources: Vec::new(),
            resource_table: TableState::default(),
            sort: Sort::Name,
            host: Host::default(),
            status: Ok("Chargement…".into()),
            account: format!("{}@{}", env::var("USER").unwrap_or_default(), host.trim()),
            tx,
            rx,
            jobs,
            refreshing: false,
            last_refresh: Instant::now(),
            last_host: Instant::now(),
        }
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        self.host.refresh();
        self.refresh();
        loop {
            if self.last_host.elapsed() >= Duration::from_secs(1) {
                self.last_host = Instant::now();
                self.host.refresh();
            }
            while let Ok(msg) = self.rx.try_recv() {
                self.receive(msg);
            }
            if !self.refreshing && self.last_refresh.elapsed() >= REFRESH {
                self.refresh();
            }
            terminal.draw(|frame| self.draw(frame))?;
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
                && !self.key(key, terminal)
            {
                return Ok(());
            }
        }
    }

    /// Travail en arrière-plan, pour ne jamais figer l'écran.
    fn spawn(&self, work: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        thread::spawn(move || tx.send(work()));
    }

    fn refresh(&mut self) {
        self.refreshing = true;
        self.last_refresh = Instant::now();
        if let Mode::Logs { item, .. } = &self.mode {
            let item = item.clone();
            self.spawn(move || Msg::Logs(item.name.clone(), backend::logs(&item)));
        } else {
            self.spawn(|| Msg::Items(backend::list()));
            if self.tab != Type::Container {
                let tab = self.tab;
                self.spawn(move || Msg::Resources(tab, resources::list(tab)));
            }
        }
    }

    fn receive(&mut self, msg: Msg) {
        match msg {
            Msg::Items(result) => {
                self.refreshing = false;
                match result {
                    Ok(mut items) => {
                        for item in &mut items {
                            let old = self.items.iter().find(|i| i.name == item.name && i.kind == item.kind);
                            item.cpu_history = old.map(|i| i.cpu_history.clone()).unwrap_or_default();
                            if let (Some((now, ns)), Some((then, old_ns))) = (item.cpu_time, old.and_then(|i| i.cpu_time)) {
                                // Le compteur repart de zéro quand le conteneur est recréé.
                                item.cpu = ns.checked_sub(old_ns).map(|d| d as f64 / (now - then).as_nanos() as f64 * 100.0);
                            }
                            host::push(&mut item.cpu_history, item.cpu.unwrap_or(0.0) / 100.0);
                        }
                        self.set_items(items);
                        if self.status.as_ref().is_ok_and(|s| s == "Chargement…") {
                            self.status = Ok(String::new());
                        }
                    }
                    Err(e) => self.status = Err(e),
                }
            }
            Msg::Resources(tab, _) if tab != self.tab => {}
            Msg::Resources(_, Err(e)) => self.status = Err(e),
            Msg::Resources(_, Ok(list)) => {
                let index = self.selected_resource().and_then(|s| list.iter().position(|r| r.name == s.name));
                let fallback = self.resource_table.selected().unwrap_or(0).min(list.len().saturating_sub(1));
                self.resource_table.select((!list.is_empty()).then_some(index.unwrap_or(fallback)));
                self.resources = list;
            }
            Msg::Logs(name, result) => {
                self.refreshing = false;
                if let Mode::Logs { item, text, .. } = &mut self.mode
                    && item.name == name
                {
                    *text = result.unwrap_or_else(|e| e).replace('\t', "    ");
                    text.retain(|c| c == '\n' || !c.is_control());
                }
            }
            Msg::Login(result) => match (&mut self.mode, result) {
                // La saisie reste à l'écran pour être corrigée.
                (Mode::Form(form), Err(e)) if form.busy => {
                    form.busy = false;
                    form.error = Some(e);
                }
                (mode, result) => {
                    if matches!(mode, Mode::Form(form) if form.busy) {
                        *mode = Mode::List;
                    }
                    self.status = result;
                    self.refresh();
                }
            },
            Msg::Done(result) => {
                self.status = result;
                self.refresh();
            }
        }
    }

    /// Remplace et trie la liste en gardant la sélection sur le même conteneur.
    fn set_items(&mut self, mut items: Vec<Item>) {
        match self.sort {
            Sort::Name => items.sort_by(|a, b| a.name.cmp(&b.name)),
            Sort::Cpu => items.sort_by(|a, b| b.cpu.unwrap_or(-1.0).total_cmp(&a.cpu.unwrap_or(-1.0))),
            Sort::Mem => items.sort_by(|a, b| b.mem_bytes().total_cmp(&a.mem_bytes())),
        }
        let index = self.selected().and_then(|s| items.iter().position(|i| i.name == s.name && i.kind == s.kind));
        let fallback = self.table.selected().unwrap_or(0).min(items.len().saturating_sub(1));
        self.table.select((!items.is_empty()).then_some(index.unwrap_or(fallback)));
        self.items = items;
    }

    fn selected(&self) -> Option<&Item> {
        self.items.get(self.table.selected()?)
    }

    fn selected_resource(&self) -> Option<&Resource> {
        self.resources.get(self.resource_table.selected()?)
    }

    /// Renvoie false pour quitter.
    fn key(&mut self, key: KeyEvent, terminal: &mut DefaultTerminal) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return false;
        }
        match &mut self.mode {
            Mode::List => return self.key_list(key.code, terminal),
            Mode::Help => self.mode = Mode::List,
            Mode::Logs { text, up, left, .. } => match key.code {
                KeyCode::Esc | KeyCode::F(10) | KeyCode::Char('q') => {
                    self.mode = Mode::List;
                    self.refresh();
                }
                KeyCode::Up => *up = (*up + 1).min(text.lines().count()),
                KeyCode::Down => *up = up.saturating_sub(1),
                KeyCode::PageUp => *up = (*up + 20).min(text.lines().count()),
                KeyCode::PageDown => *up = up.saturating_sub(20),
                KeyCode::End => *up = 0,
                KeyCode::Left => *left = left.saturating_sub(10),
                KeyCode::Right => *left += 10,
                _ => {}
            },
            Mode::Form(form) => match key.code {
                KeyCode::Esc if form.picker.is_none() => self.mode = Mode::List,
                _ if form.busy => {}
                KeyCode::F(2) | KeyCode::Char('s') if form.ty == Type::Registry && (ctrl || key.code == KeyCode::F(2)) => {
                    match form.credentials() {
                        Ok([registry, user, password]) => {
                            form.busy = true;
                            form.error = None;
                            self.spawn(move || {
                                let result = registries::login(&registry, &user, &password);
                                Msg::Login(result.map(|_| format!("Connecté à {registry}")))
                            });
                        }
                        Err(e) => form.error = Some(e),
                    }
                }
                KeyCode::F(2) | KeyCode::Char('s') if ctrl || key.code == KeyCode::F(2) => match form.save() {
                    Ok(file) => {
                        let hint = saved_hint(&file, form.ty, form.file.is_none());
                        self.saved(&file, &hint);
                    }
                    Err(e) => form.error = Some(e),
                },
                _ if ctrl => {}
                _ => form.key(key),
            },
            Mode::ConfirmDelete(item) => {
                if key.code == KeyCode::Char('o') {
                    let item = item.clone();
                    self.status = Ok(format!("Suppression de {}…", item.name));
                    let _ = self.jobs.send(Box::new(move || {
                        Msg::Done(backend::delete(&item).map(|_| format!("{} supprimé", item.name)))
                    }));
                }
                self.mode = Mode::List;
            }
            Mode::ConfirmResource(resource) => {
                let resource = resource.clone();
                self.mode = Mode::List;
                match key.code {
                    KeyCode::Char('o') => self.delete_resource(resource, false),
                    KeyCode::Char('D') if resource.ty == Type::Volume && resource.exists => {
                        self.mode = Mode::ConfirmData { volume: resource, typed: String::new() };
                    }
                    _ => {}
                }
            }
            Mode::ConfirmData { volume, typed } => match key.code {
                KeyCode::Esc => self.mode = Mode::List,
                KeyCode::Backspace => {
                    typed.pop();
                }
                KeyCode::Char(c) => typed.push(c),
                KeyCode::Enter if *typed == volume.name => {
                    let volume = volume.clone();
                    self.mode = Mode::List;
                    self.delete_resource(volume, true);
                }
                _ => {}
            },
            Mode::Invalid { file, text, .. } => match key.code {
                KeyCode::Char('e') => {
                    let (file, text) = (file.clone(), text.clone());
                    self.edit_text(file, text, terminal);
                }
                KeyCode::Esc => self.mode = Mode::List,
                _ => {}
            },
        }
        true
    }

    fn key_list(&mut self, code: KeyCode, terminal: &mut DefaultTerminal) -> bool {
        let code = match code {
            KeyCode::F(n @ 1..=10) => KeyCode::Char(['h', 'n', 'e', 't', 's', 'x', 'r', 'l', 'd', 'q'][n as usize - 1]),
            code => code,
        };
        match code {
            KeyCode::Char('h') => self.mode = Mode::Help,
            KeyCode::Tab | KeyCode::BackTab => {
                let step = if code == KeyCode::Tab { 1 } else { TABS.len() - 1 };
                let current = TABS.iter().position(|(ty, _)| *ty == self.tab).unwrap_or(0);
                self.tab = TABS[(current + step) % TABS.len()].0;
                self.resources.clear();
                self.resource_table = TableState::default();
                self.refresh();
            }
            KeyCode::Char(c @ ('N' | 'P' | 'M')) => {
                self.sort = match c {
                    'P' => Sort::Cpu,
                    'M' => Sort::Mem,
                    _ => Sort::Name,
                };
                let items = self.items.clone();
                self.set_items(items);
            }
            KeyCode::Char('q') => return false,
            KeyCode::Up if self.tab != Type::Container => self.resource_table.select_previous(),
            KeyCode::Down if self.tab != Type::Container => {
                let next = self.resource_table.selected().map_or(0, |i| i + 1);
                self.resource_table.select((!self.resources.is_empty()).then(|| next.min(self.resources.len() - 1)));
            }
            KeyCode::Up => self.table.select_previous(),
            KeyCode::Down => {
                let next = self.table.selected().map_or(0, |i| i + 1);
                self.table.select((!self.items.is_empty()).then(|| next.min(self.items.len() - 1)));
            }
            KeyCode::Char('n') => self.mode = Mode::Form(Form::create(self.tab)),
            _ if self.tab != Type::Container => {
                if let Some(resource) = self.selected_resource().cloned() {
                    self.key_resource(code, resource, terminal);
                }
            }
            _ => {
                if let Some(item) = self.selected().cloned() {
                    self.key_item(code, item, terminal);
                }
            }
        }
        true
    }

    fn key_item(&mut self, code: KeyCode, item: Item, terminal: &mut DefaultTerminal) {
        match code {
            KeyCode::Char('s') => self.action(item, "start", "Lancement"),
            KeyCode::Char('x') => self.action(item, "stop", "Arrêt"),
            KeyCode::Char('r') => self.action(item, "restart", "Relance"),
            KeyCode::Char('c') => self.console(&item, terminal),
            KeyCode::Char('l') | KeyCode::Enter => {
                self.mode = Mode::Logs { item, text: "Chargement…".into(), up: 0, left: 0 };
                self.refresh();
            }
            KeyCode::Char('e' | 't' | 'd') if item.kind == Kind::Podman => {
                self.status = Err(format!("{} n'a pas de fichier Quadlet : ni édition ni suppression ici", item.name));
            }
            KeyCode::Char('d') => {
                let timers = timers::using(&item.service);
                if timers.is_empty() {
                    self.mode = Mode::ConfirmDelete(item);
                } else {
                    self.status = Err(format!("{} est lancé par le timer {} : supprimez-le d'abord", item.name, timers.join(", ")));
                }
            }
            KeyCode::Char('e' | 't') => self.open(format!("{}.container", item.name), code, terminal),
            _ => {}
        }
    }

    /// Ouvre un shell dans le conteneur, à la place de l'interface.
    fn console(&mut self, item: &Item, terminal: &mut DefaultTerminal) {
        if !matches!(item.state.as_str(), "active" | "running") || item.container.is_empty() {
            self.status = Err(format!("{} doit être actif pour ouvrir une console", item.name));
            return;
        }
        let Ok(shell) = backend::shell(&item.container) else {
            self.status = Err(format!("Aucun shell dans {} : son image n'en contient sans doute pas", item.name));
            return;
        };
        // Sans touches de détachement, Ctrl+P garde son rôle habituel dans le shell.
        let args = ["exec", "-it", "--detach-keys", "", &item.container, &shell];
        let result = outside(terminal, || {
            println!("Console de {} — tapez exit pour revenir à podcontrol", item.name);
            process::Command::new("podman").args(args).status()
        });
        // Le code de sortie est celui de la dernière commande tapée : il ne signale pas une erreur ici.
        self.status = match result {
            Ok(_) => Ok(format!("Console de {} fermée", item.name)),
            Err(e) => Err(format!("podman : {e}")),
        };
    }

    fn key_resource(&mut self, code: KeyCode, resource: Resource, terminal: &mut DefaultTerminal) {
        let name = &resource.name;
        if resource.ty == Type::Timer {
            let verb = match code {
                KeyCode::Char('s') => "enable",
                KeyCode::Char('x') => "disable",
                KeyCode::Char('r') => "run",
                KeyCode::Char('l') | KeyCode::Enter => {
                    let mut item = Item::new(resource.used_by.join(""), Kind::Quadlet);
                    item.service = resource.real;
                    self.mode = Mode::Logs { item, text: "Chargement…".into(), up: 0, left: 0 };
                    return self.refresh();
                }
                _ => "",
            };
            if !verb.is_empty() {
                let _ = self.jobs.send(Box::new(move || Msg::Done(timers::action(&resource, verb))));
                return;
            }
        }
        if resource.ty == Type::Pod {
            let (verb, label) = match code {
                KeyCode::Char('s') => ("start", "Lancement"),
                KeyCode::Char('x') => ("stop", "Arrêt"),
                KeyCode::Char('r') => ("restart", "Relance"),
                KeyCode::Char('l') | KeyCode::Enter => {
                    if resource.file.is_none() {
                        self.status = Err(format!("{name} est manuel : lisez les logs de ses conteneurs dans leur onglet"));
                        return;
                    }
                    let mut item = Item::new(resource.name, Kind::Quadlet);
                    item.service = resource.note;
                    self.mode = Mode::Logs { item, text: "Chargement…".into(), up: 0, left: 0 };
                    return self.refresh();
                }
                _ => ("", ""),
            };
            if !verb.is_empty() {
                self.status = Ok(format!("{label} de {name}…"));
                let _ = self.jobs.send(Box::new(move || {
                    Msg::Done(pods::action(&resource, verb).map(|_| format!("{label} de {} demandé", resource.name)))
                }));
                return;
            }
        }
        match (code, &resource.file) {
            (KeyCode::Char('e' | 't'), Some(file)) => self.open(file.clone(), code, terminal),
            (KeyCode::Char('e'), _) if resource.ty == Type::Registry => {
                self.mode = Mode::Form(Form::relogin(name, &resource.info));
            }
            (KeyCode::Char('e'), _) if resource.ty == Type::Secret => {
                self.mode = Mode::Form(Form::replace_secret(name));
            }
            (KeyCode::Char('e' | 't'), None) => {
                self.status = Err(format!("{name} n'a pas de fichier Quadlet : pas d'édition ici"));
            }
            (KeyCode::Char('d'), _) if resource.is_builtin() => {
                self.status = Err("Réseau par défaut de Podman, impossible à supprimer".into());
            }
            (KeyCode::Char('d'), _) if !resource.used_by.is_empty() && !matches!(resource.ty, Type::Registry | Type::Timer) => {
                self.status = Err(format!("{name} est utilisé par {} : retirez-le d'abord", resource.used_by.join(", ")));
            }
            // Sans fichier Quadlet, il ne reste que les données à supprimer.
            (KeyCode::Char('d'), None) if resource.ty == Type::Volume => {
                self.mode = Mode::ConfirmData { volume: resource, typed: String::new() };
            }
            (KeyCode::Char('d'), _) => self.mode = Mode::ConfirmResource(resource),
            _ => {}
        }
    }

    fn delete_resource(&mut self, resource: Resource, erase_data: bool) {
        self.status = Ok(format!("Suppression de {}…", resource.name));
        let _ = self.jobs.send(Box::new(move || Msg::Done(resources::delete(&resource, erase_data))));
    }

    /// e : formulaire, t : texte.
    fn open(&mut self, file: String, code: KeyCode, terminal: &mut DefaultTerminal) {
        match backend::read_unit(&file) {
            Ok(text) if code == KeyCode::Char('e') => self.mode = Mode::Form(Form::edit(&file, &text)),
            Ok(text) => self.edit_text(file, text, terminal),
            Err(e) => self.status = Err(e),
        }
    }

    fn action(&mut self, item: Item, verb: &'static str, label: &'static str) {
        self.status = Ok(format!("{label} de {}…", item.name));
        let _ = self.jobs.send(Box::new(move || {
            Msg::Done(backend::action(&item, verb).map(|_| format!("{label} de {} demandé", item.name)))
        }));
    }

    fn saved(&mut self, file: &str, hint: &str) {
        self.status = Ok(format!("{file} enregistré — {hint}"));
        self.mode = Mode::List;
        self.refresh();
    }

    /// Édite le texte brut dans l'éditeur du compte ($VISUAL, $EDITOR ou nano).
    fn edit_text(&mut self, file: String, text: String, terminal: &mut DefaultTerminal) {
        self.mode = Mode::List;
        let dir = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let path = format!("{dir}/podcontrol-{}.{}", process::id(), Type::of(&file).ext());
        if let Err(e) = fs::write(&path, &text) {
            self.status = Err(e.to_string());
            return;
        }
        let exit = outside(terminal, || {
            process::Command::new("sh").args(["-c", "${VISUAL:-${EDITOR:-nano}} \"$1\"", "sh", &path]).status()
        });
        let edited = fs::read_to_string(&path);
        let _ = fs::remove_file(&path);
        match (exit, edited) {
            (Ok(code), Ok(new)) if code.success() => {
                if backend::read_unit(&file).is_ok_and(|current| current == new) {
                    self.status = Ok("Aucune modification".into());
                } else {
                    match backend::save(&file, &new) {
                        Ok(()) => self.saved(&file, &saved_hint(&file, Type::of(&file), false)),
                        Err(error) => self.mode = Mode::Invalid { file, text: new, error },
                    }
                }
            }
            _ => self.status = Err("L'éditeur a échoué, fichier inchangé".into()),
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.buffer_mut().set_style(area, Style::new().fg(FG).bg(BG));
        let [body, keys] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(area);
        let labels: &[(&str, &str)] = match &self.mode {
            Mode::List if self.tab == Type::Timer => &[
                ("F1", "Aide"),
                ("F2", "Créer"),
                ("F3", "Éditer"),
                ("F4", "Texte"),
                ("F5", "Activer"),
                ("F6", "Suspendre"),
                ("F7", "Exécuter"),
                ("F8", "Logs"),
                ("F9", "Suppr."),
                ("F10", "Quitter"),
            ],
            Mode::List if self.tab == Type::Registry => &[
                ("F1", "Aide"),
                ("F2", "Connecter"),
                ("F3", "Modifier"),
                ("F9", "Déconnecter"),
                ("Tab", " Onglet"),
                ("F10", "Quitter"),
            ],
            Mode::List if self.tab == Type::Secret => &[
                ("F1", "Aide"),
                ("F2", "Créer"),
                ("F3", "Remplacer"),
                ("F9", "Suppr."),
                ("Tab", " Onglet"),
                ("F10", "Quitter"),
            ],
            Mode::List if !matches!(self.tab, Type::Container | Type::Pod) => &[
                ("F1", "Aide"),
                ("F2", "Créer"),
                ("F3", "Éditer"),
                ("F4", "Texte"),
                ("F9", "Suppr."),
                ("Tab", " Onglet"),
                ("F10", "Quitter"),
            ],
            Mode::List => &[
                ("F1", "Aide"),
                ("F2", "Créer"),
                ("F3", "Éditer"),
                ("F4", "Texte"),
                ("F5", "Lancer"),
                ("F6", "Arrêter"),
                ("F7", "Relancer"),
                ("F8", "Logs"),
                ("F9", "Suppr."),
                ("F10", "Quitter"),
            ],
            Mode::Help => &[("Échap", " Retour")],
            Mode::Logs { .. } => &[("↑↓", " Défiler"), ("←→", " Décaler"), ("Fin", " Suivre"), ("Échap", " Retour")],
            Mode::Form(form) if form.picker.is_some() => &[("↑↓", " Choisir"), ("Entrée", " Valider"), ("Échap", " Retour")],
            Mode::Form(form) if form.pickable().is_some() => &[("F2", " Enregistrer"), ("F3", " Choisir dans la liste"), ("Entrée", " Ajouter une ligne"), ("Échap", " Annuler")],
            Mode::Form(_) => &[("F2", " Enregistrer"), ("↑↓", " Champ"), ("Entrée", " Ajouter une ligne (•)"), ("Échap", " Annuler")],
            Mode::ConfirmData { .. } => &[("Entrée", " Effacer les données"), ("Échap", " Annuler")],
            Mode::ConfirmResource(r) if r.ty == Type::Volume && r.exists => {
                &[("o", " Supprimer le fichier seulement"), ("D", " Effacer aussi les données"), ("Échap", " Annuler")]
            }
            Mode::ConfirmResource(r) if r.ty == Type::Registry => &[("o", " Se déconnecter"), ("Échap", " Annuler")],
            Mode::ConfirmDelete(_) | Mode::ConfirmResource(_) => &[("o", " Supprimer"), ("Échap", " Annuler")],
            Mode::Invalid { .. } => &[("e", " Corriger"), ("Échap", " Abandonner")],
        };
        let gap = if area.width >= 92 { "  " } else { "" };
        let spans = labels.iter().flat_map(|(key, label)| [key.fg(KEY).bold(), Span::from(*label), Span::from(gap)]);
        let mut line = Line::from_iter(spans);
        if area.width >= 112 && self.tab == Type::Container && matches!(self.mode, Mode::List) {
            line.extend(["c".fg(KEY).bold(), " Console".into()]);
        }
        frame.render_widget(line, keys);

        // Les fenêtres d'aide et de confirmation s'affichent par-dessus la liste.
        if matches!(self.mode, Mode::List | Mode::Help | Mode::ConfirmDelete(_) | Mode::ConfirmResource(_) | Mode::ConfirmData { .. }) {
            self.draw_dashboard(frame, body);
        }
        match &self.mode {
            Mode::List => {}
            Mode::Help => {
                let block = frame_box(concat!("podcontrol ", env!("CARGO_PKG_VERSION")), INFO);
                let area = body.centered(Constraint::Max(66), Constraint::Max(HELP.lines().count() as u16 + 2));
                frame.render_widget(Clear, area);
                frame.render_widget(Paragraph::new(HELP).style(Style::new().fg(FG).bg(BG)).block(block), area);
            }
            Mode::ConfirmDelete(item) => popup(
                frame,
                body,
                format!(
                    "Arrêter {0} et supprimer définitivement {0}.container ?\n\nLes volumes et l'image sont conservés.",
                    item.name
                ),
            ),
            Mode::ConfirmResource(r) => {
                let file = r.file.as_deref().unwrap_or(&r.name);
                let text = match r.ty {
                    Type::Volume if r.exists => format!(
                        "Supprimer {file} ?\n\no : le fichier seulement, les données restent dans {}.\nD : le fichier et les données.",
                        r.real
                    ),
                    Type::Timer => format!("Supprimer le timer {} ?\n\nLe conteneur {} est conservé.", r.name, r.used_by.join("")),
                    Type::Registry if r.used_by.is_empty() => format!("Se déconnecter de {file} ?"),
                    Type::Registry => format!(
                        "Se déconnecter de {file} ?\n\nSes images privées ne pourront plus être téléchargées pour : {}.",
                        r.used_by.join(", ")
                    ),
                    Type::Secret => format!("Supprimer définitivement le secret {file} ?\n\nSa valeur sera perdue."),
                    _ => format!("Supprimer définitivement {file} ?"),
                };
                popup(frame, body, text);
            }
            Mode::ConfirmData { volume, typed } => popup(
                frame,
                body,
                format!(
                    "Les données de {} seront effacées définitivement.\nPour confirmer, tapez : {}\n\n> {typed}▏",
                    volume.real, volume.name
                ),
            ),
            Mode::Logs { item, text, up, left } => {
                let title = format!("logs de {}{}", item.name, if *up == 0 { " (en direct)" } else { "" });
                let block = frame_box(&title, DETAIL_BOX);
                let height = block.inner(body).height as usize;
                let lines: Vec<&str> = text.lines().collect();
                let start = lines.len().saturating_sub(height).saturating_sub(*up);
                let visible: Vec<Line> = lines.iter().skip(start).take(height).map(|l| Line::from(*l)).collect();
                frame.render_widget(Paragraph::new(visible).scroll((0, *left)).block(block), body);
            }
            Mode::Form(form) => {
                let title = form.file.clone().unwrap_or_else(|| match form.ty {
                    Type::Container => "nouveau conteneur".into(),
                    Type::Pod => "nouveau pod".into(),
                    Type::Volume => "nouveau volume".into(),
                    Type::Network => "nouveau réseau".into(),
                    Type::Secret => "nouveau secret".into(),
                    Type::Registry => "connexion à un registre".into(),
                    Type::Timer => "nouveau timer".into(),
                });
                let block = frame_box(&title, CPU_BOX);
                let inner = block.inner(body);
                frame.render_widget(block, body);
                draw_form(frame, inner, form);
            }
            Mode::Invalid { file, error, .. } => {
                let by = if Type::of(file) == Type::Timer { "systemd" } else { "Quadlet" };
                let text = format!("{by} refuse ce fichier, rien n'a été enregistré :\n\n{error}");
                let block = frame_box(&format!("{file} invalide"), BAD);
                frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(block), body);
            }
        }
    }

    fn draw_dashboard(&mut self, frame: &mut Frame, area: Rect) {
        let cpu_height = (area.height * 3 / 10).clamp(8, 14);
        let [cpu, rest] = Layout::vertical([Constraint::Length(cpu_height), Constraint::Min(4)]).areas(area);
        self.draw_cpu(frame, cpu);
        // Terminal étroit : la liste prend toute la largeur.
        if area.width < 100 {
            return self.draw_tab(frame, rest);
        }
        let [side, list] = Layout::horizontal([Constraint::Length(38), Constraint::Min(40)]).areas(rest);
        let [mem, detail] = Layout::vertical([Constraint::Fill(2), Constraint::Min(9)]).areas(side);
        self.draw_mem(frame, mem);
        match self.tab {
            Type::Container => self.draw_detail(frame, detail),
            _ => self.draw_resource_detail(frame, detail),
        }
        self.draw_tab(frame, list);
    }

    fn draw_tab(&mut self, frame: &mut Frame, area: Rect) {
        match self.tab {
            Type::Container => self.draw_list(frame, area),
            Type::Pod => self.draw_pods(frame, area),
            Type::Timer => self.draw_timers(frame, area),
            _ => self.draw_resources(frame, area),
        }
    }

    /// Cadre de la liste : onglets en haut, dernier message en bas.
    fn list_block(&self) -> Block<'static> {
        let status = match &self.status {
            Ok(s) => s.clone().fg(INFO),
            Err(e) => e.replace('\n', " | ").fg(BAD),
        };
        let mut block = frame_box("", LIST_BOX).title_bottom(status);
        for (ty, label) in TABS {
            block = block.title(if ty == self.tab { format!(" {label} ").fg(BG).bg(LIST_BOX).bold() } else { label.fg(DIM) });
        }
        block
    }

    fn draw_resource_detail(&self, frame: &mut Frame, area: Rect) {
        let Some(r) = self.selected_resource() else {
            return frame.render_widget(frame_box("détail", DETAIL_BOX), area);
        };
        let row = |label: &str, value: &str| Line::from(vec![format!("{label:<8}").fg(DIM), value.to_string().into()]);
        let used = if r.used_by.is_empty() { "personne".into() } else { r.used_by.join(", ") };
        if r.ty == Type::Pod {
            let (state, state_color) = state_label(&r.driver);
            let mut lines = vec![
                Line::from(vec!["État    ".fg(DIM), state.to_string().fg(state_color).bold()]),
                row("Fichier", r.file.as_deref().unwrap_or("aucun")),
                row("Ports", &r.info),
            ];
            for name in &r.used_by {
                let (state, state_color) = self.member_state(name);
                lines.push(Line::from(vec![format!("{name} ").into(), state.to_string().fg(state_color)]));
            }
            return frame.render_widget(Paragraph::new(lines).block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        if r.ty == Type::Timer {
            let lines = vec![
                row("Lance", &used),
                row("Horaire", &r.note),
                row("Suivant", &r.info),
                row("Dernier", &r.driver),
            ];
            let text = Paragraph::new(lines).wrap(Wrap { trim: false });
            return frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        if r.ty == Type::Registry {
            let kept = if r.driver == registries::DURABLE { "conservée au redémarrage" } else { "perdue au redémarrage" };
            let lines = vec![row("Compte", &r.info), row("Session", kept), row("Utilisé", &used)];
            let text = Paragraph::new(lines).wrap(Wrap { trim: false });
            return frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        let info = match r.ty {
            Type::Network => "Réseau",
            Type::Secret => "Modifié",
            _ => "Dossier",
        };
        let lines = vec![
            row("Fichier", r.file.as_deref().unwrap_or("aucun")),
            row("Podman", &r.real),
            row("Driver", &r.driver),
            row("Utilisé", &used),
            row(info, &r.info),
        ];
        let text = Paragraph::new(lines).wrap(Wrap { trim: false });
        frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
    }

    /// État d'un conteneur de pod, connu par l'onglet conteneurs.
    fn member_state(&self, name: &str) -> (&str, Color) {
        self.items.iter().find(|i| i.name == name).map_or(("-", DIM), |i| state_label(&i.state))
    }

    fn draw_pods(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = state_label(&r.driver);
            let (kind, kind_color) = if r.file.is_some() { ("quadlet", INFO) } else { ("manuel", DIM) };
            // Chaque conteneur prend la couleur de son état.
            let members = r.used_by.iter().map(|name| format!("{name} ").fg(self.member_state(name).1));
            Row::new(vec![
                Cell::from(r.name.as_str().fg(TITLE).bold()),
                Cell::from(state.fg(state_color)),
                Cell::from(kind.fg(kind_color)),
                Cell::from(r.info.as_str().fg(INFO)),
                Cell::from(Line::from_iter(members)),
            ])
        });
        let widths = [
            Constraint::Fill(1),
            Constraint::Length(14),
            Constraint::Length(7),
            Constraint::Fill(1),
            Constraint::Fill(2),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new(["NOM", "ÉTAT", "TYPE", "PORTS", "CONTENEURS"]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_timers(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = match r.exists {
                _ if r.info == timers::INVALID => ("invalide", BAD),
                true => ("actif", OK),
                false => ("suspendu", DIM),
            };
            let last_color = match r.driver.as_str() {
                d if d.contains("échec") => BAD,
                d if d.contains("réussi") => OK,
                "en cours" => WARN,
                _ => DIM,
            };
            Row::new(vec![
                Cell::from(r.name.as_str().fg(TITLE).bold()),
                Cell::from(state.fg(state_color)),
                Cell::from(r.info.as_str().fg(INFO)),
                Cell::from(r.driver.as_str().fg(last_color)),
                Cell::from(r.used_by.join("").fg(MEM_TEXT)),
            ])
        });
        let widths = [
            Constraint::Fill(1),
            Constraint::Length(8),
            Constraint::Length(13),
            Constraint::Length(23),
            Constraint::Fill(1),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new(["NOM", "ÉTAT", "PROCHAINE", "DERNIÈRE", "CONTENEUR"]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_resources(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = match (r.exists, r.ty) {
                (_, Type::Registry) => ("enregistré", OK),
                (true, _) => ("créé", OK),
                (false, _) => ("pas encore", DIM),
            };
            let (kind, kind_color) = match (&r.file, r.ty) {
                (Some(_), _) => ("quadlet", INFO),
                (None, Type::Secret) => ("podman", DIM),
                (None, Type::Registry) => (r.driver.as_str(), if r.driver == registries::DURABLE { INFO } else { WARN }),
                (None, _) => ("manuel", DIM),
            };
            let info = if r.ty == Type::Volume { &r.real } else { &r.info };
            Row::new(vec![
                Cell::from(r.name.as_str().fg(TITLE).bold()),
                Cell::from(state.fg(state_color)),
                Cell::from(kind.fg(kind_color)),
                Cell::from(info.as_str().fg(MEM_TEXT)),
                Cell::from(r.used_by.join(", ").fg(WARN)),
            ])
        });
        let info = match self.tab {
            Type::Network => "SOUS-RÉSEAU",
            Type::Secret => "MODIFIÉ",
            Type::Registry => "UTILISATEUR",
            _ => "NOM PODMAN",
        };
        let widths = [
            Constraint::Fill(1),
            Constraint::Length(10),
            Constraint::Length(7),
            Constraint::Fill(1),
            Constraint::Fill(1),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new(["NOM", "ÉTAT", "TYPE", info, "UTILISÉ PAR"]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_cpu(&self, frame: &mut Frame, area: Rect) {
        let host = &self.host;
        let account = tab(vec![self.account.clone().fg(TITLE).bold(), " rootless".fg(OK)], CPU_BOX);
        let uptime = tab(vec!["up ".fg(DIM), host.uptime.clone().into()], CPU_BOX);
        let block = frame_box("cpu", CPU_BOX).title(account.centered()).title(uptime.right_aligned());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let side_width = (inner.width / 2).min(42);
        let [left, side] = Layout::horizontal([Constraint::Min(10), Constraint::Length(side_width)]).areas(inner);
        frame.render_widget(Paragraph::new(graph(&host.cpu_history, left.width as usize, left.height as usize, &CPU)), left);

        let total = format!("{:.0}%", host.cpu() * 100.0).fg(color(&CPU, host.cpu())).bold();
        let block = frame_box("total ", OFF).title(total);
        let inner = block.inner(side);
        frame.render_widget(block, side);
        let gauge = |label: String, ratio: f64| {
            let mut spans = vec![format!("{label:<4}").fg(TITLE).bold()];
            spans.extend(meter(ratio, (inner.width as usize).saturating_sub(9), &CPU));
            spans.push(format!("{:>4.0}%", ratio * 100.0).fg(color(&CPU, ratio)));
            Line::from(spans)
        };
        // Trop de cœurs pour la hauteur : une seule jauge moyenne.
        let mut lines: Vec<Line> = if host.cores.len() < inner.height as usize {
            host.cores.iter().enumerate().map(|(i, r)| gauge(format!("C{i}"), *r)).collect()
        } else {
            vec![gauge("Moy".into(), host.cpu())]
        };
        lines.push(Line::from(vec!["Charge ".fg(DIM), host.load.as_str().into()]));
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn draw_mem(&self, frame: &mut Frame, area: Rect) {
        let block = frame_box("mémoire", MEM_BOX);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let width = inner.width as usize;
        let mut lines = Vec::new();
        for (label, (used, total)) in [("Utilisée", self.host.mem), ("Swap", self.host.swap)] {
            let ratio = used as f64 / total.max(1) as f64;
            let amount = format!("{} / {}", human(used), human(total));
            lines.push(Line::from(vec![format!("{label:<10}").fg(TITLE).bold(), format!("{amount:>0$}", width - 10).into()]));
            let mut spans = meter(ratio, width - 5, &MEM);
            spans.push(format!("{:>4.0}%", ratio * 100.0).fg(color(&MEM, ratio)));
            lines.push(Line::from(spans));
        }
        let left = (inner.height as usize).saturating_sub(lines.len());
        if left > 0 {
            lines.extend(graph(&self.host.mem_history, width, left, &MEM));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn draw_detail(&self, frame: &mut Frame, area: Rect) {
        let Some(item) = self.selected() else {
            return frame.render_widget(frame_box("détail", DETAIL_BOX), area);
        };
        let block = frame_box(&item.name, DETAIL_BOX);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let (state, state_color) = state_label(&item.state);
        let row = |label: &str, value: Span<'static>| Line::from(vec![format!("{label:<8}").fg(DIM), value]);
        let mut lines = vec![
            row("État", state.to_string().fg(state_color).bold()),
            row("Depuis", item.status.clone().into()),
            row("Image", short_image(&item.image).to_string().fg(INFO)),
            row("Ports", item.ports.replace("0.0.0.0:", "").fg(INFO)),
            row("Cpu", item.cpu.map_or("-".fg(DIM), |c| format!("{c:.1}%").fg(color(&CPU, c / 100.0)).bold())),
        ];
        let left = (inner.height as usize).saturating_sub(lines.len());
        if left > 0 {
            lines.extend(graph(&item.cpu_history, inner.width as usize, left, &CPU));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn draw_list(&mut self, frame: &mut Frame, area: Rect) {
        let count = |color| self.items.iter().filter(|i| state_label(&i.state).1 == color).count();
        let (active, failed) = (count(OK), count(BAD));
        let failures = match failed {
            // Terminal étroit : les onglets prennent presque toute la largeur.
            0 if area.width < 92 => String::new(),
            _ if area.width < 92 => format!(" {failed} KO"),
            _ => format!(" {failed} en échec"),
        };
        let summary = vec![
            format!("{active}/{} actifs", self.items.len()).fg(OK),
            failures.fg(if failed > 0 { BAD } else { DIM }),
        ];
        let block = self.list_block().title(tab(summary, LIST_BOX).right_aligned());

        let right_cell = |text: String| Cell::from(Line::from(text).alignment(Alignment::Right));
        let dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
        let rows = self.items.iter().map(|i| {
            let (label, state_color) = state_label(&i.state);
            let cpu = i.cpu.map_or("-".into(), |c| format!("{c:.1}"));
            let cpu_color = i.cpu.map_or(DIM, |c| color(&CPU, c / 100.0));
            let (kind, kind_color) = if i.kind == Kind::Quadlet { ("quadlet", INFO) } else { ("manuel", DIM) };
            Row::new(vec![
                Cell::from(i.name.as_str().fg(TITLE).bold()),
                Cell::from(label.fg(state_color)),
                Cell::from(kind.fg(kind_color)),
                Cell::from(graph(&i.cpu_history, 5, 1, &CPU).remove(0)),
                right_cell(cpu).style(Style::new().fg(cpu_color)),
                right_cell(dash(&i.mem)).style(Style::new().fg(MEM_TEXT)),
                right_cell(dash(&i.pids)).style(Style::new().fg(WARN)),
                Cell::from(i.ports.replace("0.0.0.0:", "").fg(INFO)),
            ])
        });
        let sorted = |title: &str, sort: Sort, right: bool| {
            let active = self.sort == sort;
            let text = if active { format!("{title}▼") } else { title.to_string() };
            let cell = if right { right_cell(text) } else { Cell::from(text) };
            if active { cell.style(Style::new().fg(WARN)) } else { cell }
        };
        let header = Row::new(vec![
            sorted("NOM", Sort::Name, false),
            Cell::from("ÉTAT"),
            Cell::from("TYPE"),
            Cell::from(""),
            sorted("CPU%", Sort::Cpu, true),
            sorted("MÉM", Sort::Mem, true),
            right_cell("PIDS".into()),
            Cell::from("PORTS"),
        ]);
        let widths = [
            Constraint::Fill(1),
            Constraint::Length(14),
            Constraint::Length(7),
            Constraint::Length(5),
            Constraint::Length(6),
            Constraint::Length(8),
            Constraint::Length(4),
            Constraint::Fill(1),
        ];
        let table = Table::new(rows, widths)
            .header(header.style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(block);
        frame.render_stateful_widget(table, area, &mut self.table);
    }
}

/// Rend le terminal à un autre programme, puis réaffiche l'interface.
fn outside<T>(terminal: &mut DefaultTerminal, work: impl FnOnce() -> T) -> T {
    ratatui::restore();
    let result = work();
    *terminal = ratatui::init();
    result
}

fn saved_hint(file: &str, ty: Type, new: bool) -> String {
    match (ty, new) {
        (Type::Timer, _) => return timers::summary(file),
        (Type::Container, true) => "F5 pour lancer",
        (Type::Container | Type::Pod, false) => "F7 pour appliquer",
        (Type::Pod, true) => "à choisir dans le champ « Pod » de ses conteneurs (F3)",
        (Type::Secret, true) => "F3 sur « Secret » dans un conteneur pour l'utiliser",
        (Type::Secret, false) => "F7 sur les conteneurs qui l'utilisent pour appliquer",
        (_, true) => "sera créé au lancement d'un conteneur qui l'utilise",
        (_, false) => "s'il existe déjà chez Podman, il n'est pas modifié",
    }
    .into()
}

/// Fenêtre de confirmation centrée.
fn popup(frame: &mut Frame, body: Rect, text: String) {
    let area = body.centered(Constraint::Max(72), Constraint::Max(8));
    frame.render_widget(Clear, area);
    let text = Paragraph::new(text).wrap(Wrap { trim: false }).style(Style::new().fg(FG).bg(BG));
    frame.render_widget(text.block(frame_box("supprimer", BAD)), area);
}

/// « docker.io/library/nginx:alpine » devient « nginx:alpine ».
fn short_image(image: &str) -> &str {
    image.trim_start_matches("docker.io/library/")
}

fn human(kib: u64) -> String {
    if kib >= 1 << 20 { format!("{:.2}G", kib as f64 / (1 << 20) as f64) } else { format!("{}M", kib >> 10) }
}

fn state_label(state: &str) -> (&str, Color) {
    match state {
        "active" | "running" => ("actif", OK),
        "activating" | "reloading" => ("démarrage…", WARN),
        "deactivating" | "stopping" => ("arrêt…", WARN),
        "degraded" => ("dégradé", WARN),
        "auto-restart" => ("échec, relance", BAD),
        "failed" => ("en échec", BAD),
        "inactive" | "exited" | "created" | "stopped" => ("arrêté", DIM),
        "not-found" => ("invalide", BAD),
        other => (other, WARN),
    }
}

fn draw_form(frame: &mut Frame, area: Rect, form: &Form) {
    const LABEL: u16 = 24;
    let error_height = if form.error.is_some() || form.busy { 4 } else { 0 };
    let [fields, error] = Layout::vertical([Constraint::Min(1), Constraint::Length(error_height)]).areas(area);
    if form.busy {
        frame.render_widget("Connexion au registre…".fg(WARN), error);
    } else if let Some(e) = &form.error {
        frame.render_widget(Paragraph::new(e.as_str()).fg(BAD).wrap(Wrap { trim: false }), error);
    }

    let top = (form.selected + 1).saturating_sub(fields.height as usize);
    let width = fields.width.saturating_sub(LABEL + 1) as usize;
    let skip = form.cursor.saturating_sub(width);
    let lines: Vec<Line> = form
        .rows
        .iter()
        .enumerate()
        .skip(top)
        .map(|(i, row)| {
            let field = &form.fields[row.field];
            let first = i == 0 || form.rows[i - 1].field != row.field;
            let label = if first { field.label } else { "" };
            let bullet = if field.list { "•" } else { " " };
            let label = Span::from(format!("{label:<21}{bullet}  "));
            let text = if form.is_masked(row) { "•".repeat(row.text.chars().count()) } else { row.text.clone() };
            if i == form.selected {
                Line::from(vec![label.fg(INFO).bold(), Span::from(text.chars().skip(skip).collect::<String>())])
            } else {
                Line::from(vec![label.fg(DIM), Span::from(text)])
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), fields);
    frame.set_cursor_position((
        fields.x + LABEL + (form.cursor - skip) as u16,
        fields.y + (form.selected - top) as u16,
    ));

    if let Some(picker) = &form.picker {
        let area = area.centered(Constraint::Max(50), Constraint::Max(picker.options.len() as u16 + 2));
        let rows = picker.options.iter().map(|o| Row::new([o.as_str()]));
        let table = Table::new(rows, [Constraint::Fill(1)])
            .style(Style::new().fg(FG).bg(BG))
            .row_highlight_style(SELECTED)
            .block(frame_box("choisir", INFO));
        frame.render_widget(Clear, area);
        frame.render_stateful_widget(table, area, &mut TableState::default().with_selected(picker.selected));
    }
}
