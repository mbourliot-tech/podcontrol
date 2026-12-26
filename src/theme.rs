//! Couleurs, cadres, jauges et courbes dans le style de btop++.

use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

pub const FG: Color = Color::Rgb(0xf2, 0xf2, 0xf2);
pub const BG: Color = Color::Rgb(0x05, 0x05, 0x08);
pub const TITLE: Color = Color::Rgb(0xff, 0xff, 0xff);
pub const DIM: Color = Color::Rgb(0x9a, 0xa0, 0xaa);
pub const OFF: Color = Color::Rgb(0x3c, 0x40, 0x4a);
pub const KEY: Color = Color::Rgb(0xe0, 0x52, 0x3a);
pub const INFO: Color = Color::Rgb(0x00, 0xd7, 0xff);
pub const OK: Color = Color::Rgb(0x00, 0xff, 0x87);
pub const WARN: Color = Color::Rgb(0xff, 0xd7, 0x00);
pub const BAD: Color = Color::Rgb(0xe0, 0x40, 0x2e);
/// Fond seul : les couleurs du texte restent visibles sur la ligne choisie.
pub const SELECTED: Style = Style::new().bg(Color::Rgb(0x1f, 0x3a, 0x8a));

pub const MEM_TEXT: Color = Color::Rgb(0xd7, 0x8c, 0xff);
pub const CPU_BOX: Color = Color::Rgb(0x00, 0xe6, 0x76);
pub const MEM_BOX: Color = Color::Rgb(0xff, 0xc4, 0x00);
pub const DETAIL_BOX: Color = Color::Rgb(0xa6, 0x6b, 0xff);
pub const LIST_BOX: Color = Color::Rgb(0xcc, 0x3b, 0x2b);

type Gradient = [(u8, u8, u8); 3];
pub const CPU: Gradient = [(0x00, 0xff, 0x87), (0xff, 0xe6, 0x00), (0xe0, 0x40, 0x2e)];
pub const MEM: Gradient = [(0x00, 0xc8, 0xff), (0xb0, 0x40, 0xff), (0xe0, 0x40, 0x2e)];

/// Couleur du dégradé pour un taux de 0 à 1.
pub fn color(gradient: &Gradient, ratio: f64) -> Color {
    let t = ratio.clamp(0.0, 1.0) * 2.0;
    let (from, to, t) = if t < 1.0 { (gradient[0], gradient[1], t) } else { (gradient[1], gradient[2], t - 1.0) };
    let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
    Color::Rgb(mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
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
    fn gradient_ends() {
        assert_eq!(color(&CPU, 0.0), Color::Rgb(0x00, 0xff, 0x87));
        assert_eq!(color(&CPU, 2.0), Color::Rgb(0xe0, 0x40, 0x2e));
    }
}
