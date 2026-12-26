#[macro_use]
mod lang;
mod archive;
mod backend;
mod files;
mod form;
mod host;
mod images;
mod models;
mod panels;
mod pods;
mod quadlet;
mod registries;
mod remote;
mod resources;
mod theme;
mod timers;
mod watch;

use backend::{Item, Kind, Type};
use form::Form;
use host::Host;
use lang::tr;
use panels::{PANELS, Panels, SIDES};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Cell, Clear, Paragraph, Row, Table, TableState, Wrap};
use ratatui::{DefaultTerminal, Frame};
use resources::Resource;
use std::io::IsTerminal;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, fs, io, mem, process, thread};
use theme::*;

const REFRESH: Duration = Duration::from_secs(2);

const TABS: [(Type, &str); 8] = [
    (Type::Container, "conteneurs"),
    (Type::Pod, "pods"),
    (Type::Image, "images"),
    (Type::Volume, "volumes"),
    (Type::Network, "réseaux"),
    (Type::Secret, "secrets"),
    (Type::Registry, "registres"),
    (Type::Timer, "timers"),
];

/// Périodes de l'historique, en heures.
const PERIODS: [(u64, &str); 4] = [(1, "1 heure"), (6, "6 heures"), (24, "24 heures"), (168, "7 jours")];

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
    f    fichiers du conteneur : modifier, ajouter, valider
    g    historique du conteneur (cpu et mémoire)
    m    créer un conteneur à partir d'un modèle
    A    surveillance et alertes
    E I  exporter, importer la configuration
  T D L  couleurs, disposition des panneaux, langue

Tab         onglet suivant (Maj+Tab : précédent)
P / M / N   trier par CPU / mémoire / nom
Type « manuel » : créé à la main, pas d'édition ici.";

const HELP_EN: &str = "\
F1  h    this help
F2  n    create a container (form)
F3  e    edit with the form
F4  t    edit the Quadlet file as text
F5  s    start
F6  x    stop
F7  r    restart (applies changes)
F8  l    live logs
F9  d    delete
F10 q    quit
    c    console in the container (exit to return)
    f    files of the container: edit, add, confirm
    g    history of the container (cpu and memory)
    m    create a container from a template
    A    monitoring and alerts
    E I  export, import the configuration
  T D L  colors, panel layout, language

Tab         next tab (Shift+Tab: previous)
P / M / N   sort by CPU / memory / name
\"manual\" type: created by hand, cannot be edited here.";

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
    /// Fichiers du serveur reliés à un conteneur.
    Files { item: Item, links: Vec<files::Link>, table: TableState },
    ConfirmUnlink { item: Item, link: files::Link },
    ConfirmBake { item: Item },
    /// up : lignes passées en haut de la liste.
    Alerts { active: bool, url: String, events: Vec<String>, up: usize },
    History { name: String, hours: u64 },
    /// before : couleurs à remettre si on annule ; typed : code en cours de saisie.
    Colors { selected: usize, before: Palette, typed: Option<String> },
    /// before : disposition à remettre si on annule.
    Layout { selected: usize, before: Panels },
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
    panels: Panels,
    /// Partie de l'écran au-dessus des touches.
    body: Rect,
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
    lang::load();
    if backend::run("id", &["-u"]).is_ok_and(|uid| uid.trim() == "0") {
        eprintln!("{}", tr("podcontrol est rootless : lancez-le avec le compte des conteneurs, pas en root."));
        process::exit(1);
    }
    if env::var_os("XDG_RUNTIME_DIR").is_none() {
        eprintln!("{}", tr("Pas de session systemd utilisateur : connectez-vous directement en SSH à ce compte (pas via su)."));
        process::exit(1);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some("status" | "follow" | "logs" | "start" | "stop" | "restart" | "remote") = args.first().map(String::as_str) {
        process::exit(remote::main(&args));
    }
    if args.first().is_some_and(|a| a == "collecte") {
        if let Err(e) = watch::collect() {
            eprintln!("{e}");
            process::exit(1);
        }
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("{}", tr("podcontrol a besoin d'un terminal : ajoutez -t à ssh (ssh -t compte@serveur .local/bin/podcontrol)."));
        process::exit(1);
    }
    theme::load();
    lang::keep();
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
            panels: panels::load(),
            body: Rect::ZERO,
            status: Ok(tr("Chargement…").into()),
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
            terminal.draw(|frame| {
                self.draw(frame);
                paint(frame.buffer_mut());
            })?;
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
                if let Mode::Alerts { events, up, .. } = &mut self.mode {
                    let old = mem::replace(events, watch::events()).len();
                    // Si on a défilé, les nouveaux événements ne déplacent pas la lecture.
                    if *up > 0 {
                        *up = (*up + events.len().saturating_sub(old)).min(events.len().saturating_sub(1));
                    }
                }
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
                        if self.status.as_ref().is_ok_and(|s| s == tr("Chargement…")) {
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
            Mode::Colors { selected, before, typed } => {
                let mut colors = palette();
                let last = ROLES.len() - 1;
                match (key.code, typed) {
                    (KeyCode::Char(c), Some(text)) if text.len() < 7 && (c == '#' || c.is_ascii_hexdigit()) => text.push(c),
                    (KeyCode::Backspace, Some(text)) => {
                        text.pop();
                    }
                    (KeyCode::Enter, typed @ Some(_)) => {
                        if let Some(color) = parse_hex(&typed.take().unwrap_or_default()) {
                            colors[*selected] = color;
                        }
                    }
                    (KeyCode::Esc, typed @ Some(_)) => *typed = None,
                    (_, Some(_)) => {}
                    (KeyCode::Enter, typed) => *typed = Some("#".into()),
                    (KeyCode::Up, _) => *selected = selected.saturating_sub(1),
                    (KeyCode::Down, _) => *selected = (*selected + 1).min(last),
                    (KeyCode::Left, _) => colors[*selected] = shift(colors[*selected], -10.0, 0.0),
                    (KeyCode::Right, _) => colors[*selected] = shift(colors[*selected], 10.0, 0.0),
                    (KeyCode::Char('+'), _) => colors[*selected] = shift(colors[*selected], 0.0, 0.05),
                    (KeyCode::Char('-'), _) => colors[*selected] = shift(colors[*selected], 0.0, -0.05),
                    (KeyCode::F(5), _) => {
                        let next = PRESETS.iter().position(|(_, p)| *p == colors).map_or(0, |i| i + 1);
                        colors = PRESETS[next % PRESETS.len()].1;
                    }
                    (KeyCode::F(2), _) => {
                        self.status = theme::save().map(|_| tr("Couleurs enregistrées").into());
                        self.mode = Mode::List;
                    }
                    (KeyCode::Esc, _) => {
                        colors = *before;
                        self.mode = Mode::List;
                    }
                    _ => {}
                }
                set_palette(colors);
            }
            Mode::Layout { selected, before } => {
                let (panel, area) = (*selected, self.body);
                let panels = &mut self.panels;
                match key.code {
                    KeyCode::Tab => *selected = (panel + 1) % PANELS.len(),
                    KeyCode::BackTab => *selected = (panel + PANELS.len() - 1) % PANELS.len(),
                    KeyCode::Up => panels.place(panel, Some(panels::TOP)),
                    KeyCode::Down => panels.place(panel, Some(panels::BOTTOM)),
                    KeyCode::Left => panels.place(panel, Some(panels::LEFT)),
                    KeyCode::Right => panels.place(panel, Some(panels::RIGHT)),
                    KeyCode::Char(c @ ('+' | '-')) => panels.resize(panel, c == '+', area),
                    KeyCode::PageUp => panels.resize_share(panel, true, area),
                    KeyCode::PageDown => panels.resize_share(panel, false, area),
                    KeyCode::Enter => panels.reorder(panel),
                    KeyCode::Char(' ') => {
                        let side = if panels.side[panel].is_some() { None } else { panels::DEFAULT.side[panel] };
                        panels.place(panel, side);
                    }
                    KeyCode::F(5) => *panels = panels::DEFAULT,
                    KeyCode::F(2) => {
                        self.status = panels::save(panels).map(|_| tr("Disposition enregistrée").into());
                        self.mode = Mode::List;
                    }
                    KeyCode::Esc => {
                        *panels = *before;
                        self.mode = Mode::List;
                    }
                    _ => {}
                }
            }
            Mode::History { hours, .. } => {
                let at = PERIODS.iter().position(|(h, _)| h == hours).unwrap_or(0);
                match key.code {
                    KeyCode::Left => *hours = PERIODS[at.saturating_sub(1)].0,
                    KeyCode::Right => *hours = PERIODS[(at + 1).min(PERIODS.len() - 1)].0,
                    KeyCode::Esc | KeyCode::F(10) | KeyCode::Char('q') => self.mode = Mode::List,
                    _ => {}
                }
            }
            Mode::Alerts { active, url, events, up } => match key.code {
                KeyCode::Esc | KeyCode::F(10) | KeyCode::Char('q') => self.mode = Mode::List,
                KeyCode::Up => *up = up.saturating_sub(1),
                KeyCode::Down => *up = (*up + 1).min(events.len().saturating_sub(1)),
                KeyCode::F(2) | KeyCode::Char('n') => self.mode = Mode::Form(Form::single(Type::Alert, url.clone())),
                KeyCode::F(5) | KeyCode::Char('s') => {
                    let result = if *active { watch::disable() } else { watch::enable() };
                    let done = if *active { tr("Surveillance arrêtée, l'historique est gardé") } else { tr("Surveillance activée") };
                    self.status = result.map(|_| done.into());
                    self.show_alerts();
                }
                KeyCode::F(7) | KeyCode::Char('r') => {
                    self.status = Ok(tr("Envoi…").into());
                    self.spawn(|| {
                        let text = t!("{} : essai d'alerte de podcontrol", "{}: podcontrol test alert", watch::host_name());
                        Msg::Done(watch::notify(&text).map(|_| tr("Alerte d'essai envoyée").into()))
                    });
                }
                _ => {}
            },
            Mode::Files { item, links, table } => {
                let item = item.clone();
                let link = table.selected().and_then(|i| links.get(i)).cloned();
                match (key.code, link) {
                    (KeyCode::Esc | KeyCode::F(10) | KeyCode::Char('q'), _) => self.mode = Mode::List,
                    (KeyCode::Up, _) => table.select_previous(),
                    (KeyCode::Down, _) => {
                        let next = table.selected().map_or(0, |i| i + 1);
                        table.select((!links.is_empty()).then(|| next.min(links.len() - 1)));
                    }
                    (KeyCode::F(2) | KeyCode::Char('n'), _) => {
                        let mut form = Form::create(Type::File);
                        // L'état du conteneur a pu changer depuis l'ouverture de la liste.
                        form.item = Some(self.items.iter().find(|i| i.name == item.name && i.kind == item.kind).cloned().unwrap_or(item));
                        self.mode = Mode::Form(form);
                    }
                    (KeyCode::F(7) | KeyCode::Char('r'), _) => self.action(item, "restart", tr("Relance")),
                    (KeyCode::F(3 | 4) | KeyCode::Char('e' | 't') | KeyCode::Enter, Some(link)) => self.edit_file(&link, terminal),
                    (KeyCode::F(9) | KeyCode::Char('d'), Some(link)) => self.mode = Mode::ConfirmUnlink { item, link },
                    (KeyCode::F(8) | KeyCode::Char('v'), Some(_)) => self.mode = Mode::ConfirmBake { item },
                    _ => {}
                }
            }
            Mode::ConfirmBake { item } => {
                let item = item.clone();
                if matches!(key.code, KeyCode::Char('o' | 'y')) {
                    self.status = Ok(t!("Fabrication de l'image de {}…", "Building the image of {}…", item.name));
                    self.mode = Mode::List;
                    self.spawn(move || Msg::Done(files::bake(&item)));
                } else {
                    self.show_files(item);
                }
            }
            Mode::ConfirmUnlink { item, link } => {
                let (item, link) = (item.clone(), link.clone());
                if matches!(key.code, KeyCode::Char('o' | 'y')) {
                    self.status = files::remove(&item, &link).map(|_| t!("{} délié — F7 pour appliquer", "{} unlinked — F7 to apply", link.target));
                }
                self.show_files(item);
            }
            Mode::Form(form) => match key.code {
                // Le choix d'un modèle mène au formulaire du conteneur.
                _ if form.ty == Type::Model => {
                    form.key(key);
                    match form.apply_model() {
                        Some(next) => self.mode = Mode::Form(next),
                        None if form.picker.is_none() => self.mode = Mode::List,
                        None => {}
                    }
                }
                KeyCode::Esc if form.ty == Type::Alert => self.show_alerts(),
                KeyCode::F(2) | KeyCode::Char('s') if form.ty == Type::Alert && (ctrl || key.code == KeyCode::F(2)) => {
                    match watch::set_url(form.value()) {
                        Ok(()) => {
                            self.status = Ok(tr("Adresse enregistrée").into());
                            self.show_alerts();
                        }
                        Err(e) => form.error = Some(e),
                    }
                }
                KeyCode::F(2) | KeyCode::Char('s') if form.ty == Type::Import && (ctrl || key.code == KeyCode::F(2)) => {
                    match archive::import(form.value()) {
                        Ok(done) => {
                            self.status = Ok(done);
                            self.mode = Mode::List;
                            self.refresh();
                        }
                        Err(e) => form.error = Some(e),
                    }
                }
                KeyCode::Esc if form.item.is_some() && form.picker.is_none() => {
                    if let Some(item) = form.item.take() {
                        self.show_files(item);
                    }
                }
                KeyCode::F(2) | KeyCode::Char('s') if form.item.is_some() && (ctrl || key.code == KeyCode::F(2)) => {
                    let Some(item) = form.item.clone() else { return true };
                    let (target, source) = form.paths();
                    match files::add(&item, &target, &source) {
                        Ok(link) => {
                            self.status = Ok(t!("{target} relié — F7 pour appliquer", "{target} linked — F7 to apply"));
                            self.show_files(item);
                            if source.is_empty() {
                                self.edit_file(&link, terminal);
                            }
                        }
                        Err(e) => form.error = Some(e),
                    }
                }
                KeyCode::Esc if form.picker.is_none() => self.mode = Mode::List,
                _ if form.busy => {}
                KeyCode::F(2) | KeyCode::Char('s') if form.ty == Type::Registry && (ctrl || key.code == KeyCode::F(2)) => {
                    match form.credentials() {
                        Ok([registry, user, password]) => {
                            form.busy = true;
                            form.error = None;
                            self.spawn(move || {
                                let result = registries::login(&registry, &user, &password);
                                Msg::Login(result.map(|_| t!("Connecté à {registry}", "Logged in to {registry}")))
                            });
                        }
                        Err(e) => form.error = Some(e),
                    }
                }
                KeyCode::F(2) | KeyCode::Char('s') if ctrl || key.code == KeyCode::F(2) => match form.save() {
                    Ok(name) if form.ty == Type::Image => {
                        self.mode = Mode::List;
                        self.build_recipe(name);
                    }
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
                if matches!(key.code, KeyCode::Char('o' | 'y')) {
                    let item = item.clone();
                    self.status = Ok(t!("Suppression de {}…", "Deleting {}…", item.name));
                    let _ = self.jobs.send(Box::new(move || {
                        Msg::Done(backend::delete(&item).map(|_| t!("{} supprimé", "{} deleted", item.name)))
                    }));
                }
                self.mode = Mode::List;
            }
            Mode::ConfirmResource(resource) => {
                let resource = resource.clone();
                self.mode = Mode::List;
                match key.code {
                    KeyCode::Char('o' | 'y') => self.delete_resource(resource, false),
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
            KeyCode::Char('A') => self.show_alerts(),
            KeyCode::Char('E') => {
                self.status = Ok(tr("Export en cours…").into());
                let host = watch::host_name();
                let _ = self.jobs.send(Box::new(move || Msg::Done(archive::export(&host))));
            }
            KeyCode::Char('I') => self.mode = Mode::Form(Form::single(Type::Import, String::new())),
            KeyCode::Char('m') if self.tab == Type::Container => self.mode = Mode::Form(Form::models()),
            KeyCode::Char('D') if self.body.width < panels::NARROW => {
                self.status = Err(t!("Élargissez le terminal à {} colonnes pour déplacer les panneaux", "Widen the terminal to {} columns to move the panels", panels::NARROW));
            }
            KeyCode::Char('D') => self.mode = Mode::Layout { selected: 0, before: self.panels },
            KeyCode::Char('L') => {
                self.status = lang::toggle().map(|_| t!("Langue : français", "Language: English"));
                self.refresh();
            }
            KeyCode::Char('T') => self.mode = Mode::Colors { selected: 0, before: palette(), typed: None },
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
            KeyCode::Char('s') => self.action(item, "start", tr("Lancement")),
            KeyCode::Char('x') => self.action(item, "stop", tr("Arrêt")),
            KeyCode::Char('r') => self.action(item, "restart", tr("Relance")),
            KeyCode::Char('c') => self.console(&item, terminal),
            KeyCode::Char('l') | KeyCode::Enter => {
                self.mode = Mode::Logs { item, text: tr("Chargement…").into(), up: 0, left: 0 };
                self.refresh();
            }
            KeyCode::Char('g') => self.mode = Mode::History { name: item.name, hours: 1 },
            KeyCode::Char('f') if item.kind == Kind::Quadlet => self.show_files(item),
            KeyCode::Char('e' | 't' | 'd' | 'f') if item.kind == Kind::Podman => {
                self.status = Err(t!("{} n'a pas de fichier Quadlet : ni édition ni suppression ici", "{} has no Quadlet file: it cannot be edited or deleted here", item.name));
            }
            KeyCode::Char('d') => {
                let timers = timers::using(&item.service);
                if timers.is_empty() {
                    self.mode = Mode::ConfirmDelete(item);
                } else {
                    self.status = Err(t!("{} est lancé par le timer {} : supprimez-le d'abord", "{} is started by the timer {}: delete that first", item.name, timers.join(", ")));
                }
            }
            KeyCode::Char('e' | 't') => self.open(format!("{}.container", item.name), code, terminal),
            _ => {}
        }
    }

    fn show_alerts(&mut self) {
        self.mode = Mode::Alerts { active: watch::is_active(), url: watch::url(), events: watch::events(), up: 0 };
    }

    fn show_files(&mut self, item: Item) {
        match files::list(&item) {
            Ok(links) => {
                let table = TableState::default().with_selected((!links.is_empty()).then(|| links.len() - 1));
                self.mode = Mode::Files { item, links, table };
            }
            Err(e) => {
                self.status = Err(e);
                self.mode = Mode::List;
            }
        }
    }

    fn edit_file(&mut self, link: &files::Link, terminal: &mut DefaultTerminal) {
        let before = fs::read(&link.host).ok();
        let exit = outside(terminal, || editor(&link.host.to_string_lossy()));
        self.status = match exit {
            Ok(code) if code.success() => {
                let changed = fs::read(&link.host).ok() != before;
                Ok(t!("{} {} — F7 pour appliquer", "{} {} — F7 to apply", link.target, if changed { tr("modifié") } else { tr("inchangé") }))
            }
            _ => Err(tr("L'éditeur a échoué").into()),
        };
    }

    /// Ouvre un shell dans le conteneur, à la place de l'interface.
    fn console(&mut self, item: &Item, terminal: &mut DefaultTerminal) {
        if !matches!(item.state.as_str(), "active" | "running") || item.container.is_empty() {
            self.status = Err(t!("{} doit être actif pour ouvrir une console", "{} must be active to open a console", item.name));
            return;
        }
        let Ok(shell) = backend::shell(&item.container) else {
            self.status = Err(t!("Aucun shell dans {} : son image n'en contient sans doute pas", "No shell in {}: its image probably has none", item.name));
            return;
        };
        // Sans touches de détachement, Ctrl+P garde son rôle habituel dans le shell.
        let args = ["exec", "-it", "--detach-keys", "", &item.container, &shell];
        let result = outside(terminal, || {
            println!("{}", t!("Console de {} — tapez exit pour revenir à podcontrol", "Console of {} — type exit to return to podcontrol", item.name));
            process::Command::new("podman").args(args).status()
        });
        // Le code de sortie est celui de la dernière commande tapée : il ne signale pas une erreur ici.
        self.status = match result {
            Ok(_) => Ok(t!("Console de {} fermée", "Console of {} closed", item.name)),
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
                    self.mode = Mode::Logs { item, text: tr("Chargement…").into(), up: 0, left: 0 };
                    return self.refresh();
                }
                _ => "",
            };
            if !verb.is_empty() {
                let _ = self.jobs.send(Box::new(move || Msg::Done(timers::action(&resource, verb))));
                return;
            }
        }
        if resource.ty == Type::Image {
            match code {
                KeyCode::Char('s' | 'e' | 't') if resource.file.is_none() => {
                    self.status = Err(t!("{name} n'a pas de recette : F7 la met à jour, F2 crée une image à partir d'elle", "{name} has no recipe: F7 updates it, F2 creates an image from it"));
                }
                KeyCode::Char('s') => self.build(resource, false),
                KeyCode::Char('r') => self.build(resource, true),
                KeyCode::Char('e' | 't') => self.edit_recipe(&resource, terminal),
                KeyCode::Char('l') | KeyCode::Enter => {
                    let mut item = Item::new(resource.name, Kind::Build);
                    item.service = images::log_path(&resource.real);
                    self.mode = Mode::Logs { item, text: tr("Chargement…").into(), up: 0, left: 0 };
                    self.refresh();
                }
                KeyCode::Char('d') if !resource.used_by.is_empty() => {
                    self.status = Err(t!("{name} est utilisée par {}", "{name} is used by {}", resource.used_by.join(", ")));
                }
                KeyCode::Char('d') => self.mode = Mode::ConfirmResource(resource),
                _ => {}
            }
            return;
        }
        if resource.ty == Type::Pod {
            let (verb, label) = match code {
                KeyCode::Char('s') => ("start", tr("Lancement")),
                KeyCode::Char('x') => ("stop", tr("Arrêt")),
                KeyCode::Char('r') => ("restart", tr("Relance")),
                KeyCode::Char('l') | KeyCode::Enter => {
                    if resource.file.is_none() {
                        self.status = Err(t!("{name} est manuel : lisez les logs de ses conteneurs dans leur onglet", "{name} is manual: read the logs of its containers in their tab"));
                        return;
                    }
                    let mut item = Item::new(resource.name, Kind::Quadlet);
                    item.service = resource.note;
                    self.mode = Mode::Logs { item, text: tr("Chargement…").into(), up: 0, left: 0 };
                    return self.refresh();
                }
                _ => ("", ""),
            };
            if !verb.is_empty() {
                self.status = Ok(t!("{label} de {name}…", "{label}: {name}…"));
                let _ = self.jobs.send(Box::new(move || {
                    Msg::Done(pods::action(&resource, verb).map(|_| t!("{label} de {} demandé", "{label} requested: {}", resource.name)))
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
                self.status = Err(t!("{name} n'a pas de fichier Quadlet : pas d'édition ici", "{name} has no Quadlet file: it cannot be edited here"));
            }
            (KeyCode::Char('d'), _) if resource.is_builtin() => {
                self.status = Err(tr("Réseau par défaut de Podman, impossible à supprimer").into());
            }
            (KeyCode::Char('d'), _) if !resource.used_by.is_empty() && !matches!(resource.ty, Type::Registry | Type::Timer) => {
                self.status = Err(t!("{name} est utilisé par {} : retirez-le d'abord", "{name} is used by {}: remove it there first", resource.used_by.join(", ")));
            }
            // Sans fichier Quadlet, il ne reste que les données à supprimer.
            (KeyCode::Char('d'), None) if resource.ty == Type::Volume => {
                self.mode = Mode::ConfirmData { volume: resource, typed: String::new() };
            }
            (KeyCode::Char('d'), _) => self.mode = Mode::ConfirmResource(resource),
            _ => {}
        }
    }

    /// Fabrication ou téléchargement, hors de la file d'actions : ils peuvent être longs.
    fn build(&mut self, image: Resource, fresh: bool) {
        let what = if image.file.is_some() { tr("Fabrication") } else { tr("Téléchargement") };
        self.status = Ok(t!("{what} de {}… F8 pour suivre", "{what} {}… F8 to follow", image.name));
        self.spawn(move || Msg::Done(images::build(&image, fresh)));
    }

    fn build_recipe(&mut self, name: String) {
        let real = format!("localhost/{name}:latest");
        self.build(
            Resource {
                ty: Type::Image,
                file: Some(name.clone()),
                name,
                real,
                exists: false,
                driver: String::new(),
                info: String::new(),
                used_by: Vec::new(),
                note: String::new(),
            },
            false,
        );
        self.refresh();
    }

    fn edit_recipe(&mut self, image: &Resource, terminal: &mut DefaultTerminal) {
        let path = images::recipe(&image.name);
        let before = fs::read(&path).ok();
        let exit = outside(terminal, || editor(&path.to_string_lossy()));
        self.status = match exit {
            Ok(code) if code.success() && fs::read(&path).ok() != before => {
                Ok(t!("Recette {} modifiée — F5 pour fabriquer l'image", "Recipe {} changed — F5 to build the image", image.name))
            }
            Ok(code) if code.success() => Ok(tr("Aucune modification").into()),
            _ => Err(tr("L'éditeur a échoué").into()),
        };
    }

    fn delete_resource(&mut self, resource: Resource, erase_data: bool) {
        self.status = Ok(t!("Suppression de {}…", "Deleting {}…", resource.name));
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
        self.status = Ok(t!("{label} de {}…", "{label}: {}…", item.name));
        let _ = self.jobs.send(Box::new(move || {
            Msg::Done(backend::action(&item, verb).map(|_| t!("{label} de {} demandé", "{label} requested: {}", item.name)))
        }));
    }

    fn saved(&mut self, file: &str, hint: &str) {
        self.status = Ok(t!("{file} enregistré — {hint}", "{file} saved — {hint}"));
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
        let exit = outside(terminal, || editor(&path));
        let edited = fs::read_to_string(&path);
        let _ = fs::remove_file(&path);
        match (exit, edited) {
            (Ok(code), Ok(new)) if code.success() => {
                if backend::read_unit(&file).is_ok_and(|current| current == new) {
                    self.status = Ok(tr("Aucune modification").into());
                } else {
                    match backend::save(&file, &new) {
                        Ok(()) => self.saved(&file, &saved_hint(&file, Type::of(&file), false)),
                        Err(error) => self.mode = Mode::Invalid { file, text: new, error },
                    }
                }
            }
            _ => self.status = Err(tr("L'éditeur a échoué, fichier inchangé").into()),
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.buffer_mut().set_style(area, Style::new().fg(FG).bg(BG));
        let [body, keys] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(area);
        self.body = body;
        let labels: &[(&str, &str)] = match &self.mode {
            Mode::List if self.tab == Type::Image => &[
                ("F1", "Aide"),
                ("F2", "Créer"),
                ("F3", "Recette"),
                ("F5", "Fabriquer"),
                ("F7", "Mettre à jour"),
                ("F8", "Journal"),
                ("F9", "Suppr."),
                ("F10", "Quitter"),
            ],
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
            Mode::History { .. } => &[("←→", " Période"), ("Échap", " Retour")],
            Mode::Alerts { active, .. } => {
                if *active {
                    &[("F2", " Adresse"), ("F5", " Arrêter la surveillance"), ("F7", " Essayer"), ("↑↓", " Défiler"), ("Échap", " Retour")]
                } else {
                    &[("F2", " Adresse"), ("F5", " Activer la surveillance"), ("F7", " Essayer"), ("↑↓", " Défiler"), ("Échap", " Retour")]
                }
            }
            Mode::Files { .. } => &[("F2", " Ajouter"), ("F3", " Modifier"), ("F7", " Relancer"), ("F8", " Valider"), ("F9", " Délier"), ("Échap", " Retour")],
            Mode::ConfirmBake { .. } => &[("o", " Valider"), ("Échap", " Annuler")],
            Mode::ConfirmUnlink { .. } => &[("o", " Délier"), ("Échap", " Annuler")],
            Mode::Colors { typed: Some(_), .. } => &[("Entrée", " Valider le code"), ("Échap", " Annuler")],
            Mode::Colors { .. } => &[
                ("↑↓", " Élément"),
                ("←→", " Teinte"),
                ("+-", " Luminosité"),
                ("Entrée", " Code"),
                ("F5", " Thème"),
                ("F2", " Enregistrer"),
                ("Échap", " Annuler"),
            ],
            Mode::Layout { .. } => &[
                ("Tab", " Panneau"),
                ("←↑↓→", " Placer"),
                ("+-", " Taille"),
                ("PgUp PgDn", " Part"),
                ("Entrée", " Ordre"),
                ("Espace", " Masquer"),
                ("F5", " Origine"),
                ("F2", " Enregistrer"),
                ("Échap", " Annuler"),
            ],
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
        let spans = labels.iter().flat_map(|(key, label)| [tr(key).fg(KEY).bold(), Span::from(tr(label)), Span::from(gap)]);
        let mut line = Line::from_iter(spans);
        if area.width >= 112 && self.tab == Type::Container && matches!(self.mode, Mode::List) {
            line.extend(["c".fg(KEY).bold(), " Console  ".into(), "f".fg(KEY).bold(), tr(" Fichiers").into()]);
        }
        frame.render_widget(line, keys);

        // Les fenêtres d'aide et de confirmation s'affichent par-dessus la liste.
        if matches!(self.mode, Mode::List | Mode::Help | Mode::ConfirmDelete(_) | Mode::ConfirmResource(_) | Mode::ConfirmData { .. } | Mode::Colors { .. } | Mode::Layout { .. }) {
            self.draw_dashboard(frame, body);
        }
        match &self.mode {
            Mode::List => {}
            Mode::Layout { selected, .. } => self.draw_layout(frame, *selected),
            Mode::History { name, hours } => {
                let period = PERIODS.iter().find(|(h, _)| h == hours).map_or("", |(_, label)| tr(label));
                let [top, bottom] = Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(body);
                let data = watch::history(name, *hours, body.width.saturating_sub(2) as usize * 2);
                let peak = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
                let (cpu, mem) = (peak(&data.cpu), peak(&data.mem));
                let mut draw = |area: Rect, title: String, values: &[f64], scale: f64, colors, border| {
                    let block = frame_box(&title, border);
                    let inner = block.inner(area);
                    frame.render_widget(block, area);
                    if mem == 0.0 {
                        let text = tr("Aucune mesure sur cette période.\n\nLes mesures sont prises chaque minute quand la surveillance est active (touche A dans la liste).");
                        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
                        return;
                    }
                    let values: Vec<f64> = values.iter().map(|v| v / scale).collect();
                    frame.render_widget(Paragraph::new(graph(&values, inner.width as usize, inner.height as usize, colors)), inner);
                };
                // Échelle ronde : une charge faible ne remplit pas tout le cadre.
                let scale = [0.05, 0.1, 0.25, 0.5, 1.0].into_iter().find(|s| cpu <= *s).unwrap_or(cpu);
                let title = t!("{name}, cpu sur {period} : pic {:.1}%, échelle {:.0}%", "{name}, cpu over {period}: peak {:.1}%, scale {:.0}%", cpu * 100.0, scale * 100.0);
                draw(top, title, &data.cpu, scale, &CPU, CPU_BOX);
                let title = t!("mémoire : pic {}", "memory: peak {}", human(mem as u64 / 1024));
                draw(bottom, title, &data.mem, (mem * 1.2).max(1.0), &MEM, MEM_BOX);
            }
            Mode::Alerts { active, url, events, up } => {
                let status = match &self.status {
                    Ok(s) => s.clone().fg(INFO),
                    Err(e) => e.replace('\n', " | ").fg(BAD),
                };
                let block = frame_box(tr("surveillance et alertes"), DETAIL_BOX).title_bottom(status);
                let mut lines = vec![
                    Line::from(vec![tr("Surveillance  ").fg(DIM), if *active { tr("active, une mesure par minute").fg(OK) } else { tr("arrêtée").fg(WARN) }]),
                    Line::from(vec![tr("Alertes vers  ").fg(DIM), if url.is_empty() { tr("aucune adresse (ntfy, Discord, Slack…)").fg(DIM) } else { watch::url_host(url).fg(INFO) }]),
                    Line::default(),
                    Line::from(tr("ÉVÉNEMENTS").fg(LIST_BOX).bold()),
                ];
                if events.is_empty() {
                    lines.push(tr("Aucun pour l'instant").fg(DIM).into());
                }
                lines.extend(events.iter().skip(*up).map(|e| {
                    let color = if ["rétabli", "recovered", "back to normal"].iter().any(|w| e.contains(w)) { OK } else if ["relancé", "restarted it"].iter().any(|w| e.contains(w)) { WARN } else { BAD };
                    Line::from(e.as_str().fg(color))
                }));
                frame.render_widget(Paragraph::new(lines).block(block), body);
            }
            Mode::Files { item, links, table } => {
                let status = match &self.status {
                    Ok(s) => s.clone().fg(INFO),
                    Err(e) => e.replace('\n', " | ").fg(BAD),
                };
                let block = frame_box(&t!("fichiers de {}", "files of {}", item.name), DETAIL_BOX).title_bottom(status);
                if links.is_empty() {
                    let text = tr("Aucun fichier relié.\n\nF2 : choisir un fichier du conteneur pour le modifier, ou en ajouter un nouveau.\nIl sera gardé sur le serveur, donc la modification restera après une relance.");
                    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(block), body);
                } else {
                    let rows = links.iter().map(|l| {
                        Row::new(vec![Cell::from(l.target.as_str().fg(TITLE).bold()), Cell::from(files::short(&l.host).fg(INFO))])
                    });
                    let list = Table::new(rows, [Constraint::Fill(2), Constraint::Fill(3)])
                        .header(Row::new([tr("DANS LE CONTENEUR"), tr("SUR LE SERVEUR")]).style(Style::new().fg(LIST_BOX).bold()))
                        .row_highlight_style(SELECTED)
                        .block(block);
                    frame.render_stateful_widget(list, body, &mut table.clone());
                }
            }
            Mode::ConfirmBake { item } => popup(
                frame,
                body,
                tr("valider"),
                t!(
                    "Valider les fichiers de {} ?\n\nIls seront copiés dans l'image localhost/{},\net le conteneur sera recréé avec elle.\nUn mot de passe écrit dans ces fichiers\nsera aussi dans l'image.",
                    "Confirm the files of {}?\n\nThey will be copied into the image localhost/{},\nand the container will be recreated with it.\nA password written in these files\nwill also be in the image.",
                    item.name,
                    images::name_for(&item.name)
                ),
            ),
            Mode::ConfirmUnlink { item, link } => popup(
                frame,
                body,
                tr("supprimer"),
                t!(
                    "Délier {} de {} ?\n\nLe conteneur retrouvera le fichier de son image.\nVotre version est gardée sur le serveur.",
                    "Unlink {} from {}?\n\nThe container will use the file of its image again.\nYour version is kept on the server.",
                    link.target, item.name
                ),
            ),
            Mode::Colors { selected, typed, .. } => {
                let colors = palette();
                let name = PRESETS.iter().find(|(_, p)| *p == colors).map_or(tr("personnalisées"), |(name, _)| tr(name));
                let [_, side] = Layout::horizontal([Constraint::Min(0), Constraint::Length(44)]).areas(body);
                let area = side.centered_vertically(Constraint::Max(ROLES.len() as u16 + 2));
                let rows = ROLES.iter().enumerate().map(|(i, (_, label))| {
                    let code = match typed {
                        Some(text) if i == *selected => format!("{text}▏"),
                        _ => format!("#{:06x}", colors[i]),
                    };
                    Row::new(vec![Cell::from(tr(label)), Cell::from("██████".fg(Color::Indexed(i as u8))), Cell::from(code)])
                });
                let widths = [Constraint::Fill(1), Constraint::Length(6), Constraint::Length(8)];
                let list = Table::new(rows, widths)
                    .style(Style::new().fg(FG).bg(BG))
                    .row_highlight_style(SELECTED)
                    .block(frame_box(&t!("couleurs : {name}", "colors: {name}"), INFO));
                frame.render_widget(Clear, area);
                frame.render_stateful_widget(list, area, &mut TableState::default().with_selected(*selected));
            }
            Mode::Help => {
                let block = frame_box(concat!("podcontrol ", env!("CARGO_PKG_VERSION")), INFO);
                let help = if lang::en() { HELP_EN } else { HELP };
                let area = body.centered(Constraint::Max(66), Constraint::Max(HELP.lines().count() as u16 + 2));
                frame.render_widget(Clear, area);
                frame.render_widget(Paragraph::new(help).style(Style::new().fg(FG).bg(BG)).block(block), area);
            }
            Mode::ConfirmDelete(item) => popup(
                frame,
                body,
                tr("supprimer"),
                t!(
                    "Arrêter {0} et supprimer définitivement {0}.container ?\n\nLes volumes et l'image sont conservés.",
                    "Stop {0} and permanently delete {0}.container?\n\nVolumes and the image are kept.",
                    item.name
                ),
            ),
            Mode::ConfirmResource(r) => {
                let file = r.file.as_deref().unwrap_or(&r.name);
                let text = match r.ty {
                    Type::Volume if r.exists => t!(
                        "Supprimer {file} ?\n\no : le fichier seulement, les données restent dans {}.\nD : le fichier et les données.",
                        "Delete {file}?\n\ny: the file only, the data stays in {}.\nD: the file and the data.",
                        r.real
                    ),
                    Type::Image if r.file.is_some() => t!("Supprimer définitivement l'image {} et sa recette ?", "Permanently delete the image {} and its recipe?", r.name),
                    Type::Image => t!("Supprimer l'image {} ?\n\nElle sera téléchargée à nouveau si un conteneur en a besoin.", "Delete the image {}?\n\nIt will be downloaded again if a container needs it.", r.name),
                    Type::Timer => t!("Supprimer le timer {} ?\n\nLe conteneur {} est conservé.", "Delete the timer {}?\n\nThe container {} is kept.", r.name, r.used_by.join("")),
                    Type::Registry if r.used_by.is_empty() => t!("Se déconnecter de {file} ?", "Log out of {file}?"),
                    Type::Registry => t!(
                        "Se déconnecter de {file} ?\n\nSes images privées ne pourront plus être téléchargées pour : {}.",
                        "Log out of {file}?\n\nIts private images can no longer be downloaded for: {}.",
                        r.used_by.join(", ")
                    ),
                    Type::Secret => t!("Supprimer définitivement le secret {file} ?\n\nSa valeur sera perdue.", "Permanently delete the secret {file}?\n\nIts value will be lost."),
                    _ => t!("Supprimer définitivement {file} ?", "Permanently delete {file}?"),
                };
                popup(frame, body, tr("supprimer"), text);
            }
            Mode::ConfirmData { volume, typed } => popup(
                frame,
                body,
                tr("supprimer"),
                t!(
                    "Les données de {} seront effacées définitivement.\nPour confirmer, tapez : {}\n\n> {typed}▏",
                    "The data of {} will be permanently erased.\nTo confirm, type: {}\n\n> {typed}▏",
                    volume.real, volume.name
                ),
            ),
            Mode::Logs { item, text, up, left } => {
                let title = t!("logs de {}{}", "logs of {}{}", item.name, if *up == 0 { tr(" (en direct)") } else { "" });
                let block = frame_box(&title, DETAIL_BOX);
                let height = block.inner(body).height as usize;
                let lines: Vec<&str> = text.lines().collect();
                let start = lines.len().saturating_sub(height).saturating_sub(*up);
                let visible: Vec<Line> = lines.iter().skip(start).take(height).map(|l| Line::from(*l)).collect();
                frame.render_widget(Paragraph::new(visible).scroll((0, *left)).block(block), body);
            }
            Mode::Form(form) => {
                let title = form.file.clone().unwrap_or_else(|| match form.ty {
                    Type::Container => tr("nouveau conteneur").into(),
                    Type::Pod => tr("nouveau pod").into(),
                    Type::Image => tr("nouvelle image").into(),
                    Type::Volume => tr("nouveau volume").into(),
                    Type::Network => tr("nouveau réseau").into(),
                    Type::Secret => tr("nouveau secret").into(),
                    Type::Registry => tr("connexion à un registre").into(),
                    Type::Timer => tr("nouveau timer").into(),
                    Type::Alert => tr("adresse des alertes : ntfy, Discord, Slack… (vide pour aucune)").into(),
                    Type::Import => tr("importer une archive").into(),
                    Type::Model => tr("modèles").into(),
                    Type::File => t!("fichier de {}", "file of {}", form.item.as_ref().map_or("", |i| &i.name)),
                });
                let block = frame_box(&title, CPU_BOX);
                let inner = block.inner(body);
                frame.render_widget(block, body);
                draw_form(frame, inner, form);
            }
            Mode::Invalid { file, error, .. } => {
                let by = if Type::of(file) == Type::Timer { "systemd" } else { "Quadlet" };
                let text = t!("{by} refuse ce fichier, rien n'a été enregistré :\n\n{error}", "{by} rejects this file, nothing was saved:\n\n{error}");
                let block = frame_box(&t!("{file} invalide", "{file} invalid"), BAD);
                frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(block), body);
            }
        }
    }

    fn draw_dashboard(&mut self, frame: &mut Frame, area: Rect) {
        let ([cpu, mem, detail], list) = self.panels.arrange(area);
        if !cpu.is_empty() {
            self.draw_cpu(frame, cpu);
        }
        if !mem.is_empty() {
            self.draw_mem(frame, mem);
        }
        match self.tab {
            _ if detail.is_empty() => {}
            Type::Container => self.draw_detail(frame, detail),
            _ => self.draw_resource_detail(frame, detail),
        }
        self.draw_tab(frame, list);
    }

    /// Entoure le panneau choisi et montre la place de chacun.
    fn draw_layout(&self, frame: &mut Frame, selected: usize) {
        let (areas, list) = self.panels.arrange(self.body);
        let style = Style::new().fg(WARN).not_bold();
        let title = tab(vec![tr(PANELS[selected].1).fg(TITLE).bold()], WARN);
        frame.render_widget(Block::bordered().border_type(BorderType::Double).border_style(style).title(title), areas[selected]);
        let rows = PANELS.iter().enumerate().map(|(i, (_, label))| {
            let side = self.panels.side[i].map_or(tr("masqué"), |s| tr(SIDES[s].1));
            let area = areas[i];
            let size = if area.is_empty() { "-".into() } else { format!("{} × {}", area.width, area.height) };
            Row::new(vec![Cell::from(tr(label)), Cell::from(side.fg(INFO)), Cell::from(size.fg(DIM))])
        });
        let table = Table::new(rows, [Constraint::Length(9), Constraint::Length(10), Constraint::Length(9)])
            .style(Style::new().fg(FG).bg(BG))
            .row_highlight_style(SELECTED)
            .block(frame_box(tr("disposition"), INFO));
        let area = list.centered(Constraint::Max(34), Constraint::Max(PANELS.len() as u16 + 2));
        frame.render_widget(Clear, area);
        frame.render_stateful_widget(table, area, &mut TableState::default().with_selected(selected));
    }

    fn draw_tab(&mut self, frame: &mut Frame, area: Rect) {
        match self.tab {
            Type::Container => self.draw_list(frame, area),
            Type::Pod => self.draw_pods(frame, area),
            Type::Image => self.draw_images(frame, area),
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
            let label = tr(label);
            block = block.title(if ty == self.tab { format!(" {label} ").fg(BG).bg(LIST_BOX).bold() } else { label.fg(DIM) });
        }
        block
    }

    fn draw_resource_detail(&self, frame: &mut Frame, area: Rect) {
        let Some(r) = self.selected_resource() else {
            return frame.render_widget(frame_box(tr("détail"), DETAIL_BOX), area);
        };
        let row = |label: &str, value: &str| Line::from(vec![format!("{label:<8}").fg(DIM), value.to_string().into()]);
        let used = if r.used_by.is_empty() { tr("personne").into() } else { r.used_by.join(", ") };
        if r.ty == Type::Image {
            let mut lines = vec![
                row(tr("Nom"), &r.real),
                row(tr("Taille"), &r.driver),
                row(tr("Créée"), &r.info),
                row(tr("Recette"), if r.file.is_some() { tr("oui, F3 pour la modifier") } else { tr("non, téléchargée") }),
                row(tr("Par"), &used),
            ];
            if !r.note.is_empty() {
                lines.push(Line::from(t!("À relancer pour l'utiliser : {}", "To restart to use it: {}", r.note).fg(WARN)));
            }
            let text = Paragraph::new(lines).wrap(Wrap { trim: false });
            return frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        if r.ty == Type::Pod {
            let (state, state_color) = state_label(&r.driver);
            let mut lines = vec![
                Line::from(vec![tr("État    ").fg(DIM), state.to_string().fg(state_color).bold()]),
                row(tr("Fichier"), r.file.as_deref().unwrap_or(tr("aucun"))),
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
                row(tr("Lance"), &used),
                row(tr("Horaire"), &r.note),
                row(tr("Suivant"), tr(&r.info)),
                row(tr("Dernier"), &r.driver),
            ];
            let text = Paragraph::new(lines).wrap(Wrap { trim: false });
            return frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        if r.ty == Type::Registry {
            let kept = if r.driver == registries::DURABLE { tr("conservée au redémarrage") } else { tr("perdue au redémarrage") };
            let lines = vec![row(tr("Compte"), &r.info), row("Session", kept), row(tr("Utilisé"), &used)];
            let text = Paragraph::new(lines).wrap(Wrap { trim: false });
            return frame.render_widget(text.block(frame_box(&r.name, DETAIL_BOX)), area);
        }
        let info = match r.ty {
            Type::Network => tr("Réseau"),
            Type::Secret => tr("Modifié"),
            _ => tr("Dossier"),
        };
        let lines = vec![
            row(tr("Fichier"), r.file.as_deref().unwrap_or(tr("aucun"))),
            row("Podman", &r.real),
            row("Driver", &r.driver),
            row(tr("Utilisé"), &used),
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
            let (kind, kind_color) = if r.file.is_some() { ("quadlet", INFO) } else { (tr("manuel"), DIM) };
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
            .header(Row::new([tr("NOM"), tr("ÉTAT"), "TYPE", "PORTS", tr("CONTENEURS")]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_images(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = match r.exists {
                _ if images::is_busy(&r.real) => (tr("en cours…"), WARN),
                false => (tr("à fabriquer"), DIM),
                true if !r.note.is_empty() => (tr("à relancer"), WARN),
                true => (tr("prête"), OK),
            };
            let (kind, kind_color) = if r.file.is_some() { (tr("recette"), INFO) } else { ("image", DIM) };
            Row::new(vec![
                Cell::from(r.name.as_str().fg(TITLE).bold()),
                Cell::from(state.fg(state_color)),
                Cell::from(kind.fg(kind_color)),
                Cell::from(r.driver.as_str().fg(MEM_TEXT)),
                Cell::from(r.info.as_str().fg(INFO)),
                Cell::from(r.used_by.join(", ").fg(WARN)),
            ])
        });
        let widths = [
            Constraint::Fill(3),
            Constraint::Length(11),
            Constraint::Length(7),
            Constraint::Length(8),
            Constraint::Length(10),
            Constraint::Fill(2),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new([tr("NOM"), tr("ÉTAT"), "TYPE", tr("TAILLE"), tr("CRÉÉE"), tr("UTILISÉE PAR")]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_timers(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = match r.exists {
                _ if r.info == timers::INVALID => (tr("invalide"), BAD),
                true => (tr("actif"), OK),
                false => (tr("suspendu"), DIM),
            };
            let last_color = match r.driver.as_str() {
                d if d.contains(tr("échec")) => BAD,
                d if d.contains(tr("réussi")) => OK,
                d if d == tr("en cours") => WARN,
                _ => DIM,
            };
            Row::new(vec![
                Cell::from(r.name.as_str().fg(TITLE).bold()),
                Cell::from(state.fg(state_color)),
                Cell::from(tr(&r.info).fg(INFO)),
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
            .header(Row::new([tr("NOM"), tr("ÉTAT"), tr("PROCHAINE"), tr("DERNIÈRE"), tr("CONTENEUR")]).style(Style::new().fg(LIST_BOX).bold()))
            .row_highlight_style(SELECTED)
            .block(self.list_block());
        frame.render_stateful_widget(table, area, &mut self.resource_table);
    }

    fn draw_resources(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.resources.iter().map(|r| {
            let (state, state_color) = match (r.exists, r.ty) {
                (_, Type::Registry) => (tr("enregistré"), OK),
                (true, _) => (tr("créé"), OK),
                (false, _) => (tr("pas encore"), DIM),
            };
            let (kind, kind_color) = match (&r.file, r.ty) {
                (Some(_), _) => ("quadlet", INFO),
                (None, Type::Secret) => ("podman", DIM),
                (None, Type::Registry) => (r.driver.as_str(), if r.driver == registries::DURABLE { INFO } else { WARN }),
                (None, _) => (tr("manuel"), DIM),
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
            Type::Network => tr("SOUS-RÉSEAU"),
            Type::Secret => tr("MODIFIÉ"),
            Type::Registry => tr("UTILISATEUR"),
            _ => tr("NOM PODMAN"),
        };
        let widths = [
            Constraint::Fill(1),
            Constraint::Length(10),
            Constraint::Length(7),
            Constraint::Fill(1),
            Constraint::Fill(1),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new([tr("NOM"), tr("ÉTAT"), "TYPE", info, tr("UTILISÉ PAR")]).style(Style::new().fg(LIST_BOX).bold()))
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
            vec![gauge(tr("Moy").into(), host.cpu())]
        };
        lines.push(Line::from(vec![tr("Charge ").fg(DIM), host.load.as_str().into()]));
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn draw_mem(&self, frame: &mut Frame, area: Rect) {
        let block = frame_box(tr("mémoire"), MEM_BOX);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let width = inner.width as usize;
        let mut lines = Vec::new();
        for (label, (used, total)) in [(tr("Utilisée"), self.host.mem), ("Swap", self.host.swap)] {
            let ratio = used as f64 / total.max(1) as f64;
            let amount = format!("{} / {}", human(used), human(total));
            lines.push(Line::from(vec![format!("{label:<10}").fg(TITLE).bold(), format!("{amount:>0$}", width.saturating_sub(10)).into()]));
            let mut spans = meter(ratio, width.saturating_sub(5), &MEM);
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
            return frame.render_widget(frame_box(tr("détail"), DETAIL_BOX), area);
        };
        let block = frame_box(&item.name, DETAIL_BOX);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let (state, state_color) = state_label(&item.state);
        let row = |label: &str, value: Span<'static>| Line::from(vec![format!("{label:<8}").fg(DIM), value]);
        let mut lines = vec![
            row(tr("État"), state.to_string().fg(state_color).bold()),
            row(tr("Depuis"), item.status.clone().into()),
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
            _ => t!(" {failed} en échec", " {failed} failed"),
        };
        let summary = vec![
            match failed {
                // Les onglets sont plus longs en anglais.
                _ if area.width < 92 && (failed > 0 || lang::en()) => format!("{active}/{}", self.items.len()).fg(OK),
                _ => t!("{active}/{} actifs", "{active}/{} active", self.items.len()).fg(OK),
            },
            failures.fg(if failed > 0 { BAD } else { DIM }),
        ];
        let block = self.list_block().title(tab(summary, LIST_BOX).right_aligned());

        let right_cell = |text: String| Cell::from(Line::from(text).alignment(Alignment::Right));
        let dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
        let rows = self.items.iter().map(|i| {
            let (label, state_color) = state_label(&i.state);
            let cpu = i.cpu.map_or("-".into(), |c| format!("{c:.1}"));
            let cpu_color = i.cpu.map_or(DIM, |c| color(&CPU, c / 100.0));
            let (kind, kind_color) = if i.kind == Kind::Quadlet { ("quadlet", INFO) } else { (tr("manuel"), DIM) };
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
            sorted(tr("NOM"), Sort::Name, false),
            Cell::from(tr("ÉTAT")),
            Cell::from("TYPE"),
            Cell::from(""),
            sorted("CPU%", Sort::Cpu, true),
            sorted(tr("MÉM"), Sort::Mem, true),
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

/// Éditeur du compte : $VISUAL, $EDITOR ou nano.
fn editor(path: &str) -> io::Result<process::ExitStatus> {
    process::Command::new("sh").args(["-c", "${VISUAL:-${EDITOR:-nano}} \"$1\"", "sh", path]).status()
}

fn saved_hint(file: &str, ty: Type, new: bool) -> String {
    if ty == Type::Container {
        let missing = models::missing_secrets(&backend::read_unit(file).unwrap_or_default());
        if !missing.is_empty() {
            return t!("créez d'abord le secret {} dans l'onglet secrets", "first create the secret {} in the secrets tab", missing.join(", "));
        }
    }
    match (ty, new) {
        (Type::Timer, _) => return timers::summary(file),
        (Type::Container, true) => tr("F5 pour lancer"),
        (Type::Container | Type::Pod, false) => tr("F7 pour appliquer"),
        (Type::Pod, true) => tr("à choisir dans le champ « Pod » de ses conteneurs (F3)"),
        (Type::Secret, true) => tr("F3 sur « Secret » dans un conteneur pour l'utiliser"),
        (Type::Secret, false) => tr("F7 sur les conteneurs qui l'utilisent pour appliquer"),
        (_, true) => tr("sera créé au lancement d'un conteneur qui l'utilise"),
        (_, false) => tr("s'il existe déjà chez Podman, il n'est pas modifié"),
    }
    .into()
}

/// Fenêtre de confirmation centrée.
fn popup(frame: &mut Frame, body: Rect, title: &str, text: String) {
    let area = body.centered(Constraint::Max(72), Constraint::Max(8));
    frame.render_widget(Clear, area);
    let text = Paragraph::new(text).wrap(Wrap { trim: false }).style(Style::new().fg(FG).bg(BG));
    frame.render_widget(text.block(frame_box(title, BAD)), area);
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
        "active" | "running" => (tr("actif"), OK),
        "activating" | "reloading" => (tr("démarrage…"), WARN),
        "deactivating" | "stopping" => (tr("arrêt…"), WARN),
        "degraded" => (tr("dégradé"), WARN),
        "auto-restart" => (tr("échec, relance"), BAD),
        "failed" => (tr("en échec"), BAD),
        "inactive" | "exited" | "created" | "stopped" => (tr("arrêté"), DIM),
        "not-found" => (tr("invalide"), BAD),
        other => (other, WARN),
    }
}

fn draw_form(frame: &mut Frame, area: Rect, form: &Form) {
    const LABEL: u16 = 24;
    let error_height = if form.error.is_some() || form.busy { 4 } else { 0 };
    let [fields, error] = Layout::vertical([Constraint::Min(1), Constraint::Length(error_height)]).areas(area);
    if form.busy {
        frame.render_widget(tr("Connexion au registre…").fg(WARN), error);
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
            let label = if first { tr(field.label) } else { "" };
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
            .block(frame_box(tr("choisir"), INFO));
        frame.render_widget(Clear, area);
        frame.render_stateful_widget(table, area, &mut TableState::default().with_selected(picker.selected));
    }
}
