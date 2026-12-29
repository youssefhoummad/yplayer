// ChannelsView.qml:154-165: a channel's `tvg-logo` picture. The reference hands the URL to QML's Image, which fetches
// and caches it off the interface thread and asks for it at 280x160 (sourceSize) with PreserveAspectFit. This port
// does the same: a small worker per address fetches it once, scales it to fit inside 280x160, and the tile draws the
// texture while it is ready. A logo that cannot be fetched stays absent, and the tile keeps its initials.
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use egui::{Color32, ColorImage, TextureHandle};

enum Item {
    Pending,
    Ready(TextureHandle),
    Failed,
}

/// Her findings, 2026-12-23: one thread per logo and a picture map that was never emptied, so a large channel list
/// could hold hundreds of megabytes for as long as the program ran. The map now keeps the most recent LOGO_CAP
/// pictures (a screenful of tiles is a few dozen, so this is generous) and the oldest is dropped when it is passed;
/// at most LOGO_FETCH of the fetches run at once, and a tile whose turn has not come keeps its initials for another
/// frame instead of starting a thread of its own.
const LOGO_CAP: usize = 512;
const LOGO_FETCH: usize = 6;

struct Map {
    items: HashMap<String, Item>,
    order: VecDeque<String>,
}

fn state() -> &'static Mutex<Map> {
    static S: OnceLock<Mutex<Map>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Map { items: HashMap::new(), order: VecDeque::new() }))
}

fn active() -> &'static AtomicUsize {
    static A: AtomicUsize = AtomicUsize::new(0);
    &A
}

/// The picture for `url`, or None while it is being fetched or when it cannot be had.
pub fn get(ctx: &egui::Context, url: &str) -> Option<TextureHandle> {
    let mut map = state().lock().unwrap_or_else(|e| e.into_inner());
    match map.items.get(url) {
        Some(Item::Ready(t)) => return Some(t.clone()),
        Some(_) => return None,
        None => {}
    }
    // every fetch in flight already: this tile keeps its initials this frame and asks again on the next one
    if active().load(Ordering::Relaxed) >= LOGO_FETCH {
        return None;
    }
    map.items.insert(url.to_string(), Item::Pending);
    map.order.push_back(url.to_string());
    while map.order.len() > LOGO_CAP {
        if let Some(old) = map.order.pop_front() {
            map.items.remove(&old);
        }
    }
    drop(map);
    let url = url.to_string();
    let ctx = ctx.clone();
    active().fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let item = match load(&url) {
            Some(img) => Item::Ready(ctx.load_texture(&url, img, egui::TextureOptions::LINEAR)),
            None => Item::Failed,
        };
        if let Ok(mut map) = state().lock() {
            // the entry may have been evicted while the fetch ran: put it back only if its key is still ours
            if map.items.contains_key(&url) {
                map.items.insert(url, item);
            }
        }
        active().fetch_sub(1, Ordering::Relaxed);
        ctx.request_repaint();
    });
    None
}

/// the address read once, then decoded and scaled to fit inside 280x160 (Qt's sourceSize)
fn load(url: &str) -> Option<ColorImage> {
    // Only http and https. A logo address comes with a channel list we did not write, so anything that would turn
    // into a local or network file read on Windows - file://, a UNC path like \\server\x, a bare path - is refused
    // before it reaches the filesystem (her finding 3, 2026-12-23). The channel list is already gated by is_web in
    // channels.rs; this is the second line, at the point the path would be used.
    let bytes = if url.starts_with("http://") || url.starts_with("https://") {
        let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(20)).build();
        let resp = agent.get(url).set("User-Agent", "VLC/3.0.24 LibVLC/3.0.24").call().ok()?;
        let mut buf: Vec<u8> = Vec::new();
        use std::io::Read;
        resp.into_reader().take(8 << 20).read_to_end(&mut buf).ok()?;
        buf
    } else {
        return None;
    };
    let img = image::load_from_memory(&bytes).ok()?;
    let img = img.thumbnail(280, 160);
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw()))
}

/// the tile's middle grey, the one the reference uses under a logo ("logos are made for light and for dark
/// backgrounds", ChannelsView.qml:155)
pub const TILE_WITH_LOGO: Color32 = Color32::from_rgb(0x5b, 0x60, 0x69);
