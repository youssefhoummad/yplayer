// WindowFrame.cpp - the window's own frame: the app draws the title bar and sends the window commands.
//
// The reference keeps a real frame and covers it (Windows), or rounds the corners with a window mask on
// Linux; here the window is frameless (with_decorations(false)) and the title bar below is the app's own,
// which is what the reference draws in both cases. There is no see-through window: the reference gave that
// up on Linux (#96), some drivers made everything transparent.
use egui::Context;

pub fn start_drag(ctx: &Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
}

pub fn minimize(ctx: &Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
}

pub fn toggle_maximize(ctx: &Context) {
    let on = maximized(ctx);
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!on));
}

pub fn toggle_fullscreen(ctx: &Context) {
    let on = fullscreen(ctx);
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
}

/// WindowFrame.cpp setFullscreen: asked for, not toggled (Main.qml showBrowser/showPlayer keep the state)
pub fn set_fullscreen(ctx: &Context, on: bool) {
    if fullscreen(ctx) != on {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }
}

pub fn close(ctx: &Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

/// Where the pointer is, in the band along the window's edge: the resize a frameless window has to do itself
/// (WindowFrame.cpp does the same on Windows, by answering WM_NCHITTEST).
pub fn edge_at(screen: egui::Rect, pointer: egui::Pos2, band: f32) -> Option<egui::viewport::ResizeDirection> {
    use egui::viewport::ResizeDirection as Dir;
    let left = pointer.x - screen.left() <= band;
    let right = screen.right() - pointer.x <= band;
    let top = pointer.y - screen.top() <= band;
    let bottom = screen.bottom() - pointer.y <= band;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(Dir::NorthWest),
        (_, true, true, _) => Some(Dir::NorthEast),
        (true, _, _, true) => Some(Dir::SouthWest),
        (_, true, _, true) => Some(Dir::SouthEast),
        (true, _, _, _) => Some(Dir::West),
        (_, true, _, _) => Some(Dir::East),
        (_, _, true, _) => Some(Dir::North),
        (_, _, _, true) => Some(Dir::South),
        _ => None,
    }
}

pub fn cursor_for(direction: egui::viewport::ResizeDirection) -> egui::CursorIcon {
    use egui::viewport::ResizeDirection as Dir;
    match direction {
        Dir::North | Dir::South => egui::CursorIcon::ResizeVertical,
        Dir::East | Dir::West => egui::CursorIcon::ResizeHorizontal,
        Dir::NorthWest | Dir::SouthEast => egui::CursorIcon::ResizeNwSe,
        Dir::NorthEast | Dir::SouthWest => egui::CursorIcon::ResizeNeSw,
    }
}

pub fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub fn fullscreen(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}
