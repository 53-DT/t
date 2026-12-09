//! Batched 2D renderer on OpenGL ES 2.0: gradient/rounded-rectangle quads (signed
//! distance field in the fragment shader) and text from a built-in alpha font atlas.
//! Everything is one program, one texture and one draw call per frame.
//!
//! Layout space is fixed at 1920x1080; the GL viewport is whatever the window really is,
//! so the UI scales to any resolution.

use std::ffi::CString;
use std::os::raw::c_char;

use super::font::{font, ATLAS, BASELINE_FRAC, FONT_SIZE};
use super::gl::*;
use crate::text::shape::{self, Align, Dir, Shaped};

pub const LOGICAL_W: f32 = 1920.0;
pub const LOGICAL_H: f32 = 1080.0;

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

/// Width of `s` in layout pixels at font size `size` (shaped: bidi + Arabic forms).
pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    crate::text::width(s, size, bold)
}

/// Shortens `s` with an ellipsis so that it fits in `max_w` layout pixels.
pub fn fit(s: &str, size: f32, bold: bool, max_w: f32) -> String {
    crate::text::truncate(s, size, bold, max_w)
}

pub struct Renderer {
    gl: Gl,
    program: u32,
    loc_screen: i32,
    loc_tex: i32,
    texture: u32,
    atlas_w: f32,
    atlas_h: f32,
    verts: Vec<f32>,
    viewport: (i32, i32),
}

impl Renderer {
    /// Compiles the shaders and uploads the font atlas. A GL context must be current.
    pub fn new(gl: Gl) -> Result<Renderer, String> {
        let f = font();
        if ATLAS.len() != f.atlas_w * f.atlas_h {
            return Err(format!("font atlas has {} bytes, expected {}", ATLAS.len(), f.atlas_w * f.atlas_h));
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
                f.atlas_w as i32,
                f.atlas_h as i32,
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
        Ok(Renderer {
            gl,
            program,
            loc_screen,
            loc_tex,
            texture,
            atlas_w: f.atlas_w as f32,
            atlas_h: f.atlas_h as f32,
            verts: Vec::with_capacity(1 << 16),
            viewport: (0, 0),
        })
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

    /// Draws `s` with the left edge of its visual run at `x` and the top of its line box at `y`;
    /// returns the width drawn. Right-to-left text is reordered and shaped (Arabic forms).
    pub fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, color: Color, s: &str) -> f32 {
        let sh = shape::shape(s, bold, Dir::Auto);
        self.draw_shaped(&sh, x, y, size, color)
    }

    /// Draws `s` aligned inside the box `[x, x + w]`; `Align::Start` right-aligns RTL text.
    pub fn text_aligned(&mut self, x: f32, y: f32, w: f32, size: f32, bold: bool, color: Color, s: &str, align: Align) -> f32 {
        let sh = shape::shape(s, bold, Dir::Auto);
        let tw = sh.width * size / FONT_SIZE;
        let ox = shape::align_x(x, w, tw, align, sh.rtl);
        self.draw_shaped(&sh, ox, y, size, color)
    }

    fn draw_shaped(&mut self, sh: &Shaped, x: f32, y: f32, size: f32, color: Color) -> f32 {
        let scale = size / FONT_SIZE;
        let baseline = y + BASELINE_FRAC * size;
        let (aw, ah) = (self.atlas_w, self.atlas_h);
        for g in sh.glyphs.iter() {
            let gx = x + (g.pen + g.bx as f32) * scale;
            let gy = baseline - g.by as f32 * scale;
            let u0 = g.x as f32 / aw;
            let v0 = g.y as f32 / ah;
            let u1 = (g.x as f32 + g.w as f32) / aw;
            let v1 = (g.y as f32 + g.h as f32) / ah;
            self.quad(gx, gy, g.w as f32 * scale, g.h as f32 * scale, [u0, v0, u1, v1], color, color, [0.0, 0.0, 0.0, 0.0], false);
        }
        sh.width * scale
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
    fn widths_scale_linearly() {
        let a = text_width("NetFiles", 20.0, false);
        let b = text_width("NetFiles", 40.0, false);
        assert!((b - 2.0 * a).abs() < 0.01);
        assert!(text_width("", 20.0, true) == 0.0);
        assert!(text_width("W", 20.0, true) > text_width("i", 20.0, true));
    }

    #[test]
    fn accented_and_cyrillic_have_real_glyphs() {
        // Stage 2 rendered every non-ASCII character as '?'; the Stage 3a atlas has them.
        assert!(text_width("\u{00E9}", 30.0, false) != text_width("?", 30.0, false));
        assert!(text_width("\u{0416}", 30.0, false) > 0.0);
    }

    #[test]
    fn fit_truncates_with_ellipsis() {
        let long = "OpenGL ES 3.2 v1.r16p0-01rel0.some-very-long-driver-version-string";
        let s = fit(long, 26.0, false, 300.0);
        assert!(s.ends_with('\u{2026}'));
        assert!(text_width(&s, 26.0, false) <= 300.0);
        assert_eq!(fit("short", 26.0, false, 300.0), "short");
    }

    #[test]
    fn rgb_conversion() {
        let c = rgb(0xFF8000, 0.5);
        assert!((c[0] - 1.0).abs() < 1e-6 && (c[2]).abs() < 1e-6 && (c[3] - 0.5).abs() < 1e-6);
    }
}
