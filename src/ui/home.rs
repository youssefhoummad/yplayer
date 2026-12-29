// Lib.js home(): the Home view of the reference - "Continue watching" (what has a place, up to 10) and then
// "Recently added" (up to 15, newest first), each under a section title in the same grid as the library.
use egui::{pos2, vec2, Align2, Rect, Ui};

use crate::icon::IconCache;
use crate::library::Item;
use crate::theme::Theme;

const CARD_W: f32 = 220.0;
const GAP: f32 = 16.0;
const NAME_H: f32 = 42.0;

pub struct Outcome {
    pub clicked: Option<std::path::PathBuf>,
    /// a right click on a card: the item and where the pointer was, so the row's own menu opens there
    pub menu: Option<(std::path::PathBuf, egui::Pos2)>,
}


pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    items: &[&Item],
    positions: &std::collections::HashMap<String, f64>,
    watched: &std::collections::HashSet<String>,
    durations: &std::collections::HashMap<std::path::PathBuf, i64>,
    thumbs: &mut crate::ui::thumbs::Thumbs,
) -> Outcome {
    let mut out = Outcome { clicked: None, menu: None };
    let mut y = rect.top() + 12.0;
    let mut sections: Vec<(&str, Vec<&Item>)> = Vec::new();
    // Lib.js home(): what has a place and is not watched yet, in library order, up to ten
    let watching: Vec<&Item> = items
        .iter()
        .copied()
        .filter(|i| positions.contains_key(&i.path.to_string_lossy().to_string()) && !watched.contains(&i.path.to_string_lossy().to_string()))
        .take(10)
        .collect();
    if !watching.is_empty() {
        sections.push((crate::i18n::tr("Continue watching"), watching));
    }
    let mut added: Vec<&Item> = items.to_vec();
    added.sort_by(|a, b| b.added.cmp(&a.added));
    added.truncate(15);
    if !added.is_empty() {
        sections.push((crate::i18n::tr("Recently added"), added));
    }
    // the page reads from its leading edge: in an Arabic window the section titles sit at the right and the grid
    // starts there, so the first card is the rightmost one
    let rtl = crate::i18n::rtl();
    let lead_x = if rtl { rect.right() - 30.0 - CARD_W } else { rect.left() + 30.0 };
    for (section, (title, list)) in sections.into_iter().enumerate() {
        let (title_x, title_align) = if rtl { (rect.right() - 30.0, Align2::RIGHT_CENTER) } else { (rect.left() + 30.0, Align2::LEFT_CENTER) };
        crate::controls::t::t(ui.painter(), pos2(title_x, y + 8.0), title_align, title, 15.0, theme.text);
        y += 30.0;
        let inner = rect.width() - 60.0;
        let cols = (((inner + GAP) / (CARD_W + GAP)).floor() as usize).max(1);
        let mut col = 0;
        let mut x = lead_x;
        for item in list {
            let pos = positions.get(item.path.to_string_lossy().as_ref()).copied();
            let dur = durations.get(&item.path).copied().unwrap_or(0) as f64 / 1000.0;
            let entry = pos.map(|p| (p, dur));
            let h = CARD_W * 9.0 / 16.0 + 8.0 + NAME_H;
            let card_rect = Rect::from_min_size(pos2(x, y), vec2(CARD_W, h));
            // a card that would cross the page's bottom edge waits for a scroll this page does not have yet,
            // instead of drawing over the control bar under it
            if card_rect.bottom() > rect.bottom() {
                continue;
            }
            let dur_ms = durations.get(&item.path).copied().unwrap_or(0);
            let (hit, menu) = crate::ui::card::home_card(ui, cache, theme, card_rect, item, entry, dur_ms, thumbs, section);
            if hit {
                out.clicked = Some(item.path.clone());
            }
            if menu {
                if let Some(at) = ui.ctx().pointer_interact_pos() {
                    out.menu = Some((item.path.clone(), at));
                }
            }
            col += 1;
            x += if rtl { -(CARD_W + GAP) } else { CARD_W + GAP };
            if col >= cols {
                col = 0;
                x = lead_x;
                y += h + 18.0;
            }
        }
        if col != 0 {
            y += CARD_W * 9.0 / 16.0 + 8.0 + NAME_H + 18.0;
        }
        y += 10.0;
    }
    out
}
