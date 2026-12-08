//! Batched 2D renderer on OpenGL ES 2.0: gradient/rounded-rectangle quads (signed
//! distance field in the fragment shader) and text from a built-in alpha font atlas.
//! Everything is one program, one texture and one draw call per frame.
//!
//! Layout space is fixed at 1920x1080; the GL viewport is whatever the window really is,
//! so the UI scales to any resolution.

use std::ffi::CString;
use std::os::raw::c_char;

use super::font_metrics as fm;
use super::gl::*;

pub const LOGICAL_W: f32 = 1920.0;
pub const LOGICAL_H: f32 = 1080.0;

static ATLAS: &[u8] = include_bytes!("../../assets/font/ui_atlas.a8");

const FLOATS_PER_VERTEX: usize = 12; // pos2 uv2 color4 shape4

const VERTEX_SRC: &str = "\
attribute vec2 a_pos;
attribute vec2 a_uv;
attribute vec4 a_col;
attribute vec4 a_shape;
uniform vec2 u_screen;
varying vec2 v_uv;
varying vec4 v_col;
varying vec4 v_shape;
void main() {
    vec2 p = a_pos / u_screen * 2.0 - 1.0;
    gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
    v_uv = a_uv;
    v_col = a_col;
    v_shape = a_shape;
}
";

const FRAGMENT_SRC: &str = "\
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 v_uv;
varying vec4 v_col;
varying vec4 v_shape;
uniform sampler2D u_tex;
void main() {
    if (v_shape.w < 0.5) {
        float a = texture2D(u_tex, v_uv).a;
        gl_FragColor = vec4(v_col.rgb, v_col.a * a);
    } else {
        vec2 q = abs(v_uv) - (v_shape.xy - vec2(v_shape.z));
        float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - v_shape.z;
        float a = clamp(0.5 - d, 0.0, 1.0);
        gl_FragColor = vec4(v_col.rgb, v_col.a * a);
    }
}
";

pub type Color = [f32; 4];

/// `0xRRGGBB` + alpha to a colour.
pub fn rgb(hex: u32, a: f32) -> Color {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
        a,
    ]
}

fn glyph_index(ch: char) -> usize {
    let c = ch as u32;
    if c >= fm::FIRST as u32 && c <= fm::LAST as u32 {
        (c - fm::FIRST as u32) as usize
    } else {
        ('?' as u32 - fm::FIRST as u32) as usize
    }
}

fn advance_px(ch: char, bold: bool) -> f32 {
    let i = glyph_index(ch);
    if bold {
        fm::ADV_BOLD[i] as f32
    } else {
        fm::ADV_REGULAR[i] as f32
    }
}

/// Width of `s` in layout pixels at font size `size`.
pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    let scale = size / fm::FONT_SIZE as f32;
    s.chars().map(|c| advance_px(c, bold)).sum::<f32>() * scale
}

/// Shortens `s` with "..." so that it fits in `max_w` layout pixels.
pub fn fit(s: &str, size: f32, bold: bool, max_w: f32) -> String {
    if text_width(s, size, bold) <= max_w {
        return s.to_string();
    }
    let dots = text_width("...", size, bold);
    let mut out = String::new();
    let mut w = 0.0;
    for ch in s.chars() {
        let cw = text_width(&ch.to_string(), size, bold);
        if w + cw + dots > max_w {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push_str("...");
    out
}

pub struct Renderer {
    gl: Gl,
    program: u32,
    loc_screen: i32,
    loc_tex: i32,
    texture: u32,
    verts: Vec<f32>,
    viewport: (i32, i32),
}

impl Renderer {
    /// Compiles the shaders and uploads the font atlas. A GL context must be current.
    pub fn new(gl: Gl) -> Result<Renderer, String> {
        if ATLAS.len() != fm::ATLAS_W * fm::ATLAS_H {
            return Err(format!(
                "font atlas has {} bytes, expected {}",
                ATLAS.len(),
                fm::ATLAS_W * fm::ATLAS_H
            ));
        }
        let program = build_program(&gl)?;
        let loc_screen = uniform(&gl, program, "u_screen")?;
        let loc_tex = uniform(&gl, program, "u_tex")?;
        let mut texture = 0u32;
        // SAFETY: context is current; ATLAS holds ATLAS_W*ATLAS_H bytes (checked above).
        unsafe {
            (gl.gen_textures)(1, &mut texture);
            (gl.active_texture)(GL_TEXTURE0);
            (gl.bind_texture)(GL_TEXTURE_2D, texture);
            (gl.pixel_storei)(GL_UNPACK_ALIGNMENT, 1);
            (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            (gl.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            (gl.tex_image_2d)(
                GL_TEXTURE_2D,
                0,
                GL_ALPHA as i32,
                fm::ATLAS_W as i32,
                fm::ATLAS_H as i32,
                0,
                GL_ALPHA,
                GL_UNSIGNED_BYTE,
                ATLAS.as_ptr() as *const std::os::raw::c_void,
            );
        }
        let err = gl.error();
        if err != 0 {
            return Err(format!("GL error 0x{:x} while uploading the font atlas", err));
        }
        Ok(Renderer { gl, program, loc_screen, loc_tex, texture, verts: Vec::with_capacity(1 << 16), viewport: (0, 0) })
    }

    pub fn gl(&self) -> &Gl {
        &self.gl
    }

    /// Starts a frame: viewport, opaque clear, empty batch.
    pub fn begin(&mut self, width: i32, height: i32) {
        self.viewport = (width.max(1), height.max(1));
        self.verts.clear();
        // SAFETY: context is current.
        unsafe {
            (self.gl.viewport)(0, 0, self.viewport.0, self.viewport.1);
            (self.gl.clear_color)(0.055, 0.066, 0.086, 1.0);
            (self.gl.clear)(GL_COLOR_BUFFER_BIT);
        }
    }

    /// Draws the batch. The caller swaps buffers afterwards.
    pub fn end(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        let stride = (FLOATS_PER_VERTEX * 4) as i32;
        let base = self.verts.as_ptr();
        // SAFETY: `verts` outlives the draw call; offsets match the vertex layout above.
        unsafe {
            (self.gl.enable)(GL_BLEND);
            // Keep destination alpha at 1 over an opaque background (matters for alpha EGL configs).
            (self.gl.blend_func_separate)(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
            (self.gl.use_program)(self.program);
            (self.gl.uniform2f)(self.loc_screen, LOGICAL_W, LOGICAL_H);
            (self.gl.active_texture)(GL_TEXTURE0);
            (self.gl.bind_texture)(GL_TEXTURE_2D, self.texture);
            (self.gl.uniform1i)(self.loc_tex, 0);
            for (loc, n, off) in [(0u32, 2i32, 0usize), (1, 2, 2), (2, 4, 4), (3, 4, 8)] {
                (self.gl.enable_vertex_attrib_array)(loc);
                (self.gl.vertex_attrib_pointer)(loc, n, GL_FLOAT, 0, stride, base.add(off) as *const std::os::raw::c_void);
            }
            (self.gl.draw_arrays)(GL_TRIANGLES, 0, (self.verts.len() / FLOATS_PER_VERTEX) as i32);
        }
    }

    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], top: Color, bottom: Color, shape: [f32; 4], local: bool) {
        // uv = [u0, v0, u1, v1]; for shape quads `local` replaces it by centred pixel coordinates.
        let (u0, v0, u1, v1) = if local {
            (-w / 2.0, -h / 2.0, w / 2.0, h / 2.0)
        } else {
            (uv[0], uv[1], uv[2], uv[3])
        };
        let corners = [
            (x, y, u0, v0, top),
            (x + w, y, u1, v0, top),
            (x, y + h, u0, v1, bottom),
            (x + w, y, u1, v0, top),
            (x + w, y + h, u1, v1, bottom),
            (x, y + h, u0, v1, bottom),
        ];
        for (px, py, u, v, c) in corners {
            self.verts.extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3], shape[0], shape[1], shape[2], shape[3]]);
        }
    }

    /// Rounded rectangle (radius 0 = sharp).
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        self.quad(x, y, w, h, [0.0; 4], color, color, [w / 2.0, h / 2.0, r, 1.0], true);
    }

    /// Vertical gradient rectangle.
    pub fn gradient(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, top: Color, bottom: Color) {
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        self.quad(x, y, w, h, [0.0; 4], top, bottom, [w / 2.0, h / 2.0, r, 1.0], true);
    }

    /// Draws `s` with its top-left at (x, y); returns the width drawn.
    pub fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, color: Color, s: &str) -> f32 {
        let scale = size / fm::FONT_SIZE as f32;
        let style_row0 = if bold { fm::ROWS_PER_STYLE } else { 0 };
        let top_offset = (fm::BASELINE as f32 - 0.93 * fm::FONT_SIZE as f32) * scale;
        let mut pen = x;
        for ch in s.chars() {
            let i = glyph_index(ch);
            if ch != ' ' {
                let col = i % fm::COLS;
                let row = style_row0 + i / fm::COLS;
                let u0 = (col * fm::CELL_W) as f32 / fm::ATLAS_W as f32;
                let v0 = (row * fm::CELL_H) as f32 / fm::ATLAS_H as f32;
                let u1 = ((col + 1) * fm::CELL_W) as f32 / fm::ATLAS_W as f32;
                let v1 = ((row + 1) * fm::CELL_H) as f32 / fm::ATLAS_H as f32;
                let gx = pen - fm::PAD as f32 * scale;
                let gy = y - top_offset;
                self.quad(
                    gx,
                    gy,
                    fm::CELL_W as f32 * scale,
                    fm::CELL_H as f32 * scale,
                    [u0, v0, u1, v1],
                    color,
                    color,
                    [0.0, 0.0, 0.0, 0.0],
                    false,
                );
            }
            pen += advance_px(ch, bold) * scale;
        }
        pen - x
    }
}

fn uniform(gl: &Gl, program: u32, name: &str) -> Result<i32, String> {
    let c = CString::new(name).map_err(|_| "bad uniform name".to_string())?;
    // SAFETY: valid program and C string.
    let loc = unsafe { (gl.get_uniform_location)(program, c.as_ptr()) };
    if loc < 0 {
        Err(format!("uniform {} not found in the shader program", name))
    } else {
        Ok(loc)
    }
}

fn compile(gl: &Gl, kind: u32, src: &str) -> Result<u32, String> {
    // SAFETY: context is current; the source pointer/length pair is valid for the call.
    unsafe {
        let sh = (gl.create_shader)(kind);
        if sh == 0 {
            return Err("glCreateShader returned 0".to_string());
        }
        let ptr = src.as_ptr() as *const c_char;
        let len = src.len() as i32;
        (gl.shader_source)(sh, 1, &ptr, &len);
        (gl.compile_shader)(sh);
        let mut ok = 0i32;
        (gl.get_shaderiv)(sh, GL_COMPILE_STATUS, &mut ok);
        if ok == 0 {
            let mut buf = vec![0u8; 2048];
            let mut n = 0i32;
            (gl.get_shader_info_log)(sh, buf.len() as i32, &mut n, buf.as_mut_ptr() as *mut c_char);
            buf.truncate(n.max(0) as usize);
            return Err(format!(
                "{} shader compile failed: {}",
                if kind == GL_VERTEX_SHADER { "vertex" } else { "fragment" },
                String::from_utf8_lossy(&buf)
            ));
        }
        Ok(sh)
    }
}

fn build_program(gl: &Gl) -> Result<u32, String> {
    let vs = compile(gl, GL_VERTEX_SHADER, VERTEX_SRC)?;
    let fs = compile(gl, GL_FRAGMENT_SHADER, FRAGMENT_SRC)?;
    // SAFETY: context is current; all handles were just created.
    unsafe {
        let p = (gl.create_program)();
        if p == 0 {
            return Err("glCreateProgram returned 0".to_string());
        }
        (gl.attach_shader)(p, vs);
        (gl.attach_shader)(p, fs);
        for (i, name) in ["a_pos", "a_uv", "a_col", "a_shape"].iter().enumerate() {
            let c = CString::new(*name).map_err(|_| "bad attribute name".to_string())?;
            (gl.bind_attrib_location)(p, i as u32, c.as_ptr());
        }
        (gl.link_program)(p);
        let mut ok = 0i32;
        (gl.get_programiv)(p, GL_LINK_STATUS, &mut ok);
        if ok == 0 {
            let mut buf = vec![0u8; 2048];
            let mut n = 0i32;
            (gl.get_program_info_log)(p, buf.len() as i32, &mut n, buf.as_mut_ptr() as *mut c_char);
            buf.truncate(n.max(0) as usize);
            return Err(format!("program link failed: {}", String::from_utf8_lossy(&buf)));
        }
        (gl.delete_shader)(vs);
        (gl.delete_shader)(fs);
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_size_matches_metrics() {
        assert_eq!(ATLAS.len(), fm::ATLAS_W * fm::ATLAS_H);
    }

    #[test]
    fn atlas_has_ink_for_letters_and_none_for_space() {
        let cell_ink = |idx: usize, style_row0: usize| -> usize {
            let col = idx % fm::COLS;
            let row = style_row0 + idx / fm::COLS;
            let mut n = 0;
            for y in 0..fm::CELL_H {
                for x in 0..fm::CELL_W {
                    if ATLAS[(row * fm::CELL_H + y) * fm::ATLAS_W + col * fm::CELL_W + x] > 128 {
                        n += 1;
                    }
                }
            }
            n
        };
        assert_eq!(cell_ink(glyph_index(' '), 0), 0);
        assert!(cell_ink(glyph_index('A'), 0) > 100);
        assert!(cell_ink(glyph_index('A'), fm::ROWS_PER_STYLE) > 100);
    }

    #[test]
    fn widths_scale_linearly() {
        let a = text_width("NetFiles", 20.0, false);
        let b = text_width("NetFiles", 40.0, false);
        assert!((b - 2.0 * a).abs() < 0.01);
        assert!(text_width("", 20.0, true) == 0.0);
        assert!(text_width("W", 20.0, true) > text_width("i", 20.0, true));
    }

    #[test]
    fn non_ascii_uses_question_mark() {
        assert_eq!(glyph_index('é'), glyph_index('?'));
    }

    #[test]
    fn fit_truncates_with_ellipsis() {
        let long = "OpenGL ES 3.2 v1.r16p0-01rel0.some-very-long-driver-version-string";
        let s = fit(long, 26.0, false, 300.0);
        assert!(s.ends_with("..."));
        assert!(text_width(&s, 26.0, false) <= 300.0);
        assert_eq!(fit("short", 26.0, false, 300.0), "short");
    }

    #[test]
    fn rgb_conversion() {
        let c = rgb(0xFF8000, 0.5);
        assert!((c[0] - 1.0).abs() < 1e-6 && (c[2]).abs() < 1e-6 && (c[3] - 0.5).abs() < 1e-6);
    }
}
