//! Disposition des panneaux autour de la liste, choisie par le compte.

use crate::backend::config_dir;
use ratatui::layout::{Constraint, Layout, Rect};
use std::fs;
use std::path::PathBuf;

/// Nom dans le fichier de configuration et libellé de chaque panneau.
pub const PANELS: [(&str, &str); 3] = [("cpu", "cpu"), ("memoire", "mémoire"), ("detail", "détail")];
pub const DETAIL: usize = 2;

/// Côtés de la liste ; les deux premiers prennent toute la largeur.
pub const TOP: usize = 0;
pub const BOTTOM: usize = 1;
pub const LEFT: usize = 2;
pub const RIGHT: usize = 3;
pub const SIDES: [(&str, &str); 4] = [("haut", "en haut"), ("bas", "en bas"), ("gauche", "à gauche"), ("droite", "à droite")];

/// En dessous, les colonnes de gauche et de droite sont cachées.
pub const NARROW: u16 = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Panels {
    /// Ordre des panneaux d'un même côté.
    order: [usize; 3],
    /// None : masqué.
    pub side: [Option<usize>; 3],
    /// Part de son côté en %, 0 = automatique.
    share: [u16; 3],
    /// Hauteur ou largeur de chaque côté, 0 = automatique.
    size: [u16; 4],
}

pub const DEFAULT: Panels = Panels { order: [0, 1, 2], side: [Some(TOP), Some(LEFT), Some(LEFT)], share: [0; 3], size: [0; 4] };

fn is_column(side: usize) -> bool {
    side >= LEFT
}

impl Panels {
    fn members(&self, side: usize) -> Vec<usize> {
        self.order.into_iter().filter(|p| self.side[*p] == Some(side)).collect()
    }

    /// Place de chaque panneau (vide s'il est caché), puis de la liste.
    pub fn arrange(&self, area: Rect) -> ([Rect; 3], Rect) {
        let mut sizes = [0; 4];
        for (side, size) in sizes.iter_mut().enumerate() {
            let shown = !self.members(side).is_empty() && (!is_column(side) || area.width >= NARROW);
            *size = match self.size[side] {
                _ if !shown => 0,
                0 if is_column(side) => 38,
                0 => (area.height * 3 / 10).clamp(8, 14),
                chosen => chosen,
            };
        }
        // La liste garde toujours une place, même si le terminal a rétréci.
        for (a, b, room) in [(TOP, BOTTOM, area.height.saturating_sub(4)), (LEFT, RIGHT, area.width.saturating_sub(40))] {
            if sizes[a] + sizes[b] > room {
                let both = sizes[a] > 0 && sizes[b] > 0;
                let limit = if both { room / 2 } else { room };
                sizes[a] = sizes[a].min(limit);
                sizes[b] = sizes[b].min(limit);
            }
        }
        let [top, rest, bottom] =
            Layout::vertical([Constraint::Length(sizes[TOP]), Constraint::Min(0), Constraint::Length(sizes[BOTTOM])]).areas(area);
        let [left, list, right] =
            Layout::horizontal([Constraint::Length(sizes[LEFT]), Constraint::Min(0), Constraint::Length(sizes[RIGHT])]).areas(rest);

        let mut areas = [Rect::ZERO; 3];
        for (side, zone) in [top, bottom, left, right].into_iter().enumerate() {
            let members = self.members(side);
            let constraints = members.iter().map(|&p| match self.share[p] {
                _ if members.len() == 1 => Constraint::Fill(1),
                0 if is_column(side) && p == DETAIL => Constraint::Min(9),
                0 => Constraint::Fill(2),
                share => Constraint::Percentage(share),
            });
            let layout = if is_column(side) { Layout::vertical(constraints) } else { Layout::horizontal(constraints) };
            for (&panel, area) in members.iter().zip(layout.split(zone).iter()) {
                areas[panel] = *area;
            }
        }
        (areas, list)
    }

    pub fn place(&mut self, panel: usize, side: Option<usize>) {
        self.side[panel] = side;
        self.share[panel] = 0;
    }

    /// Le panneau passe après les autres de son côté, ou en premier s'il était dernier.
    pub fn reorder(&mut self, panel: usize) {
        let Some(side) = self.side[panel] else { return };
        let was_last = self.members(side).last() == Some(&panel);
        let mut others = self.order.into_iter().filter(|p| *p != panel);
        let (a, b) = (others.next().unwrap_or(0), others.next().unwrap_or(0));
        self.order = if was_last { [panel, a, b] } else { [a, b, panel] };
    }

    /// Agrandit ou réduit le côté où se trouve le panneau.
    pub fn resize(&mut self, panel: usize, grow: bool, area: Rect) {
        let Some(side) = self.side[panel] else { return };
        let shown = self.arrange(area).0[panel];
        let (now, step, min, max) =
            if is_column(side) { (shown.width, 2, 24, area.width / 2) } else { (shown.height, 1, 5, area.height.saturating_sub(10)) };
        let next = if grow { now + step } else { now.saturating_sub(step) };
        self.size[side] = next.min(max).max(min);
    }

    /// Change la part du panneau face à ceux du même côté, qui se partagent le reste.
    pub fn resize_share(&mut self, panel: usize, grow: bool, area: Rect) {
        let Some(side) = self.side[panel] else { return };
        let members = self.members(side);
        if members.len() < 2 {
            return;
        }
        let areas = self.arrange(area).0;
        let length = |p: usize| if is_column(side) { areas[p].height } else { areas[p].width };
        let total: u16 = members.iter().map(|p| length(*p)).sum();
        let now = match self.share[panel] {
            0 => (length(panel) * 20 + total / 2) / total.max(1) * 5,
            share => share,
        };
        let next = if grow { now + 5 } else { now.saturating_sub(5) };
        for p in &members {
            self.share[*p] = 0;
        }
        self.share[panel] = next.clamp(20, 100 - 20 * (members.len() as u16 - 1));
    }

    fn text(&self) -> String {
        let mut text = String::from("# Panneaux, dans l'ordre : haut, bas, gauche, droite ou masqué, puis part en % (0 = auto)\n");
        for p in self.order {
            text += &format!("{} = {} {}\n", PANELS[p].0, self.side[p].map_or("masque", |s| SIDES[s].0), self.share[p]);
        }
        for (i, (name, _)) in SIDES.iter().enumerate() {
            text += &format!("taille_{name} = {}\n", self.size[i]);
        }
        text
    }

    /// Une ligne absente ou illisible garde la valeur d'origine.
    fn parse(text: &str) -> Self {
        let mut panels = DEFAULT;
        let mut order = Vec::new();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, mut words) = (key.trim(), value.split_whitespace());
            let first = words.next().unwrap_or("");
            if let Some(p) = PANELS.iter().position(|(name, _)| *name == key) {
                let side = SIDES.iter().position(|(name, _)| *name == first);
                if side.is_some() || first == "masque" {
                    panels.side[p] = side;
                    panels.share[p] = words.next().and_then(|w| w.parse().ok()).map_or(0, |v: u16| v.min(80));
                }
                if !order.contains(&p) {
                    order.push(p);
                }
            } else if let Some(s) = SIDES.iter().position(|(name, _)| key.strip_prefix("taille_") == Some(name)) {
                panels.size[s] = first.parse().map_or(0, |v: u16| v.min(500));
            }
        }
        order.extend(DEFAULT.order.into_iter().filter(|p| !order.contains(p)).collect::<Vec<_>>());
        panels.order = [order[0], order[1], order[2]];
        panels
    }
}

fn path() -> PathBuf {
    config_dir().with_file_name("podcontrol").join("panneaux.conf")
}

pub fn load() -> Panels {
    Panels::parse(&fs::read_to_string(path()).unwrap_or_default())
}

pub fn save(panels: &Panels) -> Result<(), String> {
    let path = path();
    fs::create_dir_all(path.with_file_name("")).and_then(|_| fs::write(&path, panels.text())).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_is_the_original_one() {
        for (width, height) in [(80, 23), (99, 40), (100, 23), (130, 25), (200, 60)] {
            let area = Rect::new(0, 0, width, height);
            let cpu_height = (height * 3 / 10).clamp(8, 14);
            let [cpu, rest] = Layout::vertical([Constraint::Length(cpu_height), Constraint::Min(4)]).areas(area);
            let (areas, list) = DEFAULT.arrange(area);
            assert_eq!(areas[0], cpu);
            if width < 100 {
                assert!(list == rest && areas[1].is_empty() && areas[2].is_empty());
                continue;
            }
            let [side, right] = Layout::horizontal([Constraint::Length(38), Constraint::Min(40)]).areas(rest);
            let [mem, detail] = Layout::vertical([Constraint::Fill(2), Constraint::Min(9)]).areas(side);
            assert_eq!((areas[1], areas[2], list), (mem, detail, right), "{width}x{height}");
        }
    }

    #[test]
    fn panels_never_overlap_and_list_stays() {
        let places = [None, Some(TOP), Some(BOTTOM), Some(LEFT), Some(RIGHT)];
        for (width, height) in [(20, 6), (80, 23), (100, 23), (130, 25)] {
            let area = Rect::new(0, 0, width, height);
            for n in 0..125 {
                let mut panels = DEFAULT;
                panels.side = [places[n % 5], places[n / 5 % 5], places[n / 25]];
                panels.size = [500; 4];
                let (areas, list) = panels.arrange(area);
                assert!(list.height >= 4 && list.width >= width.min(40), "{width}x{height} {panels:?}");
                let shown: u32 = areas.iter().chain([&list]).map(|r| r.area()).sum();
                assert!(shown <= area.area());
            }
        }
    }

    #[test]
    fn edits_and_saves() {
        let area = Rect::new(0, 0, 130, 25);
        let mut panels = DEFAULT;
        panels.place(1, Some(TOP));
        panels.reorder(0);
        panels.resize(0, true, area);
        panels.resize_share(1, true, area);
        let (areas, _) = panels.arrange(area);
        assert!(areas[1].x == 0 && areas[1].width > areas[0].width && areas[0].height == 9 && areas[2].height == 16);
        assert_eq!(Panels::parse(&panels.text()), panels);
        // Resté seul, un panneau reprend toute la place.
        panels.place(0, None);
        assert_eq!(panels.arrange(area).0[1].width, 130);
        assert_eq!(Panels::parse("cpu = ailleurs\nmemoire = masque\ntaille_haut = x"), Panels { side: [Some(TOP), None, Some(LEFT)], ..DEFAULT });
    }
}
