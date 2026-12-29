// ListRow.qml - one row of the browser's list view: a 40px row with a 46x30 thumbnail, the name, the artist and
// album, and the length, with the reorder marks and the drag that moves it. Its own module because ListRow.qml is its
// own component (Browser.qml:136 loads it for the list view); the row used to be drawn inline inside browser.rs.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::library::{Item, Kind};
use crate::theme::Theme;

/// Everything ListRow.qml reads from the window it lives in.
pub struct Ctx<'a> {
    /// the file that is playing (`ctl.current`)
    pub playing: Option<&'a std::path::Path>,
    pub durations: &'a std::collections::HashMap<std::path::PathBuf, i64>,
    pub watched: &'a std::collections::HashSet<String>,
    pub sel: &'a std::collections::HashSet<String>,
    /// Settings -> "Dim watched items"
    pub dim_watched: bool,
    /// `reorder`: the playlist is open and its rows can be dragged (ListRow.qml:80-110)
    pub reorder: bool,
    /// yPlayerRTL: the row mirrors - the thumbnail on the right, the length on the left
    pub rtl: bool,
    /// the list's 1fr, measured by the caller from the browser's own width
    pub fr: f32,
}

#[derive(Default)]
pub struct Out {
    pub clicked: Option<std::path::PathBuf>,
    pub opened_folder: Option<std::path::PathBuf>,
    /// (from, to, after): the row was dragged onto another one
    pub move_item: Option<(String, String, bool)>,
}

/// One row. `drag` and `drop` are the browser's drag state, which the row owns while it is being dragged.
#[allow(clippy::too_many_arguments)]
pub fn row(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    painter: &egui::Painter,
    ctx: &Ctx,
    item: &Item,
    row: Rect,
    drag: &mut Option<(String, egui::Pos2)>,
    drop: &mut Option<(String, bool)>,
) -> Out {
    let mut out = Out::default();
    // ListRow.qml:80-92: the row both clicks and drags when reorder is on
    let resp = ui.interact(row, egui::Id::new(("list-row", item.path.to_string_lossy().to_string())), Sense::click_and_drag());
    let on = ctx.playing.map(|p| p == item.path.as_path()).unwrap_or(false);
    if resp.hovered() && drag.is_none() {
        painter.rect_filled(row, 6.0, theme.panel2);
    }
    // ListRow.qml:80-110: the same reorder as a card, with the mark across the row - 2px accent at the top
    // ("before") or 2px up from the bottom ("after")
    if ctx.reorder {
        if ui.ctx().input(|i| i.pointer.any_down()) {
            ui.ctx().request_repaint();
        }
        let src_row = item.path.to_string_lossy().to_string();
        let pos = ui.ctx().pointer_interact_pos().unwrap_or(row.center());
        if resp.drag_started() {
            *drag = Some((src_row.clone(), pos));
            *drop = None;
        }
        if let Some((from, at)) = &mut *drag {
            *at = pos;
            if row.contains(pos) {
                // ListRow.qml:105: over the row that was picked up there is no mark at all
                *drop = if from == &src_row { None } else { Some((src_row.clone(), pos.y > row.center().y)) };
            }
        }
        if resp.drag_stopped() {
            if let Some((from, _)) = drag.take() {
                if let Some((target, after)) = drop.take() {
                    if from != target {
                        out.move_item = Some((from, target, after));
                    }
                }
            }
            *drop = None;
        }
        if let Some((over, after)) = drop {
            if over == &src_row {
                let my = if *after { row.bottom() - 2.0 } else { row.top() };
                painter.rect_filled(Rect::from_min_size(pos2(row.left(), my), vec2(row.width(), 2.0)), 0.0, theme.accent);
            }
        }
    }
    // the row's cells: the 46x30 thumb 8 in, then the name (1fr) and the album (.7fr) 12 apart
    // (ListRow.qml: x 8 for the thumb, the name at thumb.x + 46 + 12, the album 12 after it)
    // yPlayerRTL: the row mirrors - the 46x30 thumbnail 8 in from the right, then the title and the album
    // right-aligned, with the length at the left edge
    let mut row_cells = if ctx.rtl {
        crate::ui::layout::Row::right(row.right() - 8.0, 12.0)
    } else {
        crate::ui::layout::Row::left(row.left() + 8.0, 12.0)
    };
    let thumb = if ctx.rtl { row_cells.take_right(46.0, 30.0, row.center().y) } else { row_cells.take(46.0, 30.0, row.center().y) };
    painter.rect_filled(thumb, 3.0, if item.kind == Kind::Folder { theme.panel2 } else { Color32::BLACK });
    // ListRow.qml .thumb: the picture when there is one, the icon when there is not
    let picture = item.thumb.as_deref().and_then(|path| thumbs.texture(ui, path));
    if let Some(tex) = picture {
        crate::ui::thumbs::draw(ui, &tex, thumb);
        if item.kind == Kind::Folder {
            painter.rect_filled(thumb, 3.0, Color32::from_black_alpha(120));
        }
    } else {
        let icon_name = match item.kind {
            Kind::Folder => "folder",
            Kind::Audio => "ph_audio",
            Kind::Video => "ph_video",
        };
        let icon_color = if item.kind == Kind::Folder { theme.muted } else { Color32::from_rgb(0x55, 0x55, 0x55) };
        if let Some(tex) = cache.icon(ui.ctx(), icon_name, icon_color, 20.0) {
            crate::icon::draw(&painter, tex, Rect::from_min_size(pos2(thumb.center().x - 10.0, thumb.center().y - 10.0), vec2(20.0, 20.0)));
        }
    }
    // ListRow.qml:20,46: a watched item's picture sits at 0.75 - a quarter of black on top - and its name
    // (ListRow.qml:47) is playing, then the selected colour, then Theme.dim while "Dim watched items" is on
    let src_row = item.path.to_string_lossy().to_string();
    let watched_row = ctx.watched.contains(&src_row);
    if watched_row && item.kind != Kind::Folder {
        painter.rect_filled(thumb, 3.0, Color32::from_black_alpha(64));
    }
    let title = if on {
        theme.accent
    } else if ctx.sel.contains(&src_row) {
        theme.text
    } else if watched_row && ctx.dim_watched {
        theme.dim
    } else {
        theme.text2
    };
    let name_rect = if ctx.rtl { row_cells.take_right(ctx.fr, row.height(), row.center().y) } else { row_cells.take(ctx.fr, row.height(), row.center().y) };
    t::t_elided(&painter, name_rect, if ctx.rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &item.name, 13.0, title);
    // .c-album: artist - album, from the probe's tags (ListRow.qml)
    let album_text = item.artist_album();
    if !album_text.is_empty() {
        let album_rect = if ctx.rtl { row_cells.take_right(ctx.fr * 0.7, row.height(), row.center().y) } else { row_cells.take(ctx.fr * 0.7, row.height(), row.center().y) };
        t::t_elided(&painter, album_rect, if ctx.rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &album_text, 13.0, theme.muted);
    }
    if item.kind != Kind::Folder {
        let dur = ctx.durations.get(&item.path).copied().unwrap_or(0);
        let label = if dur > 0 { crate::library::short_fmt(dur) } else { String::new() };
        let dur_w = crate::ui::layout::measure(ui, &label, 12.0);
        let dur_cell = if ctx.rtl {
            crate::ui::layout::Row::left(row.left() + 8.0, 0.0).take(dur_w, 12.0, row.center().y)
        } else {
            crate::ui::layout::Row::right(row.right() - 8.0, 0.0).take_right(dur_w, 12.0, row.center().y)
        };
        t::t(
            &painter,
            pos2(if ctx.rtl { dur_cell.left() } else { dur_cell.right() }, row.center().y),
            if ctx.rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
            &label,
            12.0,
            theme.muted,
        );
    }
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit {
        if item.kind == Kind::Folder {
            out.opened_folder = Some(item.path.clone());
        } else {
            out.clicked = Some(item.path.clone());
        }
    }
    out
}
