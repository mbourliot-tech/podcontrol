//! Formulaire des champs courants d'un fichier .container.

use crate::backend;
use crate::quadlet::Unit;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

pub struct Field {
    section: &'static str,
    key: &'static str,
    pub label: &'static str,
    /// Plusieurs valeurs possibles, une par ligne.
    pub list: bool,
    default: &'static str,
}

const fn field(section: &'static str, key: &'static str, label: &'static str, list: bool, default: &'static str) -> Field {
    Field { section, key, label, list, default }
}

/// Le premier champ (nom du fichier) n'existe qu'à la création.
pub const FIELDS: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Container", "Image", "Image", false, "docker.io/library/"),
    field("Container", "PublishPort", "Port hôte:conteneur", true, ""),
    field("Container", "Volume", "Volume", true, ""),
    field("Container", "Environment", "Variable NOM=valeur", true, ""),
    field("Container", "Network", "Réseau", true, ""),
    field("Container", "Exec", "Commande", false, ""),
    field("Service", "Restart", "Redémarrage", false, "on-failure"),
    field("Install", "WantedBy", "Lancé au boot par", false, "default.target"),
];

pub struct Row {
    pub field: usize,
    pub text: String,
}

pub struct Form {
    /// None à la création.
    pub name: Option<String>,
    base: Unit,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub cursor: usize,
    pub error: Option<String>,
}

impl Form {
    pub fn create() -> Self {
        // Les 90 s par défaut de systemd sont trop courtes pour télécharger une grosse image.
        let base = Unit::parse("[Unit]\n\n[Container]\n\n[Service]\nTimeoutStartSec=900\n\n[Install]\n");
        let rows = FIELDS.iter().enumerate().map(|(field, f)| Row { field, text: f.default.into() }).collect();
        Form { name: None, base, rows, selected: 0, cursor: 0, error: None }
    }

    pub fn edit(name: &str, text: &str) -> Self {
        let base = Unit::parse(text);
        let mut rows = Vec::new();
        for (field, f) in FIELDS.iter().enumerate().skip(1) {
            let mut values = base.get(f.section, f.key);
            if values.is_empty() {
                values.push(String::new());
            }
            rows.extend(values.into_iter().map(|text| Row { field, text }));
        }
        let mut form = Form { name: Some(name.into()), base, rows, selected: 0, cursor: 0, error: None };
        form.select(0);
        form
    }

    pub fn save(&mut self) -> Result<String, String> {
        let value = |field: usize| -> Vec<String> {
            self.rows.iter().filter(|r| r.field == field).map(|r| r.text.trim().to_string()).filter(|t| !t.is_empty()).collect()
        };
        let name = match &self.name {
            Some(name) => name.clone(),
            None => {
                let name = value(0).pop().unwrap_or_default();
                backend::check_new_name(&name)?;
                name
            }
        };
        let mut unit = Unit::parse(&self.base.text());
        for (i, f) in FIELDS.iter().enumerate().skip(1) {
            unit.set(f.section, f.key, &value(i));
        }
        backend::save(&name, &unit.text())?;
        Ok(name)
    }

    fn select(&mut self, row: usize) {
        self.selected = row;
        self.cursor = self.rows[row].text.chars().count();
    }

    pub fn key(&mut self, key: KeyEvent) {
        let last = self.rows.len() - 1;
        let len = self.rows[self.selected].text.chars().count();
        match key.code {
            KeyCode::Up | KeyCode::BackTab => self.select(self.selected.saturating_sub(1)),
            KeyCode::Down | KeyCode::Tab => self.select((self.selected + 1).min(last)),
            KeyCode::Enter => {
                let field = self.rows[self.selected].field;
                if FIELDS[field].list && len > 0 {
                    self.rows.insert(self.selected + 1, Row { field, text: String::new() });
                }
                self.select((self.selected + 1).min(self.rows.len() - 1));
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(len),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = len,
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.remove_char();
            }
            KeyCode::Delete if self.cursor < len => self.remove_char(),
            KeyCode::Char(c) => {
                let at = self.byte_pos();
                self.rows[self.selected].text.insert(at, c);
                self.cursor += 1;
            }
            _ => {}
        }
    }

    fn byte_pos(&self) -> usize {
        let text = &self.rows[self.selected].text;
        text.char_indices().nth(self.cursor).map_or(text.len(), |(i, _)| i)
    }

    fn remove_char(&mut self) {
        let at = self.byte_pos();
        self.rows[self.selected].text.remove(at);
    }
}
