mod backend;
mod form;
mod quadlet;

use backend::{Item, Kind};
use form::{FIELDS, Form};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Paragraph, Row, Table, TableState, Wrap};
use ratatui::{DefaultTerminal, Frame};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

const REFRESH: Duration = Duration::from_secs(2);

enum Msg {
    Items(Result<Vec<Item>, String>),
    Logs(String, Result<String, String>),
    Done(Result<String, String>),
}

enum Mode {
    List,
    /// up : lignes remontées depuis la fin ; 0 = suivi en direct.
    Logs { item: Item, text: String, up: usize, left: u16 },
    Form(Form),
    ConfirmDelete(Item),
    /// Texte refusé par Quadlet, gardé pour ne pas perdre la saisie.
    Invalid { name: String, text: String, error: String },
}

struct App {
    mode: Mode,
    items: Vec<Item>,
    table: TableState,
    status: Result<String, String>,
    title: String,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    refreshing: bool,
    last_refresh: Instant,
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
    let mut terminal = ratatui::init();
    let result = App::new().run(&mut terminal);
    ratatui::restore();
    result
}

impl App {
    fn new() -> Self {
        let (tx, rx) = channel();
        let host = fs::read_to_string("/etc/hostname").unwrap_or_default();
        App {
            mode: Mode::List,
            items: Vec::new(),
            table: TableState::default(),
            status: Ok("Chargement…".into()),
            title: format!(" podcontrol — {}@{} ", env::var("USER").unwrap_or_default(), host.trim()),
            tx,
            rx,
            refreshing: false,
            last_refresh: Instant::now(),
        }
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        self.refresh();
        loop {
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
        }
    }

    fn receive(&mut self, msg: Msg) {
        match msg {
            Msg::Items(result) => {
                self.refreshing = false;
                match result {
                    Ok(items) => {
                        let index = self.selected().and_then(|s| {
                            items.iter().position(|i| i.name == s.name && i.kind == s.kind)
                        });
                        let fallback = self.table.selected().unwrap_or(0).min(items.len().saturating_sub(1));
                        self.table.select((!items.is_empty()).then_some(index.unwrap_or(fallback)));
                        self.items = items;
                        if self.status.as_ref().is_ok_and(|s| s == "Chargement…") {
                            self.status = Ok(String::new());
                        }
                    }
                    Err(e) => self.status = Err(e),
                }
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
            Msg::Done(result) => {
                self.status = result;
                self.refresh();
            }
        }
    }

    fn selected(&self) -> Option<&Item> {
        self.items.get(self.table.selected()?)
    }

    /// Renvoie false pour quitter.
    fn key(&mut self, key: KeyEvent, terminal: &mut DefaultTerminal) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return false;
        }
        match &mut self.mode {
            Mode::List => return self.key_list(key.code, terminal),
            Mode::Logs { text, up, left, .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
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
                KeyCode::Esc => self.mode = Mode::List,
                KeyCode::Char('s') if ctrl => match form.save() {
                    Ok(name) => {
                        let hint = if form.name.is_some() { "r pour appliquer" } else { "s pour démarrer" };
                        self.saved(&name, hint);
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
                    self.spawn(move || {
                        Msg::Done(backend::delete(&item).map(|_| format!("{} supprimé", item.name)))
                    });
                }
                self.mode = Mode::List;
            }
            Mode::Invalid { name, text, .. } => match key.code {
                KeyCode::Char('e') => {
                    let (name, text) = (name.clone(), text.clone());
                    self.edit_text(name, text, terminal);
                }
                KeyCode::Esc => self.mode = Mode::List,
                _ => {}
            },
        }
        true
    }

    fn key_list(&mut self, code: KeyCode, terminal: &mut DefaultTerminal) -> bool {
        match code {
            KeyCode::Char('q') => return false,
            KeyCode::Up => self.table.select_previous(),
            KeyCode::Down => {
                let next = self.table.selected().map_or(0, |i| i + 1);
                self.table.select((!self.items.is_empty()).then(|| next.min(self.items.len() - 1)));
            }
            KeyCode::Char('n') => self.mode = Mode::Form(Form::create()),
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
            KeyCode::Char('s') => self.action(item, "start", "Démarrage"),
            KeyCode::Char('x') => self.action(item, "stop", "Arrêt"),
            KeyCode::Char('r') => self.action(item, "restart", "Redémarrage"),
            KeyCode::Char('l') | KeyCode::Enter => {
                self.mode = Mode::Logs { item, text: "Chargement…".into(), up: 0, left: 0 };
                self.refresh();
            }
            KeyCode::Char('e' | 't' | 'd') if item.kind == Kind::Podman => {
                self.status = Err(format!("{} n'a pas de fichier Quadlet : ni édition ni suppression ici", item.name));
            }
            KeyCode::Char('d') => self.mode = Mode::ConfirmDelete(item),
            KeyCode::Char('e' | 't') => match backend::read_unit(&item.name) {
                Ok(text) if code == KeyCode::Char('e') => self.mode = Mode::Form(Form::edit(&item.name, &text)),
                Ok(text) => self.edit_text(item.name, text, terminal),
                Err(e) => self.status = Err(e),
            },
            _ => {}
        }
    }

    fn action(&mut self, item: Item, verb: &'static str, label: &'static str) {
        self.status = Ok(format!("{label} de {}…", item.name));
        self.spawn(move || {
            Msg::Done(backend::action(&item, verb).map(|_| format!("{label} de {} demandé", item.name)))
        });
    }

    fn saved(&mut self, name: &str, hint: &str) {
        self.status = Ok(format!("{name}.container enregistré — {hint}"));
        self.mode = Mode::List;
        self.refresh();
    }

    /// Édite le texte brut dans l'éditeur du compte ($VISUAL, $EDITOR ou nano).
    fn edit_text(&mut self, name: String, text: String, terminal: &mut DefaultTerminal) {
        self.mode = Mode::List;
        let dir = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let path = format!("{dir}/podcontrol-{}.container", process::id());
        if let Err(e) = fs::write(&path, &text) {
            self.status = Err(e.to_string());
            return;
        }
        ratatui::restore();
        let exit = process::Command::new("sh")
            .args(["-c", "${VISUAL:-${EDITOR:-nano}} \"$1\"", "sh", &path])
            .status();
        *terminal = ratatui::init();
        let edited = fs::read_to_string(&path);
        let _ = fs::remove_file(&path);
        match (exit, edited) {
            (Ok(code), Ok(new)) if code.success() => {
                if backend::read_unit(&name).is_ok_and(|current| current == new) {
                    self.status = Ok("Aucune modification".into());
                } else {
                    match backend::save(&name, &new) {
                        Ok(()) => self.saved(&name, "r pour appliquer"),
                        Err(error) => self.mode = Mode::Invalid { name, text: new, error },
                    }
                }
            }
            _ => self.status = Err("L'éditeur a échoué, fichier inchangé".into()),
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let [body, status, help] =
            Layout::vertical([Constraint::Min(3), Constraint::Length(1), Constraint::Length(1)]).areas(frame.area());
        let keys = match &self.mode {
            Mode::List => "n nouveau  e éditer  t texte  s démarrer  x arrêter  r redémarrer  l logs  d supprimer  q quitter",
            Mode::Logs { .. } => "↑↓ PgUp PgDn défiler  ←→ décaler  Fin suivre  Échap retour",
            Mode::Form(_) => "↑↓ Tab champ  Entrée ajouter une ligne (•)  Ctrl+S enregistrer  Échap annuler",
            Mode::ConfirmDelete(_) => "o supprimer  toute autre touche : annuler",
            Mode::Invalid { .. } => "e corriger le texte  Échap abandonner les modifications",
        };
        frame.render_widget(Line::from(keys).dark_gray(), help);
        let block = |title: String| Block::bordered().title(title.bold());

        match &self.mode {
            Mode::List => {
                self.draw_list(frame, body);
                let line = match &self.status {
                    Ok(s) => Line::from(s.as_str()).cyan(),
                    Err(e) => Line::from(e.replace('\n', " | ")).red(),
                };
                frame.render_widget(line, status);
            }
            Mode::Logs { item, text, up, left } => {
                let height = body.height.saturating_sub(2) as usize;
                let lines: Vec<&str> = text.lines().collect();
                let start = lines.len().saturating_sub(height).saturating_sub(*up);
                let visible: Vec<Line> = lines.iter().skip(start).take(height).map(|l| Line::from(*l)).collect();
                let follow = if *up == 0 { " (en direct)" } else { "" };
                let view = Paragraph::new(visible).scroll((0, *left));
                frame.render_widget(view.block(block(format!(" Logs de {}{follow} ", item.name))), body);
            }
            Mode::Form(form) => {
                let title = form.name.as_ref().map_or(" Nouveau conteneur ".into(), |n| format!(" {n}.container "));
                draw_form(frame, body, block(title), form);
            }
            Mode::ConfirmDelete(item) => {
                let text = format!(
                    "Arrêter {0} et supprimer définitivement {0}.container ?\n\nLes volumes et l'image sont conservés.",
                    item.name
                );
                frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(block(" Supprimer ".into())), body);
            }
            Mode::Invalid { name, error, .. } => {
                let text = format!("Quadlet refuse ce fichier, rien n'a été enregistré :\n\n{error}");
                let title = format!(" {name}.container invalide ");
                frame.render_widget(Paragraph::new(text).red().wrap(Wrap { trim: false }).block(block(title)), body);
            }
        }
    }

    fn draw_list(&mut self, frame: &mut Frame, area: Rect) {
        let rows = self.items.iter().map(|i| {
            let (label, color) = state_label(&i.state);
            let kind = if i.kind == Kind::Quadlet { "quadlet" } else { "manuel" };
            Row::new([
                Cell::from(i.name.as_str()),
                Cell::from(label).style(Style::new().fg(color)),
                Cell::from(kind),
                Cell::from(i.status.as_str()),
                Cell::from(i.ports.as_str()),
                Cell::from(i.image.as_str()),
            ])
        });
        let widths = [
            Constraint::Fill(2),
            Constraint::Length(16),
            Constraint::Length(7),
            Constraint::Length(16),
            Constraint::Fill(2),
            Constraint::Fill(3),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new(["Nom", "État", "Type", "Conteneur", "Ports", "Image"]).bold())
            .row_highlight_style(Style::new().reversed())
            .block(Block::bordered().title(self.title.as_str().bold()));
        frame.render_stateful_widget(table, area, &mut self.table);
    }
}

fn state_label(state: &str) -> (&str, Color) {
    match state {
        "active" | "running" => ("actif", Color::Green),
        "activating" | "reloading" => ("démarrage…", Color::Yellow),
        "deactivating" | "stopping" => ("arrêt…", Color::Yellow),
        "auto-restart" => ("échec, relance", Color::Red),
        "failed" => ("en échec", Color::Red),
        "inactive" | "exited" | "created" | "stopped" => ("arrêté", Color::DarkGray),
        "not-found" => ("fichier invalide", Color::Red),
        other => (other, Color::Yellow),
    }
}

fn draw_form(frame: &mut Frame, area: Rect, block: Block, form: &Form) {
    const LABEL: u16 = 24;
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let error_height = if form.error.is_some() { 4 } else { 0 };
    let [fields, error] = Layout::vertical([Constraint::Min(1), Constraint::Length(error_height)]).areas(inner);
    if let Some(e) = &form.error {
        frame.render_widget(Paragraph::new(e.as_str()).red().wrap(Wrap { trim: false }), error);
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
            let field = &FIELDS[row.field];
            let first = i == 0 || form.rows[i - 1].field != row.field;
            let label = if first { field.label } else { "" };
            let bullet = if field.list { "•" } else { " " };
            let label = Span::from(format!("{label:<21}{bullet}  "));
            if i == form.selected {
                Line::from(vec![label.cyan().bold(), Span::from(row.text.chars().skip(skip).collect::<String>())])
            } else {
                Line::from(vec![label.dark_gray(), Span::from(row.text.as_str())])
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), fields);
    frame.set_cursor_position((
        fields.x + LABEL + (form.cursor - skip) as u16,
        fields.y + (form.selected - top) as u16,
    ));
}
