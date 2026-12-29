//! The picture's colour work on the GPU (her finding, 2026-12-24): the same arithmetic player_view does per pixel -
//! HDR to SDR, gamma, sharpen, brightness, contrast, saturation, hue, sepia, grey and grain - as a fragment shader
//! egui's own glow backend runs. The per-pixel path stays exactly as it is and is used whenever anything here cannot
//! be had: no GL context, a shader that will not compile, or `YPLAYER_SHADER=0`. It is **off**: `"gpuFilters": true`
//! in settings.json turns it on, and there is no interface element for it. It was proven to give the same colours
//! offscreen - a flat grey frame and a real frame both come out identical, bit for bit - while a picture that is
//! drawn scaled can still differ at sharp edges, because the two paths filter and process in the opposite order. See
//! docs/differences.md for the numbers and for what turning it on trades.
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use egui::Rect;

/// Everything the shader needs that comes from the settings, in one struct so the closure can capture it cheaply.
#[derive(Clone)]
pub struct Params {
    /// 0 none, 1 pq, 2 hlg
    pub mode: i32,
    pub colour: bool,
    pub chain: bool,
    pub gamma: f32,
    pub sharpen: f32,
    pub bright: f32,
    pub contrast: f32,
    pub sat: f32,
    pub hue: f32,
    pub sepia: f32,
    pub gray: bool,
    /// videofx.frag:17 and :66 - posterize quantises the picture to five steps
    pub posterize: bool,
    /// videofx.frag:16 and :88 - negative inverts the picture
    pub negate: bool,
    pub grain: f32,
    pub time: f32,
}

const VERT: &str = r#"#version 140
in vec2 pos;              // the rectangle as a unit square: (0,0) top left, (1,1) bottom right
uniform vec4 u_rect;      // where that square is, in clip space: x0, y0 (top), x1, y1 (bottom)
out vec2 uv;
void main() {
    // the corners are the rectangle's own, not a full-screen triangle over a rounded viewport: the rasteriser then
    // samples exactly the pixels egui's own textured quad samples (the first version placed it by the viewport,
    // which is rounded to whole pixels, and the picture landed a fraction of a pixel away - her finding, 2026-12-24)
    gl_Position = vec4(mix(u_rect.x, u_rect.z, pos.x), mix(u_rect.y, u_rect.w, pos.y), 0.0, 1.0);
    // the texture's first row is the top of the picture, so v = 0 is the top: the picture is not upside down
    uv = pos;
}
"#;

const FRAG: &str = r#"#version 140
uniform sampler2D u_tex;
uniform vec2 u_size;
uniform int u_mode;      // 0 none, 1 pq, 2 hlg
uniform int u_colour;
uniform int u_chain;
uniform float u_gamma;
uniform float u_sharpen;
uniform float u_bright;
uniform float u_contrast;
uniform float u_sat;
uniform float u_hue;
uniform float u_sepia;
uniform int u_gray;
uniform int u_posterize;
uniform int u_negate;
uniform float u_grain;
uniform float u_time;
in vec2 uv;
out vec4 out_colour;

vec3 pq_to_nits(vec3 e) {
    const float M1 = 0.1593017578125;
    const float M2 = 78.84375;
    const float C1 = 0.8359375;
    const float C2 = 18.8515625;
    const float C3 = 18.6875;
    vec3 p = pow(max(e, 0.0), vec3(1.0 / M2));
    return 10000.0 * pow(max(p - C1, 0.0) / (C2 - C3 * p), vec3(1.0 / M1));
}

vec3 hlg_to_nits(vec3 e) {
    const float A = 0.17883277;
    const float B = 0.28466892;
    const float C = 0.55991073;
    vec3 lo = e * e / 3.0;
    vec3 hi = (exp((e - C) / A) + B) / 12.0;
    vec3 s = mix(lo, hi, step(0.5, e));
    float y = 0.2627 * s.r + 0.6780 * s.g + 0.0593 * s.b;
    float k = 1000.0 * pow(max(y, 1e-6), 0.2);
    return s * k;
}

vec3 to_sdr(vec3 e, int mode) {
    vec3 n = (mode == 2) ? hlg_to_nits(e) : pq_to_nits(e);
    vec3 l = n / 203.0;
    float y = 0.2627 * l.r + 0.6780 * l.g + 0.0593 * l.b;
    float w = 1000.0 / 203.0;
    float yo = y * (1.0 + y / (w * w)) / (1.0 + y);
    float k = (y > 0.0) ? yo / y : 0.0;
    l *= k;
    // BT.2020 -> BT.709, the rows of videofx.frag's mat3
    vec3 o = vec3(
        1.6605 * l.r - 0.5876 * l.g - 0.0728 * l.b,
        -0.1246 * l.r + 1.1329 * l.g - 0.0083 * l.b,
        -0.0182 * l.r - 0.1006 * l.g + 1.1187 * l.b);
    o = clamp(o, 0.0, 1.0);
    return mix(o * 12.92, 1.055 * pow(o, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), o));
}

vec3 fetch(vec2 p) {
    return texture(u_tex, p).rgb;
}

float rand(vec2 p) {
    return fract(sin(p.x * 12.9898 + p.y * 78.233) * 43758.5453);
}

void main() {
    vec3 c = fetch(uv);
    if (u_mode != 0) {
        c = to_sdr(c, u_mode);
    }
    if (u_chain == 1 && abs(u_gamma - 1.0) > 0.001) {
        c = pow(max(c, 0.0), vec3(1.0 / u_gamma));
    }
    if (u_chain == 1 && u_sharpen > 0.0) {
        vec2 px = 1.0 / u_size;
        float k = u_sharpen / 2.0;
        vec3 sum = fetch(uv + vec2(0.0, px.y)) + fetch(uv - vec2(0.0, px.y))
                 + fetch(uv + vec2(px.x, 0.0)) + fetch(uv - vec2(px.x, 0.0));
        c = clamp(c * (1.0 + 4.0 * k) - sum * k, 0.0, 1.0);
    }
    if (u_chain == 1 && u_posterize == 1) {
        // videofx.frag:66: five steps - floor(c * 5) / 4, capped at 1 - before the brightness and contrast
        c = min(floor(c * 5.0) / 4.0, vec3(1.0));
    }
    if (u_colour == 1) {
        c *= u_bright;
        c = (c - 0.5) * u_contrast + 0.5;
        if (abs(u_sat - 1.0) > 0.001) {
            float s = u_sat;
            mat3 m = mat3(
                0.213 + 0.787 * s, 0.213 - 0.213 * s, 0.213 - 0.213 * s,
                0.715 - 0.715 * s, 0.715 + 0.285 * s, 0.715 - 0.715 * s,
                0.072 - 0.072 * s, 0.072 - 0.072 * s, 0.072 + 0.928 * s);
            c = m * c;
        }
    }
    if (abs(u_hue) > 1e-4) {
        float co = cos(u_hue);
        float si = sin(u_hue);
        mat3 m = mat3(
            0.213 + co * 0.787 - si * 0.213, 0.715 - co * 0.715 - si * 0.715, 0.072 - co * 0.072 + si * 0.928,
            0.213 - co * 0.213 + si * 0.143, 0.715 + co * 0.285 + si * 0.140, 0.072 - co * 0.072 - si * 0.283,
            0.213 - co * 0.213 - si * 0.787, 0.715 - co * 0.715 + si * 0.715, 0.072 + co * 0.928 + si * 0.072);
        c = m * c;
    }
    if (u_sepia > 0.0) {
        float a = 1.0 - u_sepia;
        mat3 m = mat3(
            0.393 + 0.607 * a, 0.349 - 0.349 * a, 0.272 - 0.272 * a,
            0.769 - 0.769 * a, 0.686 + 0.314 * a, 0.534 - 0.534 * a,
            0.189 - 0.189 * a, 0.168 - 0.168 * a, 0.131 + 0.869 * a);
        c = m * c;
    }
    if (u_gray == 1) {
        float y = c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
        c = vec3(y);
    }
    if (u_negate == 1) {
        // videofx.frag:88: after the grayscale, before the film grain
        c = 1.0 - c;
    }
    if (u_grain > 0.0) {
        vec2 p = floor(uv * u_size / 2.0) + vec2(u_time * 61.0, u_time * 37.0);
        float n = rand(p);
        float k = u_grain / 10.0 * 0.35;
        vec3 o = mix(2.0 * c * n, 1.0 - 2.0 * (1.0 - c) * (1.0 - n), step(0.5, c));
        c = c + (o - c) * k;
    }
    out_colour = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#;

struct Gl {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    tex: glow::Texture,
    tex_size: (i32, i32),
    ok: bool,
}

unsafe impl Send for Gl {}

fn state() -> &'static Mutex<Option<Gl>> {
    static S: OnceLock<Mutex<Option<Gl>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

/// Whether the shader is up and drawing: its program has been built once and was not refused.
pub fn up() -> bool {
    ready().load(Ordering::Relaxed) == 1
}

/// Whether the shader path is used. `gpuFilters` in settings.json decides, and it is off unless it says otherwise -
/// she turns it on herself when she wants to try it on her own card. `YPLAYER_SHADER=1` / `=0` overrides the file,
/// which is how the two paths are compared here. It is also off once the shader has been refused (no GL context, a
/// shader that will not compile or link): the per-pixel path then runs as it always has.
pub fn wanted(setting: bool) -> bool {
    match std::env::var("YPLAYER_SHADER") {
        Ok(v) => v != "0",
        Err(_) => setting,
    }
}

/// Draws the picture with the shader inside `rect`. Returns false when the shader cannot be used, and the caller
/// then does what it has always done, per pixel.
pub fn draw(ui: &egui::Ui, rect: Rect, pixels: &[egui::Color32], w: usize, h: usize, p: Params, cpu: Vec<egui::Color32>) -> bool {
    // the caller has already asked whether the shader is wanted; here it only has to be possible
    if w == 0 || h == 0 || ready().load(Ordering::Relaxed) == 2 {
        return false;
    }
    let owned: Vec<u8> = pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
    // nothing to compare against once the per-pixel path is skipped: the comparison runs on the first frame of each
    // size, where the per-pixel result is still computed
    let cpu_for_cmp = Arc::new(Mutex::new(if cpu.is_empty() { None } else { Some(cpu) }));
    let (ww, hh) = (w as i32, h as i32);
    // captured, not read inside the callback: the closure may not hold the Ui
    let ppp = ui.ctx().pixels_per_point();
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        use glow::HasContext as _;
        let gl_ctx = painter.gl();
        let mut guard = match state().lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_none() {
            match unsafe { build(gl_ctx) } {
                Some(g) => {
                    *guard = Some(g);
                    ready().store(1, Ordering::Relaxed);
                }
                None => {
                    ready().store(2, Ordering::Relaxed);
                    return;
                }
            }
        }
        let Some(g) = guard.as_mut() else { return };
        unsafe {
            if g.tex_size != (ww, hh) {
                gl_ctx.bind_texture(glow::TEXTURE_2D, Some(g.tex));
                gl_ctx.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, ww, hh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
                gl_ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl_ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                // clamp, as egui's own textures do: the default repeats, and a repeated texture blends the picture's
                // top row with its bottom one at the edge (her finding, 2026-12-24)
                gl_ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl_ctx.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                g.tex_size = (ww, hh);
            } else {
                gl_ctx.bind_texture(glow::TEXTURE_2D, Some(g.tex));
                gl_ctx.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, ww, hh, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
            }
            // the whole framebuffer, and the rectangle placed by its exact corners: viewport_in_pixels() rounds to
            // whole pixels, and a picture placed by a rounded rectangle is a fraction of a pixel off egui's own quad
            let screen = info.screen_size_px;
            let (sw, sh) = (screen[0].max(1) as f32, screen[1].max(1) as f32);
            gl_ctx.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            let clip = [
                rect.min.x * ppp / sw * 2.0 - 1.0,
                1.0 - rect.min.y * ppp / sh * 2.0,
                rect.max.x * ppp / sw * 2.0 - 1.0,
                1.0 - rect.max.y * ppp / sh * 2.0,
            ];
            gl_ctx.use_program(Some(g.program));
            gl_ctx.bind_vertex_array(Some(g.vao));
            gl_ctx.active_texture(glow::TEXTURE0);
            gl_ctx.bind_texture(glow::TEXTURE_2D, Some(g.tex));
            let u = |n: &str| gl_ctx.get_uniform_location(g.program, n);
            gl_ctx.uniform_1_i32(u("u_tex").as_ref(), 0);
            gl_ctx.uniform_4_f32(u("u_rect").as_ref(), clip[0], clip[1], clip[2], clip[3]);
            gl_ctx.uniform_2_f32(u("u_size").as_ref(), ww as f32, hh as f32);
            gl_ctx.uniform_1_i32(u("u_mode").as_ref(), p.mode);
            gl_ctx.uniform_1_i32(u("u_colour").as_ref(), if p.colour { 1 } else { 0 });
            gl_ctx.uniform_1_i32(u("u_chain").as_ref(), if p.chain { 1 } else { 0 });
            gl_ctx.uniform_1_f32(u("u_gamma").as_ref(), p.gamma);
            gl_ctx.uniform_1_f32(u("u_sharpen").as_ref(), p.sharpen);
            gl_ctx.uniform_1_f32(u("u_bright").as_ref(), p.bright);
            gl_ctx.uniform_1_f32(u("u_contrast").as_ref(), p.contrast);
            gl_ctx.uniform_1_f32(u("u_sat").as_ref(), p.sat);
            gl_ctx.uniform_1_f32(u("u_hue").as_ref(), p.hue);
            gl_ctx.uniform_1_f32(u("u_sepia").as_ref(), p.sepia);
            gl_ctx.uniform_1_i32(u("u_gray").as_ref(), if p.gray { 1 } else { 0 });
            gl_ctx.uniform_1_i32(u("u_posterize").as_ref(), if p.posterize { 1 } else { 0 });
            gl_ctx.uniform_1_i32(u("u_negate").as_ref(), if p.negate { 1 } else { 0 });
            gl_ctx.uniform_1_f32(u("u_grain").as_ref(), p.grain);
            gl_ctx.uniform_1_f32(u("u_time").as_ref(), p.time);
            gl_ctx.draw_arrays(glow::TRIANGLES, 0, 6);
            gl_ctx.bind_vertex_array(None);
            // one comparison, on the first frame the shader draws: the same decoded picture, the same settings, the
            // shader's own output read back from an offscreen framebuffer and diffed against the per-pixel result
            // that was computed from the identical buffer in this same frame
            let pending = cpu_for_cmp.lock().ok().and_then(|mut c| c.take());
            if let Some(cpu) = pending {
                compare(gl_ctx, &owned, ww, hh, &p, &cpu, g.program, g.vao);
            }
        }
    });
    ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });
    true
}

/// Renders the picture offscreen at its own size with the shader, reads it back and diffs it against the per-pixel
/// result of the same frame. Reports max and mean per channel and how many pixels differ by more than one step.
/// Pass 0 of the upscale chain (difference #2 of 0.9.9): the picture coloured by this same program, into `dst`,
/// which is `w` by `h` and already allocated. The chain then sharpens the coloured picture, which is the reference's
/// order - `PlayerView.qml:92` colours the item and the upscale's `ShaderEffectSource` sits over it. `dst` comes out
/// with the same layout as the picture texture the chain uploads (its first row is the picture's top), so the passes
/// after it read it exactly as they read `src`. False when there is no program to draw with.
pub unsafe fn colour_into(gl: &glow::Context, p: &Params, src: glow::Texture, dst: glow::Texture, fbo: glow::Framebuffer, w: i32, h: i32) -> bool {
    use glow::HasContext as _;
    let mut guard = match state().lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    if guard.is_none() {
        match build(gl) {
            Some(g) => *guard = Some(g),
            None => return false,
        }
    }
    let Some(g) = guard.as_mut() else { return false };
    let program = g.program;
    let vao = g.vao;
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(dst), 0);
    gl.viewport(0, 0, w, h);
    gl.use_program(Some(program));
    gl.bind_vertex_array(Some(vao));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(src));
    let u = |n: &str| gl.get_uniform_location(program, n);
    gl.uniform_1_i32(u("u_tex").as_ref(), 0);
    // -1,-1 .. 1,1: the picture's own top row lands in the texture's first row, the layout the chain expects
    gl.uniform_4_f32(u("u_rect").as_ref(), -1.0, -1.0, 1.0, 1.0);
    gl.uniform_2_f32(u("u_size").as_ref(), w as f32, h as f32);
    gl.uniform_1_i32(u("u_mode").as_ref(), p.mode);
    gl.uniform_1_i32(u("u_colour").as_ref(), if p.colour { 1 } else { 0 });
    gl.uniform_1_i32(u("u_chain").as_ref(), if p.chain { 1 } else { 0 });
    gl.uniform_1_f32(u("u_gamma").as_ref(), p.gamma);
    gl.uniform_1_f32(u("u_sharpen").as_ref(), p.sharpen);
    gl.uniform_1_f32(u("u_bright").as_ref(), p.bright);
    gl.uniform_1_f32(u("u_contrast").as_ref(), p.contrast);
    gl.uniform_1_f32(u("u_sat").as_ref(), p.sat);
    gl.uniform_1_f32(u("u_hue").as_ref(), p.hue);
    gl.uniform_1_f32(u("u_sepia").as_ref(), p.sepia);
    gl.uniform_1_i32(u("u_gray").as_ref(), if p.gray { 1 } else { 0 });
    gl.uniform_1_i32(u("u_posterize").as_ref(), if p.posterize { 1 } else { 0 });
    gl.uniform_1_i32(u("u_negate").as_ref(), if p.negate { 1 } else { 0 });
    gl.uniform_1_f32(u("u_grain").as_ref(), p.grain);
    gl.uniform_1_f32(u("u_time").as_ref(), p.time);
    gl.draw_arrays(glow::TRIANGLES, 0, 6);
    true
}

unsafe fn compare(gl: &glow::Context, rgba: &[u8], w: i32, h: i32, p: &Params, cpu: &[egui::Color32], program: glow::Program, vao: glow::VertexArray) {
    use glow::HasContext as _;
    // two textures: the picture that is sampled, and a separate target that is only written. The first version
    // attached the picture's own texture to the framebuffer and sampled it in the same draw - a feedback loop GL
    // leaves undefined, which is exactly what a flat grey frame measured (her finding, 2026-12-24)
    // egui leaves its own GL state behind for its meshes: the scissor rectangle of the clip it is drawing, blending
    // and the depth test. All three are off for this render, which fills its own framebuffer from corner to corner,
    // and put back afterwards (her finding, 2026-12-24: with the scissor on, only part of the target was written)
    let (scissor, blend, depth, srgb) = (
        gl.is_enabled(glow::SCISSOR_TEST),
        gl.is_enabled(glow::BLEND),
        gl.is_enabled(glow::DEPTH_TEST),
        gl.is_enabled(glow::FRAMEBUFFER_SRGB),
    );
    gl.disable(glow::SCISSOR_TEST);
    gl.disable(glow::BLEND);
    gl.disable(glow::DEPTH_TEST);
    gl.disable(glow::FRAMEBUFFER_SRGB);
    let src = gl.create_texture().ok();
    let dst = gl.create_texture().ok();
    let fbo = gl.create_framebuffer().ok();
    let (Some(src), Some(dst), Some(fbo)) = (src, dst, fbo) else { return };
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
    gl.bind_texture(glow::TEXTURE_2D, Some(src));
    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(rgba)));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.bind_texture(glow::TEXTURE_2D, Some(dst));
    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(dst), 0);
    gl.viewport(0, 0, w, h);
    gl.use_program(Some(program));
    gl.bind_vertex_array(Some(vao));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(src));
    let u = |n: &str| gl.get_uniform_location(program, n);
    gl.uniform_1_i32(u("u_tex").as_ref(), 0);
    gl.uniform_4_f32(u("u_rect").as_ref(), -1.0, 1.0, 1.0, -1.0);
    gl.uniform_2_f32(u("u_size").as_ref(), w as f32, h as f32);
    gl.uniform_1_i32(u("u_mode").as_ref(), p.mode);
    gl.uniform_1_i32(u("u_colour").as_ref(), if p.colour { 1 } else { 0 });
    gl.uniform_1_i32(u("u_chain").as_ref(), if p.chain { 1 } else { 0 });
    gl.uniform_1_f32(u("u_gamma").as_ref(), p.gamma);
    gl.uniform_1_f32(u("u_sharpen").as_ref(), p.sharpen);
    gl.uniform_1_f32(u("u_bright").as_ref(), p.bright);
    gl.uniform_1_f32(u("u_contrast").as_ref(), p.contrast);
    gl.uniform_1_f32(u("u_sat").as_ref(), p.sat);
    gl.uniform_1_f32(u("u_hue").as_ref(), p.hue);
    gl.uniform_1_f32(u("u_sepia").as_ref(), p.sepia);
    gl.uniform_1_i32(u("u_gray").as_ref(), if p.gray { 1 } else { 0 });
    gl.uniform_1_i32(u("u_posterize").as_ref(), if p.posterize { 1 } else { 0 });
    gl.uniform_1_i32(u("u_negate").as_ref(), if p.negate { 1 } else { 0 });
    gl.uniform_1_f32(u("u_grain").as_ref(), p.grain);
    gl.uniform_1_f32(u("u_time").as_ref(), p.time);
    gl.draw_arrays(glow::TRIANGLES, 0, 6);
    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    gl.bind_vertex_array(None);
    gl.bind_texture(glow::TEXTURE_2D, None);
    gl.delete_framebuffer(fbo);
    gl.delete_texture(src);
    gl.delete_texture(dst);
    if scissor { gl.enable(glow::SCISSOR_TEST); }
    if blend { gl.enable(glow::BLEND); }
    if depth { gl.enable(glow::DEPTH_TEST); }
    if srgb { gl.enable(glow::FRAMEBUFFER_SRGB); }
    // the readback is bottom-up: row 0 of the buffer is the last row of the picture
    let (mut maxd, mut over1, mut any) = (0i32, 0usize, 0usize);
    let (mut sum, mut n) = ([0f64; 3], 0usize);
    for y in 0..h as usize {
        let row = (h as usize - 1 - y) * (w as usize) * 4;
        for x in 0..w as usize {
            let o = row + x * 4;
            let Some(c) = cpu.get(y * w as usize + x) else { continue };
            let want = [c.r() as i32, c.g() as i32, c.b() as i32];
            let mut worst = 0;
            for ch in 0..3 {
                let d = (buf[o + ch] as i32 - want[ch]).abs();
                sum[ch] += d as f64;
                if d > 0 {
                    any += 1;
                }
                if d > worst {
                    worst = d;
                }
            }
            if worst > maxd {
                maxd = worst;
            }
            if worst > 1 {
                over1 += 1;
            }
            n += 1;
        }
    }
    let mean = [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64];
    let c0 = cpu.first().map(|c| (c.r(), c.g(), c.b())).unwrap_or((0, 0, 0));
    let o0 = (h as usize - 1) * (w as usize) * 4;
    let g0 = (buf[o0], buf[o0 + 1], buf[o0 + 2]);
    crate::log::line(&format!(
        "shader compare: {w}x{h} ({n} pixels), max channel difference {maxd}, mean {:.3}/{:.3}/{:.3}, pixels differing at all: {any}, by more than one step: {over1}, first pixel per-pixel {}/{}/{} gpu {}/{}/{}",
        mean[0], mean[1], mean[2], c0.0, c0.1, c0.2, g0.0, g0.1, g0.2
    ));
    ready().store(3, Ordering::Relaxed);
}

/// 0: not tried yet, 1: the shader is up, 2: it was refused and the per-pixel path is what runs
fn ready() -> &'static AtomicU8 {
    static R: AtomicU8 = AtomicU8::new(0);
    &R
}

unsafe fn build(gl: &glow::Context) -> Option<Gl> {
    use glow::HasContext as _;
    let program = gl.create_program().ok()?;
    let mut ok = true;
    let shaders = [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, FRAG)];
    let mut compiled = Vec::new();
    for (kind, src) in shaders {
        // a GL object the driver refuses (out of memory, a lost context) is not worth a crash: the
        // per-pixel path below is the fallback this function already has
        let s = gl.create_shader(kind).ok()?;
        gl.shader_source(s, src);
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            crate::log::line(&format!("shader: {} did not compile: {}", if kind == glow::VERTEX_SHADER { "vertex" } else { "fragment" }, gl.get_shader_info_log(s)));
            ok = false;
        }
        gl.attach_shader(program, s);
        compiled.push(s);
    }
    if ok {
        gl.bind_attrib_location(program, 0, "pos");
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            crate::log::line(&format!("shader: link failed: {}", gl.get_program_info_log(program)));
            ok = false;
        }
    }
    for s in compiled {
        gl.detach_shader(program, s);
        gl.delete_shader(s);
    }
    let vao = gl.create_vertex_array().ok()?;
    let vbo = gl.create_buffer().ok()?;
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let tri: [f32; 12] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck_cast(&tri), glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
    gl.bind_vertex_array(None);
    let tex = gl.create_texture().ok()?;
    if ok {
        crate::log::line("shader: the picture's colour work runs on the GPU");
    }
    if !ok {
        return None;
    }
    Some(Gl { program, vao, vbo, tex, tex_size: (0, 0), ok })
}

fn bytemuck_cast(f: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(f.as_ptr() as *const u8, std::mem::size_of_val(f)) }
}
