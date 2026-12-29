// PlayerView.qml:42-45 and :124-146 (#81): "sharp upscaling". A picture smaller than its place on screen is scaled
// up with Catmull-Rom (shaders/upscale.frag: nine bilinear reads that each combine four texels) and then sharpened
// with RCAS, the contrast-adaptive sharpening of AMD FidelityFX Super Resolution 1 (shaders/rcas.frag, MIT, © AMD),
// at `sharpness: 0.1` stops - instead of the graphics card's soft bilinear scaling.
//
// The reference's own condition, PlayerView.qml:44-45:
//   `upscale: Store.pro && !!vf.upscale && showVideo && !on360 && video.width * Screen.devicePixelRatio >
//    ctl.player.frameSize.width * 1.05`
// so the chain only runs when the picture is being lifted by more than 5%; the port has no Pro, and 360° is not
// ported, so what is left is `vf.upscale && showVideo && width * dpr > frame * 1.05`.
//
// Two passes: the picture at its own size into a texture the size of its place on screen (upscale.frag), then that
// texture through rcas.frag to the screen. Both are drawn the way video_shader.rs draws its quad - a unit square
// placed by its exact clip-space corners - so the picture lands where egui's own textured quad would.
use egui::Rect;

const VERT: &str = r#"#version 140
in vec2 pos;
uniform vec4 u_rect;      // where the square goes, in clip space: x0, y0 (top), x1, y1 (bottom)
out vec2 uv;
void main() {
    gl_Position = vec4(mix(u_rect.x, u_rect.z, pos.x), mix(u_rect.y, u_rect.w, pos.y), 0.0, 1.0);
    uv = pos;
}
"#;

/// The same two passes, placed by four corners instead of a rectangle: the vertex carries its own place and its own
/// texture coordinate, so the picture can be turned, zoomed and mirrored and still be the sharpened one.
const VERT_QUAD: &str = r#"#version 140
in vec2 pos;              // clip space, given per corner
in vec2 auv;              // the picture's own coordinate at that corner
out vec2 uv;
void main() {
    uv = auv;
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

/// The last step: the sharpened picture, read back where its corners put it.
const SHOW_FRAG: &str = r#"#version 140
uniform sampler2D u_tex;
in vec2 uv;
out vec4 out_colour;
void main() {
    out_colour = texture(u_tex, uv);
}
"#;

/// shaders/upscale.frag, line for line: the Catmull-Rom weights in two dimensions, nine reads of the source.
const UPSCALE_FRAG: &str = r#"#version 140
uniform sampler2D u_tex;
uniform vec2 u_src;       // the picture in pixels
in vec2 uv;
out vec4 out_colour;
void main() {
    vec2 p = uv * u_src;
    vec2 t1 = floor(p - 0.5) + 0.5;
    vec2 f = p - t1;
    vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    vec2 w3 = f * f * (-0.5 + 0.5 * f);
    vec2 w12 = w1 + w2;
    vec2 t0 = (t1 - 1.0) / u_src;
    vec2 t3 = (t1 + 2.0) / u_src;
    vec2 t12 = (t1 + w2 / w12) / u_src;
    vec3 c = texture(u_tex, vec2(t0.x, t0.y)).rgb * w0.x * w0.y
           + texture(u_tex, vec2(t12.x, t0.y)).rgb * w12.x * w0.y
           + texture(u_tex, vec2(t3.x, t0.y)).rgb * w3.x * w0.y
           + texture(u_tex, vec2(t0.x, t12.y)).rgb * w0.x * w12.y
           + texture(u_tex, vec2(t12.x, t12.y)).rgb * w12.x * w12.y
           + texture(u_tex, vec2(t3.x, t12.y)).rgb * w3.x * w12.y
           + texture(u_tex, vec2(t0.x, t3.y)).rgb * w0.x * w3.y
           + texture(u_tex, vec2(t12.x, t3.y)).rgb * w12.x * w3.y
           + texture(u_tex, vec2(t3.x, t3.y)).rgb * w3.x * w3.y;
    out_colour = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#;

/// shaders/rcas.frag, line for line: each pixel sharpened as far as its four neighbours allow without clipping, so
/// edges get crisp without halos or noise.
const RCAS_FRAG: &str = r#"#version 140
uniform sampler2D u_tex;
uniform vec2 u_texel;     // one pixel of the upscaled picture
uniform float u_sharpness;// in stops: 0 = the most, 2 = a quarter
in vec2 uv;
out vec4 out_colour;
void main() {
    vec3 b = texture(u_tex, uv + vec2(0.0, -u_texel.y)).rgb;
    vec3 d = texture(u_tex, uv + vec2(-u_texel.x, 0.0)).rgb;
    vec3 e = texture(u_tex, uv).rgb;
    vec3 f = texture(u_tex, uv + vec2(u_texel.x, 0.0)).rgb;
    vec3 h = texture(u_tex, uv + vec2(0.0, u_texel.y)).rgb;
    vec3 mn4 = min(min(b, d), min(f, h));
    vec3 mx4 = max(max(b, d), max(f, h));
    vec3 hit_min = mn4 / (4.0 * mx4 + 1e-5);
    vec3 hit_max = (1.0 - mx4) / (4.0 * mn4 - 4.0 - 1e-5);
    vec3 lobe_rgb = max(-hit_min, hit_max);
    float lobe = max(-0.1875, min(max(lobe_rgb.r, max(lobe_rgb.g, lobe_rgb.b)), 0.0)) * exp2(-u_sharpness);
    vec3 c = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
    out_colour = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#;

/// PlayerView.qml:141 `readonly property real sharpness: 0.1   // (stops below the strongest)`
const SHARPNESS: f32 = 0.1;

struct Gl {
    up: glow::Program,
    rc: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    src: glow::Texture,
    src_size: (i32, i32),
    mid: glow::Texture,
    fbo: glow::Framebuffer,
    mid_size: (i32, i32),
    // the same chain, placed by four corners: the sharpened picture goes into `mid2` and is read back where the
    // corners put it (rotation, zoom and mirror, PlayerView.qml:71-78)
    mid2: glow::Texture,
    fbo2: glow::Framebuffer,
    show: glow::Program,
    quad_vao: glow::VertexArray,
    quad_vbo: glow::Buffer,
    mid2_size: (i32, i32),
    /// the picture after the colour filters, at its own size: pass 0's target when `gpuFilters` is on, and what
    /// pass 1 reads instead of `src` (difference #2 of 0.9.9 - the reference colours the picture and sharpens the
    /// coloured one)
    filt: glow::Texture,
    filt_size: (i32, i32),
}

unsafe impl Send for Gl {}

fn state() -> &'static std::sync::Mutex<Option<Gl>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Option<Gl>>> = std::sync::OnceLock::new();
    S.get_or_init(|| std::sync::Mutex::new(None))
}

fn bytemuck_cast(f: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(f.as_ptr() as *const u8, std::mem::size_of_val(f)) }
}

unsafe fn program(gl: &glow::Context, frag: &str) -> Option<glow::Program> {
    use glow::HasContext as _;
    let p = gl.create_program().ok()?;
    let mut ok = true;
    let mut compiled = Vec::new();
    for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, frag)] {
        let s = gl.create_shader(kind).ok()?;
        gl.shader_source(s, src);
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            crate::log::line(&format!("upscale: a shader did not compile: {}", gl.get_shader_info_log(s)));
            ok = false;
        }
        gl.attach_shader(p, s);
        compiled.push(s);
    }
    if ok {
        gl.bind_attrib_location(p, 0, "pos");
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            crate::log::line(&format!("upscale: link failed: {}", gl.get_program_info_log(p)));
            ok = false;
        }
    }
    for s in compiled {
        gl.detach_shader(p, s);
        gl.delete_shader(s);
    }
    if ok {
        Some(p)
    } else {
        None
    }
}

/// A program whose vertex shader carries two attributes: the corner's place and its texture coordinate.
unsafe fn program2(gl: &glow::Context, vert: &str, frag: &str) -> Option<glow::Program> {
    use glow::HasContext as _;
    let p = gl.create_program().ok()?;
    let mut ok = true;
    let mut compiled = Vec::new();
    for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
        let sh = gl.create_shader(kind).ok()?;
        gl.shader_source(sh, src);
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            crate::log::line(&format!("upscale: a shader did not compile: {}", gl.get_shader_info_log(sh)));
            ok = false;
        }
        gl.attach_shader(p, sh);
        compiled.push(sh);
    }
    if ok {
        gl.bind_attrib_location(p, 0, "pos");
        gl.bind_attrib_location(p, 1, "auv");
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            crate::log::line(&format!("upscale: link failed: {}", gl.get_program_info_log(p)));
            ok = false;
        }
    }
    for sh in compiled {
        gl.detach_shader(p, sh);
        gl.delete_shader(sh);
    }
    if ok { Some(p) } else { None }
}

unsafe fn build(gl: &glow::Context) -> Option<Gl> {
    use glow::HasContext as _;
    let up = program(gl, UPSCALE_FRAG)?;
    let rc = program(gl, RCAS_FRAG)?;
    let vao = gl.create_vertex_array().ok()?;
    let vbo = gl.create_buffer().ok()?;
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let tri: [f32; 12] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck_cast(&tri), glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
    gl.bind_vertex_array(None);
    let src = gl.create_texture().ok()?;
    let mid = gl.create_texture().ok()?;
    let fbo = gl.create_framebuffer().ok()?;
    crate::log::line("upscale: sharp upscaling runs on the GPU (Catmull-Rom, then RCAS at 0.1)");
    let mid2 = gl.create_texture().ok()?;
    let fbo2 = gl.create_framebuffer().ok()?;
    let show = program2(gl, VERT_QUAD, SHOW_FRAG)?;
    let filt = gl.create_texture().ok()?;
    let quad_vao = gl.create_vertex_array().ok()?;
    let quad_vbo = gl.create_buffer().ok()?;
    gl.bind_vertex_array(Some(quad_vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad_vbo));
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
    gl.bind_vertex_array(None);
    Some(Gl { up, rc, vao, vbo, src, src_size: (0, 0), mid, fbo, mid_size: (0, 0), mid2, fbo2, show, quad_vao, quad_vbo, mid2_size: (0, 0), filt, filt_size: (0, 0) })
}

/// PlayerView.qml:44-45: whether the picture is being lifted by more than 5% - `video.width * devicePixelRatio >
/// frameSize.width * 1.05`. `shown_w` is the picture's place on screen in points.
pub fn wanted(setting: bool, shown_w: f32, ppp: f32, frame_w: usize) -> bool {
    setting && shown_w * ppp > frame_w as f32 * 1.05
}

/// Draws the picture at `rect` through the two passes. Returns true when it drew, so the caller leaves egui's own
/// textured quad out; false when the chain could not be built, and the caller draws the picture as it always has.
pub fn draw(ui: &egui::Ui, rect: Rect, pixels: &[egui::Color32], w: usize, h: usize, colour: Option<crate::ui::video_shader::Params>) -> bool {
    if pixels.len() < w * h {
        return false;
    }
    let owned: Vec<u8> = pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
    let (ww, hh) = (w as i32, h as i32);
    let ppp = ui.ctx().pixels_per_point();
    let dw = ((rect.width() * ppp).round() as i32).max(1);
    let dh = ((rect.height() * ppp).round() as i32).max(1);
    static LAST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
    if LAST.swap(dw, std::sync::atomic::Ordering::Relaxed) != dw {
        crate::log::line(&format!("upscale: drawing {ww}x{hh} into {dw}x{dh} (Catmull-Rom then RCAS at {SHARPNESS})"));
    }
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        use glow::HasContext as _;
        let gl = painter.gl();
        let mut guard = match state().lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_none() {
            match unsafe { build(gl) } {
                Some(g) => *guard = Some(g),
                None => {
                    crate::log::line("upscale: the chain was refused by the driver; the picture is drawn as before");
                    return;
                }
            }
        }
        let Some(g) = guard.as_mut() else { return };
        unsafe {
            // the picture at its own size: bilinear, clamped, its first row at the top
            gl.bind_texture(glow::TEXTURE_2D, Some(g.src));
            if g.src_size != (ww, hh) {
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, ww, hh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
                g.src_size = (ww, hh);
            } else {
                gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, ww, hh, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            // the upscaled picture, at the size of its place on screen
            gl.bind_texture(glow::TEXTURE_2D, Some(g.mid));
            if g.mid_size != (dw, dh) {
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, dw, dh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                g.mid_size = (dw, dh);
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.mid), 0);
            // the states the video shader also puts back: egui sets them, and a pass of our own must not leave them
            // changed for the rest of the frame
            let (scissor, blend, depth) = (gl.is_enabled(glow::SCISSOR_TEST), gl.is_enabled(glow::BLEND), gl.is_enabled(glow::DEPTH_TEST));
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(Some(g.vao));
            // pass 0: the colour filters on the picture, at its own size, into `filt` - the reference's order
            // (difference #2): the filters colour the picture and the chain sharpens the coloured one, instead of
            // `gpuFilters` and the sharp upscaling excluding each other (measured: without this pass the upright
            // picture lost its filters as soon as the chain drew - 0.9.47's sepia frame came back grey)
            let mut chain_src = g.src;
            if let Some(p) = colour.as_ref() {
                gl.bind_texture(glow::TEXTURE_2D, Some(g.filt));
                if g.filt_size != (ww, hh) {
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, ww, hh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                    g.filt_size = (ww, hh);
                }
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                if crate::ui::video_shader::colour_into(gl, p, g.src, g.filt, g.fbo, ww, hh) {
                    chain_src = g.filt;
                }
            }
            // pass 1: the whole target, Catmull-Rom from the picture at its own size (or from the coloured copy)
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.mid), 0);
            gl.viewport(0, 0, dw, dh);
            gl.use_program(Some(g.up));
            let u = |n: &str| gl.get_uniform_location(g.up, n);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(chain_src));
            gl.uniform_1_i32(u("u_tex").as_ref(), 0);
            // the FBO's first row is its bottom: the picture's own top row has to land there, so the first pass
            // draws it the other way up and the second pass reads it back the right way round (measured: with the
            // same orientation in both passes the picture came out upside down)
            gl.uniform_4_f32(u("u_rect").as_ref(), -1.0, -1.0, 1.0, 1.0);
            gl.uniform_2_f32(u("u_src").as_ref(), w as f32, h as f32);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            // pass 2: RCAS over it, into the same place egui's own quad would have taken
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let screen = info.screen_size_px;
            let (sw, sh) = (screen[0].max(1) as f32, screen[1].max(1) as f32);
            gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            gl.use_program(Some(g.rc));
            let u = |n: &str| gl.get_uniform_location(g.rc, n);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.mid));
            gl.uniform_1_i32(u("u_tex").as_ref(), 0);
            gl.uniform_4_f32(
                u("u_rect").as_ref(),
                rect.min.x * ppp / sw * 2.0 - 1.0,
                1.0 - rect.min.y * ppp / sh * 2.0,
                rect.max.x * ppp / sw * 2.0 - 1.0,
                1.0 - rect.max.y * ppp / sh * 2.0,
            );
            gl.uniform_2_f32(u("u_texel").as_ref(), 1.0 / dw as f32, 1.0 / dh as f32);
            gl.uniform_1_f32(u("u_sharpness").as_ref(), SHARPNESS);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            if scissor {
                gl.enable(glow::SCISSOR_TEST);
            }
            if blend {
                gl.enable(glow::BLEND);
            }
            if depth {
                gl.enable(glow::DEPTH_TEST);
            }
        }
    });
    ui.painter().add(egui::PaintCallback { rect, callback: std::sync::Arc::new(cb) });
    true
}

/// The same chain for a picture that is not an upright rectangle: `corners` are its four places on screen in the
/// order PlayerView.qml's box gives them (left top, right top, right bottom, left bottom), already turned, zoomed and
/// mirrored about the box's centre. The picture is upscaled into the box that holds those corners and read back
/// through them, so the sharpened picture follows the transform instead of standing down (difference #1 of 0.9.9).
pub fn draw_quad(ui: &egui::Ui, corners: [egui::Pos2; 4], pixels: &[egui::Color32], w: usize, h: usize, colour: Option<crate::ui::video_shader::Params>) -> bool {
    if pixels.len() < w * h {
        return false;
    }
    let xs = corners.iter().map(|p| p.x);
    let ys = corners.iter().map(|p| p.y);
    let bbox = egui::Rect::from_min_max(
        egui::pos2(xs.clone().fold(f32::INFINITY, f32::min), ys.clone().fold(f32::INFINITY, f32::min)),
        egui::pos2(xs.fold(f32::NEG_INFINITY, f32::max), ys.fold(f32::NEG_INFINITY, f32::max)),
    );
    if !bbox.is_positive() {
        return false;
    }
    let owned: Vec<u8> = pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
    let (ww, hh) = (w as i32, h as i32);
    let ppp = ui.ctx().pixels_per_point();
    let dw = ((bbox.width() * ppp).round() as i32).max(1);
    let dh = ((bbox.height() * ppp).round() as i32).max(1);
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        use glow::HasContext as _;
        let gl = painter.gl();
        let mut guard = match state().lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_none() {
            match unsafe { build(gl) } {
                Some(g) => *guard = Some(g),
                None => return,
            }
        }
        let Some(g) = guard.as_mut() else { return };
        let screen = info.screen_size_px;
        let (sw, sh) = (screen[0].max(1) as f32, screen[1].max(1) as f32);
        unsafe {
            // the picture at its own size
            gl.bind_texture(glow::TEXTURE_2D, Some(g.src));
            if g.src_size != (ww, hh) {
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, ww, hh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
                g.src_size = (ww, hh);
            } else {
                gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, ww, hh, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&owned)));
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            // pass 0: the colour filters on the picture, at its own size, into `filt` - the reference's order, the
            // filters before the sharpening (difference #2)
            let mut chain_src = g.src;
            if let Some(p) = colour.as_ref() {
                gl.bind_texture(glow::TEXTURE_2D, Some(g.filt));
                if g.filt_size != (ww, hh) {
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, ww, hh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                    g.filt_size = (ww, hh);
                }
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                if crate::ui::video_shader::colour_into(gl, p, g.src, g.filt, g.fbo, ww, hh) {
                    chain_src = g.filt;
                }
            }
            for (t, size) in [(g.mid, &mut g.mid_size), (g.mid2, &mut g.mid2_size)] {
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                if *size != (dw, dh) {
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, dw, dh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                    *size = (dw, dh);
                }
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            let (scissor, blend, depth, cull) = (
                gl.is_enabled(glow::SCISSOR_TEST),
                gl.is_enabled(glow::BLEND),
                gl.is_enabled(glow::DEPTH_TEST),
                gl.is_enabled(glow::CULL_FACE),
            );
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            // pass 1: Catmull-Rom into mid
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.mid), 0);
            gl.viewport(0, 0, dw, dh);
            gl.bind_vertex_array(Some(g.vao));
            gl.use_program(Some(g.up));
            let u = |n: &str| gl.get_uniform_location(g.up, n);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(chain_src));
            gl.uniform_1_i32(u("u_tex").as_ref(), 0);
            gl.uniform_4_f32(u("u_rect").as_ref(), -1.0, -1.0, 1.0, 1.0);
            gl.uniform_2_f32(u("u_src").as_ref(), w as f32, h as f32);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            // pass 2: RCAS into mid2, the same box
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo2));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.mid2), 0);
            gl.viewport(0, 0, dw, dh);
            gl.use_program(Some(g.rc));
            let u = |n: &str| gl.get_uniform_location(g.rc, n);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.mid));
            gl.uniform_1_i32(u("u_tex").as_ref(), 0);
            gl.uniform_4_f32(u("u_rect").as_ref(), -1.0, -1.0, 1.0, 1.0);
            gl.uniform_2_f32(u("u_texel").as_ref(), 1.0 / dw as f32, 1.0 / dh as f32);
            gl.uniform_1_f32(u("u_sharpness").as_ref(), SHARPNESS);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            // pass 3: the sharpened picture, read back through the four corners
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            let ndc = |p: egui::Pos2| [p.x * ppp / sw * 2.0 - 1.0, 1.0 - p.y * ppp / sh * 2.0];
            let (a, b, c, d) = (ndc(corners[0]), ndc(corners[1]), ndc(corners[2]), ndc(corners[3]));
            let verts: [f32; 24] = [
                a[0], a[1], 0.0, 0.0, b[0], b[1], 1.0, 0.0, c[0], c[1], 1.0, 1.0,
                a[0], a[1], 0.0, 0.0, c[0], c[1], 1.0, 1.0, d[0], d[1], 0.0, 1.0,
            ];
            // a turned box gives its corners either way round: which face is "front" follows the rotation, so the
            // pass draws both (measured: with culling on the sharpened picture disappeared once it was turned)
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(Some(g.quad_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(g.quad_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck_cast(&verts), glow::DYNAMIC_DRAW);
            gl.use_program(Some(g.show));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.mid2));
            if let Some(loc) = gl.get_uniform_location(g.show, "u_tex") {
                gl.uniform_1_i32(Some(&loc), 0);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            if scissor { gl.enable(glow::SCISSOR_TEST); }
            if blend { gl.enable(glow::BLEND); }
            if depth { gl.enable(glow::DEPTH_TEST); }
            if cull { gl.enable(glow::CULL_FACE); }
        }
    });
    ui.painter().add(egui::PaintCallback { rect: bbox, callback: std::sync::Arc::new(cb) });
    true
}
