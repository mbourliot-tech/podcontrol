//! Formulaire des champs courants d'un fichier Quadlet.

use crate::backend::{self, Type};
use crate::quadlet::Unit;
use crate::{registries, resources};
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
const CONTAINER: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Container", "Image", "Image", false, "docker.io/library/"),
    field("Container", "PublishPort", "Port hôte:conteneur", true, ""),
    field("Container", "Volume", "Volume", true, ""),
    field("Container", "Environment", "Variable NOM=valeur", true, ""),
    field("Container", "Secret", "Secret", true, ""),
    field("Container", "Network", "Réseau", true, ""),
    field("Container", "Pod", "Pod", false, ""),
    field("Container", "Exec", "Commande", false, ""),
    field("Service", "Restart", "Redémarrage", false, "on-failure"),
    field("Install", "WantedBy", "Lancé au boot par", false, "default.target"),
];

const POD: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Pod", "PublishPort", "Port hôte:conteneur", true, ""),
    field("Pod", "Volume", "Volume", true, ""),
    field("Pod", "Network", "Réseau", true, ""),
    field("Install", "WantedBy", "Lancé au boot par", false, "default.target"),
];

const VOLUME: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Volume", "VolumeName", "Nom chez Podman", false, ""),
    field("Volume", "Type", "Type (ex. nfs)", false, ""),
    field("Volume", "Device", "Source", false, ""),
    field("Volume", "Options", "Options de montage", false, ""),
];

const NETWORK: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Network", "NetworkName", "Nom chez Podman", false, ""),
    field("Network", "Subnet", "Sous-réseau", true, ""),
    field("Network", "Gateway", "Passerelle", true, ""),
    field("Network", "DNS", "Serveur DNS", true, ""),
    field("Network", "Internal", "Sans Internet (true)", false, ""),
    field("Network", "IPv6", "IPv6 (true)", false, ""),
];

const SECRET: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("", "", "Valeur", false, ""),
    field("", "", "Valeur, à nouveau", false, ""),
];

const REGISTRY: &[Field] = &[
    field("", "", "Registre", false, "docker.io"),
    field("", "", "Utilisateur", false, ""),
    field("", "", "Mot de passe / jeton", false, ""),
];

const TIMER: &[Field] = &[
    field("", "", "Nom", false, ""),
    field("Unit", "Description", "Description", false, ""),
    field("Timer", "Unit", "Conteneur", false, ""),
    field("Timer", "OnCalendar", "Horaire", true, ""),
    field("Timer", "OnBootSec", "Délai après le boot", false, ""),
    field("Timer", "Persistent", "Rattraper si éteint", false, "true"),
];

fn fields(ty: Type) -> &'static [Field] {
    match ty {
        Type::Container => CONTAINER,
        Type::Pod => POD,
        Type::Volume => VOLUME,
        Type::Network => NETWORK,
        Type::Secret => SECRET,
        Type::Registry => REGISTRY,
        Type::Timer => TIMER,
    }
}

pub struct Row {
    pub field: usize,
    pub text: String,
}

/// Liste des volumes, réseaux ou secrets existants, ouverte avec F3.
pub struct Picker {
    pub options: Vec<String>,
    pub selected: usize,
}

pub struct Form {
    pub ty: Type,
    pub fields: &'static [Field],
    /// None à la création.
    pub file: Option<String>,
    pub picker: Option<Picker>,
    base: Unit,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub cursor: usize,
    pub error: Option<String>,
    /// Connexion à un registre en cours.
    pub busy: bool,
}

impl Form {
    pub fn create(ty: Type) -> Self {
        let base = match ty {
            // Les 90 s par défaut de systemd sont trop courtes pour télécharger une grosse image.
            Type::Container => "[Unit]\n\n[Container]\n\n[Service]\nTimeoutStartSec=900\n\n[Install]\n",
            Type::Pod => "[Unit]\n\n[Pod]\n\n[Install]\n",
            Type::Volume => "[Unit]\n\n[Volume]\n",
            Type::Network => "[Unit]\n\n[Network]\n",
            Type::Secret | Type::Registry => "",
            Type::Timer => "[Unit]\n\n[Timer]\n\n[Install]\nWantedBy=timers.target\n",
        };
        let fields = fields(ty);
        let rows = fields.iter().enumerate().map(|(field, f)| Row { field, text: f.default.into() }).collect();
        let mut form =
            Form { ty, fields, file: None, picker: None, base: Unit::parse(base), rows, selected: 0, cursor: 0, error: None, busy: false };
        // Curseur après le texte prérempli.
        form.select(0);
        form
    }

    /// Nouvelle valeur pour un secret existant.
    pub fn replace_secret(name: &str) -> Self {
        let mut form = Form::create(Type::Secret);
        form.file = Some(name.into());
        form.rows.remove(0);
        form
    }

    /// Nouveaux identifiants pour un registre déjà connecté.
    pub fn relogin(registry: &str, user: &str) -> Self {
        let mut form = Form::create(Type::Registry);
        form.file = Some(registry.into());
        form.rows.remove(0);
        form.rows[0].text = user.into();
        form.select(1);
        form
    }

    /// Registre, utilisateur et mot de passe saisis, une fois contrôlés.
    pub fn credentials(&self) -> Result<[String; 3], String> {
        let text = |field: usize| self.rows.iter().find(|r| r.field == field).map_or("", |r| r.text.as_str());
        let registry = self.file.as_deref().unwrap_or(text(0).trim());
        let (user, password) = (text(1).trim(), text(2));
        registries::check(registry, user, password)?;
        Ok([registry, user, password].map(String::from))
    }

    /// Les valeurs confidentielles ne sont jamais affichées.
    pub fn is_masked(&self, row: &Row) -> bool {
        match self.ty {
            Type::Secret => row.field > 0,
            Type::Registry => row.field == 2,
            _ => false,
        }
    }

    fn save_secret(&self) -> Result<String, String> {
        // La valeur est prise telle quelle : un espace peut en faire partie.
        let text = |field: usize| self.rows.iter().find(|r| r.field == field).map_or("", |r| r.text.as_str());
        let name = self.file.as_deref().unwrap_or(text(0).trim());
        backend::check_name(name)?;
        if text(1).is_empty() {
            return Err("La valeur est vide".into());
        }
        if text(1) != text(2) {
            return Err("Les deux valeurs sont différentes".into());
        }
        backend::save_secret(name, text(1), self.file.is_some())?;
        Ok(name.into())
    }

    pub fn edit(file: &str, text: &str) -> Self {
        let ty = Type::of(file);
        let fields = fields(ty);
        let base = Unit::parse(text);
        let mut rows = Vec::new();
        for (field, f) in fields.iter().enumerate().skip(1) {
            let mut values = base.get(f.section, f.key);
            if values.is_empty() {
                values.push(String::new());
            }
            rows.extend(values.into_iter().map(|text| Row { field, text }));
        }
        let mut form =
            Form { ty, fields, file: Some(file.into()), picker: None, base, rows, selected: 0, cursor: 0, error: None, busy: false };
        form.select(0);
        form
    }

    pub fn save(&mut self) -> Result<String, String> {
        if self.ty == Type::Secret {
            return self.save_secret();
        }
        let value = |field: usize| -> Vec<String> {
            self.rows.iter().filter(|r| r.field == field).map(|r| r.text.trim().to_string()).filter(|t| !t.is_empty()).collect()
        };
        let file = match &self.file {
            Some(file) => file.clone(),
            None => {
                let name = value(0).pop().unwrap_or_default();
                backend::check_new_name(&name, self.ty)?
            }
        };
        let mut unit = Unit::parse(&self.base.text());
        for (i, f) in self.fields.iter().enumerate().skip(1) {
            unit.set(f.section, f.key, &value(i));
        }
        if self.ty == Type::Timer {
            let Some(service) = value(2).pop() else {
                return Err("Choisissez un conteneur avec F3".into());
            };
            if !service.contains('.') {
                unit.set("Timer", "Unit", &[format!("{service}.service")]);
            }
        }
        backend::save(&file, &unit.text())?;
        Ok(file)
    }

    fn select(&mut self, row: usize) {
        self.selected = row;
        self.cursor = self.rows[row].text.chars().count();
    }

    /// Type d'élément que F3 propose pour le champ courant.
    pub fn pickable(&self) -> Option<Type> {
        match (self.ty, self.fields[self.rows[self.selected].field].key) {
            (Type::Container | Type::Pod, "Volume") => Some(Type::Volume),
            (Type::Container | Type::Pod, "Network") => Some(Type::Network),
            (Type::Container, "Pod") => Some(Type::Pod),
            (Type::Container, "Secret") => Some(Type::Secret),
            (Type::Timer, "Unit") => Some(Type::Container),
            (Type::Timer, "OnCalendar") => Some(Type::Timer),
            _ => None,
        }
    }

    fn key_picker(&mut self, code: KeyCode) {
        let Some(picker) = &mut self.picker else { return };
        match code {
            KeyCode::Up => picker.selected = picker.selected.saturating_sub(1),
            KeyCode::Down => picker.selected = (picker.selected + 1).min(picker.options.len().saturating_sub(1)),
            KeyCode::Esc => self.picker = None,
            KeyCode::Enter => {
                if let Some(choice) = picker.options.get(picker.selected) {
                    let row = &mut self.rows[self.selected];
                    // Garde ce qui suit déjà le nom : « ancien:/data » devient « nouveau:/data ».
                    row.text = match self.fields[row.field].key {
                        "Volume" => format!("{choice}:{}", row.text.split_once(':').map_or("/", |(_, path)| path)),
                        "Secret" => match row.text.split_once(',') {
                            Some((_, options)) => format!("{choice},{options}"),
                            None => format!("{choice},type=env,target={}", env_name(choice)),
                        },
                        "OnCalendar" => choice.split("  —").next().unwrap_or(choice).into(),
                        _ => choice.clone(),
                    };
                }
                self.picker = None;
                self.select(self.selected);
            }
            _ => {}
        }
    }

    pub fn key(&mut self, key: KeyEvent) {
        if self.picker.is_some() {
            return self.key_picker(key.code);
        }
        if let (KeyCode::F(3), Some(ty)) = (key.code, self.pickable()) {
            match resources::choices(ty) {
                Ok(options) if options.is_empty() => {
                    self.error = Some("Rien à choisir : créez-en un d'abord dans son onglet (Tab)".into());
                }
                Ok(options) => self.picker = Some(Picker { options, selected: 0 }),
                Err(e) => self.error = Some(e),
            }
            return;
        }
        let last = self.rows.len() - 1;
        let len = self.rows[self.selected].text.chars().count();
        match key.code {
            KeyCode::Up | KeyCode::BackTab => self.select(self.selected.saturating_sub(1)),
            KeyCode::Down | KeyCode::Tab => self.select((self.selected + 1).min(last)),
            KeyCode::Enter => {
                let field = self.rows[self.selected].field;
                if self.fields[field].list && len > 0 {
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

/// « db-pass » devient « DB_PASS ».
fn env_name(name: &str) -> String {
    name.to_uppercase().replace(['-', '.'], "_")
}
