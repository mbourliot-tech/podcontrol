//! Couleurs, cadres, jauges et courbes dans le style de btop++.

use crate::backend::config_dir;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

// Chaque couleur est un numéro de rôle, remplacé par la vraie teinte à la fin du dessin.
pub const FG: Color = Color::Indexed(0);
pub const BG: Color = Color::Indexed(1);
pub const TITLE: Color = Color::Indexed(2);
pub const DIM: Color = Color::Indexed(3);
pub const OFF: Color = Color::Indexed(4);
pub const KEY: Color = Color::Indexed(5);
pub const INFO: Color = Color::Indexed(6);
pub const OK: Color = Color::Indexed(7);
pub const WARN: Color = Color::Indexed(8);
pub const BAD: Color = Color::Indexed(9);
/// Fond seul : les couleurs du texte restent visibles sur la ligne choisie.
pub const SELECTED: Style = Style::new().bg(Color::Indexed(10));
pub const MEM_TEXT: Color = Color::Indexed(11);
pub const CPU_BOX: Color = Color::Indexed(12);
pub const MEM_BOX: Color = Color::Indexed(13);
pub const DETAIL_BOX: Color = Color::Indexed(14);
pub const LIST_BOX: Color = Color::Indexed(15);

type Gradient = [Color; 3];
pub const CPU: Gradient = [Color::Indexed(16), Color::Indexed(17), BAD];
pub const MEM: Gradient = [Color::Indexed(18), Color::Indexed(19), BAD];

/// Nom dans le fichier de configuration et libellé de chaque rôle.
pub const ROLES: [(&str, &str); 20] = [
    ("texte", "Texte"),
    ("fond", "Fond"),
    ("titre", "Noms et titres"),
    ("discret", "Texte discret"),
    ("vide", "Jauges vides"),
    ("touches", "Touches"),
    ("info", "Informations"),
    ("ok", "Actif, réussi"),
    ("attention", "Attention"),
    ("erreur", "Erreur"),
    ("selection", "Ligne choisie"),
    ("memoire", "Colonne mémoire"),
    ("cadre_cpu", "Cadre cpu"),
    ("cadre_memoire", "Cadre mémoire"),
    ("cadre_detail", "Cadre détail"),
    ("cadre_liste", "Cadre liste"),
    ("cpu_bas", "Courbe cpu, bas"),
    ("cpu_moyen", "Courbe cpu, milieu"),
    ("memoire_bas", "Courbe mémoire, bas"),
    ("memoire_moyen", "Courbe mémoire, milieu"),
];

pub type Palette = [u32; 20];

pub const PRESETS: [(&str, Palette); 5] = [
    ("btop", [
        0xf2f2f2, 0x050508, 0xffffff, 0x9aa0aa, 0x3c404a, 0xe0523a, 0x00d7ff, 0x00ff87, 0xffd700, 0xe0402e,
        0x1f3a8a, 0xd78cff, 0x00e676, 0xffc400, 0xa66bff, 0xcc3b2b, 0x00ff87, 0xffe600, 0x00c8ff, 0xb040ff,
    ]),
    ("nord", [
        0xd8dee9, 0x2e3440, 0xeceff4, 0x8a94a8, 0x4c566a, 0xd08770, 0x88c0d0, 0xa3be8c, 0xebcb8b, 0xbf616a,
        0x4c5f82, 0xb48ead, 0x8fbcbb, 0xebcb8b, 0xb48ead, 0x81a1c1, 0xa3be8c, 0xebcb8b, 0x88c0d0, 0xb48ead,
    ]),
    ("dracula", [
        0xf8f8f2, 0x1e1f29, 0xffffff, 0x8b93b8, 0x44475a, 0xffb86c, 0x8be9fd, 0x50fa7b, 0xf1fa8c, 0xff5555,
        0x44476e, 0xbd93f9, 0x50fa7b, 0xffb86c, 0xbd93f9, 0xff79c6, 0x50fa7b, 0xf1fa8c, 0x8be9fd, 0xbd93f9,
    ]),
    ("gruvbox", [
        0xebdbb2, 0x1d2021, 0xfbf1c7, 0xa89984, 0x504945, 0xfe8019, 0x83a598, 0xb8bb26, 0xfabd2f, 0xfb4934,
        0x45403d, 0xd3869b, 0x8ec07c, 0xfabd2f, 0xd3869b, 0xd65d0e, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b,
    ]),
    ("clair", [
        0x24292f, 0xfafafa, 0x000000, 0x6a737d, 0xd0d7de, 0xb33a1e, 0x0550ae, 0x116329, 0x8a5a00, 0xb3261e,
        0xcfe3ff, 0x6639ba, 0x1a7f37, 0x9a6700, 0x8250df, 0xb3261e, 0x1a7f37, 0xbf8700, 0x0969da, 0x8250df,
    ]),
];

static PALETTE: RwLock<Palette> = RwLock::new(PRESETS[0].1);

pub fn palette() -> Palette {
    *PALETTE.read().unwrap_or_else(|e| e.into_inner())
}

pub fn set_palette(palette: Palette) {
    *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = palette;
}

fn rgb(value: u32) -> [u8; 3] {
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

fn resolve(color: Color, palette: &Palette) -> Color {
    match color {
        Color::Indexed(role) => {
            let [r, g, b] = rgb(palette[role as usize]);
            Color::Rgb(r, g, b)
        }
        other => other,
    }
}

/// Remplace les rôles par les couleurs choisies.
pub fn paint(buffer: &mut Buffer) {
    let palette = palette();
    for cell in &mut buffer.content {
        cell.fg = resolve(cell.fg, &palette);
        cell.bg = resolve(cell.bg, &palette);
    }
}

fn path() -> PathBuf {
    config_dir().with_file_name("podcontrol").join("couleurs.conf")
}

/// Couleurs du fichier ; une ligne absente ou illisible garde la couleur d'origine.
fn parse(text: &str) -> Palette {
    let mut palette = PRESETS[0].1;
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        if let (Some(i), Some(color)) = (ROLES.iter().position(|(k, _)| *k == key.trim()), parse_hex(value.trim())) {
            palette[i] = color;
        }
    }
    palette
}

pub fn parse_hex(text: &str) -> Option<u32> {
    let digits = text.trim_start_matches('#');
    if digits.len() == 6 { u32::from_str_radix(digits, 16).ok() } else { None }
}

pub fn load() {
    set_palette(parse(&fs::read_to_string(path()).unwrap_or_default()));
}

pub fn save() -> Result<(), String> {
    let lines: Vec<String> = ROLES.iter().zip(palette()).map(|((key, _), c)| format!("{key} = #{c:06x}\n")).collect();
    let path = path();
    fs::create_dir_all(path.with_file_name("")).and_then(|_| fs::write(&path, lines.concat())).map_err(|e| e.to_string())
}

/// Change la teinte (en degrés) et la luminosité (de -1 à 1) d'une couleur.
pub fn shift(color: u32, hue: f64, light: f64) -> u32 {
    let [r, g, b] = rgb(color).map(|c| c as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let delta = max - min;
    let old_hue = match max {
        _ if delta == 0.0 => 0.0,
        m if m == r => 60.0 * ((g - b) / delta).rem_euclid(6.0),
        m if m == g => 60.0 * ((b - r) / delta + 2.0),
        _ => 60.0 * ((r - g) / delta + 4.0),
    };
    let mut saturation = if max == 0.0 { 0.0 } else { delta / max };
    // Un gris n'a pas de teinte : on lui en donne une.
    if hue != 0.0 && saturation < 0.1 {
        saturation = 0.6;
    }
    let value = (max + light).clamp(0.0, 1.0);
    let h = (old_hue + hue).rem_euclid(360.0) / 60.0;
    let channel = |n: f64| {
        let k = (n + h).rem_euclid(6.0);
        ((value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    channel(5.0) << 16 | channel(3.0) << 8 | channel(1.0)
}

/// Couleur du dégradé pour un taux de 0 à 1.
pub fn color(gradient: &Gradient, ratio: f64) -> Color {
    let palette = palette();
    let stop = |i: usize| match gradient[i] {
        Color::Indexed(role) => rgb(palette[role as usize]),
        _ => [0; 3],
    };
    let t = ratio.clamp(0.0, 1.0) * 2.0;
    let (from, to, t) = if t < 1.0 { (stop(0), stop(1), t) } else { (stop(1), stop(2), t - 1.0) };
    let mix = |i: usize| (from[i] as f64 + (to[i] as f64 - from[i] as f64) * t).round() as u8;
    Color::Rgb(mix(0), mix(1), mix(2))
}

/// Cadre arrondi avec un titre incrusté dans la bordure.
pub fn frame_box(title: &str, border: Color) -> Block<'static> {
    let block = Block::bordered().border_type(BorderType::Rounded).border_style(border);
    if title.is_empty() { block } else { block.title(tab(vec![title.to_string().fg(TITLE).bold()], border)) }
}

pub fn tab(content: Vec<Span<'static>>, border: Color) -> Line<'static> {
    let mut spans = vec!["┐".fg(border)];
    spans.extend(content);
    spans.push("┌".fg(border));
    Line::from(spans)
}

/// Jauge ■■■■■ dont la partie remplie suit le dégradé.
pub fn meter(ratio: f64, width: usize, gradient: &Gradient) -> Vec<Span<'static>> {
    let filled = (ratio * width as f64).round() as usize;
    (0..width)
        .map(|i| "■".fg(if i < filled { color(gradient, i as f64 / width as f64) } else { OFF }))
        .collect()
}

/// Courbe pleine en braille : 2 mesures par caractère, les plus récentes à droite.
pub fn graph(history: &[f64], width: usize, height: usize, gradient: &Gradient) -> Vec<Line<'static>> {
    const LEFT: [u32; 5] = [0, 0x40, 0x44, 0x46, 0x47];
    const RIGHT: [u32; 5] = [0, 0x80, 0xa0, 0xb0, 0xb8];
    let points = width * 2;
    let recent = &history[history.len().saturating_sub(points)..];
    let missing = points - recent.len();
    // Hauteur en points, avec au moins une ligne de base là où il y a une mesure.
    let dots = |i: usize| match i.checked_sub(missing) {
        Some(i) => ((recent[i].clamp(0.0, 1.0) * (height * 4) as f64).round() as usize).max(1),
        None => 0,
    };
    (0..height)
        .rev()
        .map(|row| {
            let part = |i: usize| dots(i).saturating_sub(row * 4).min(4);
            let text: String = (0..width)
                .map(|x| char::from_u32(0x2800 + LEFT[part(x * 2)] + RIGHT[part(x * 2 + 1)]).unwrap_or(' '))
                .collect();
            if height > 1 {
                return Line::from(text.fg(color(gradient, (row as f64 + 0.5) / height as f64)));
            }
            // Sur une seule ligne, la couleur suit la valeur de chaque colonne.
            let peak = |x: usize| dots(x * 2).max(dots(x * 2 + 1)) as f64 / 4.0;
            text.chars().enumerate().map(|(x, c)| c.to_string().fg(color(gradient, peak(x) - 0.25))).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: Vec<Line>) -> Vec<String> {
        lines.iter().map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect()).collect()
    }

    #[test]
    fn graph_fills_from_the_bottom_right() {
        assert_eq!(text(graph(&[0.0, 1.0], 2, 1, &CPU)), ["\u{2800}⣸"]);
        assert_eq!(text(graph(&[0.5, 1.0], 1, 2, &CPU)), ["⢸", "⣿"]);
    }

    #[test]
    fn reads_colors_and_keeps_defaults() {
        let palette = parse("ok = #123456\nerreur = rouge\ninconnu = #000000\n");
        assert_eq!((palette[7], palette[9]), (0x123456, PRESETS[0].1[9]));
    }

    #[test]
    fn shifts_hue_and_light() {
        assert_eq!(shift(0xff0000, 120.0, 0.0), 0x00ff00);
        assert_eq!(shift(0x00ff00, -120.0, 0.0), 0xff0000);
        assert_eq!(shift(0x12ab9f, 0.0, 0.0), 0x12ab9f);
        assert_eq!(shift(0xffffff, 0.0, -1.0), 0x000000);
    }

    #[test]
    fn gradient_ends() {
        assert_eq!(color(&CPU, 0.0), Color::Rgb(0x00, 0xff, 0x87));
        assert_eq!(color(&CPU, 2.0), Color::Rgb(0xe0, 0x40, 0x2e));
    }
}
