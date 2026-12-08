//! OpenGL ES 2.0 function table, resolved at run time (no link-time GL dependency).

use std::ffi::CStr;
use std::os::raw::{c_char, c_void};

pub const GL_VENDOR: u32 = 0x1F00;
pub const GL_RENDERER: u32 = 0x1F01;
pub const GL_VERSION: u32 = 0x1F02;
pub const GL_EXTENSIONS: u32 = 0x1F03;
pub const GL_SHADING_LANGUAGE_VERSION: u32 = 0x8B8C;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const GL_ONE: u32 = 1;
pub const GL_TRIANGLES: u32 = 4;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_TEXTURE0: u32 = 0x84C0;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;
pub const GL_ALPHA: u32 = 0x1906;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_UNPACK_ALIGNMENT: u32 = 0x0CF5;
pub const GL_VERTEX_SHADER: u32 = 0x8B31;
pub const GL_FRAGMENT_SHADER: u32 = 0x8B30;
pub const GL_COMPILE_STATUS: u32 = 0x8B81;
pub const GL_LINK_STATUS: u32 = 0x8B82;
pub const GL_INFO_LOG_LENGTH: u32 = 0x8B84;

macro_rules! gl_fns {
    ($( $field:ident : $name:literal => $ty:ty ),* $(,)?) => {
        /// Resolved GLES2 entry points.
        pub struct Gl {
            $( pub $field: $ty, )*
        }
        impl Gl {
            /// `get` resolves a symbol name to an address (null when unknown).
            pub fn load(get: &dyn Fn(&str) -> *const c_void) -> Result<Gl, String> {
                Ok(Gl {
                    $( $field: {
                        let p = get($name);
                        if p.is_null() {
                            return Err(format!("missing GLES2 function {}", $name));
                        }
                        // SAFETY: the declared type matches the GLES2 C prototype.
                        unsafe { std::mem::transmute_copy::<*const c_void, $ty>(&p) }
                    }, )*
                })
            }
        }
    };
}

gl_fns! {
    get_string: "glGetString" => unsafe extern "C" fn(u32) -> *const u8,
    get_error: "glGetError" => unsafe extern "C" fn() -> u32,
    viewport: "glViewport" => unsafe extern "C" fn(i32, i32, i32, i32),
    clear_color: "glClearColor" => unsafe extern "C" fn(f32, f32, f32, f32),
    clear: "glClear" => unsafe extern "C" fn(u32),
    enable: "glEnable" => unsafe extern "C" fn(u32),
    disable: "glDisable" => unsafe extern "C" fn(u32),
    blend_func_separate: "glBlendFuncSeparate" => unsafe extern "C" fn(u32, u32, u32, u32),
    create_shader: "glCreateShader" => unsafe extern "C" fn(u32) -> u32,
    shader_source: "glShaderSource" => unsafe extern "C" fn(u32, i32, *const *const c_char, *const i32),
    compile_shader: "glCompileShader" => unsafe extern "C" fn(u32),
    get_shaderiv: "glGetShaderiv" => unsafe extern "C" fn(u32, u32, *mut i32),
    get_shader_info_log: "glGetShaderInfoLog" => unsafe extern "C" fn(u32, i32, *mut i32, *mut c_char),
    delete_shader: "glDeleteShader" => unsafe extern "C" fn(u32),
    create_program: "glCreateProgram" => unsafe extern "C" fn() -> u32,
    attach_shader: "glAttachShader" => unsafe extern "C" fn(u32, u32),
    bind_attrib_location: "glBindAttribLocation" => unsafe extern "C" fn(u32, u32, *const c_char),
    link_program: "glLinkProgram" => unsafe extern "C" fn(u32),
    get_programiv: "glGetProgramiv" => unsafe extern "C" fn(u32, u32, *mut i32),
    get_program_info_log: "glGetProgramInfoLog" => unsafe extern "C" fn(u32, i32, *mut i32, *mut c_char),
    use_program: "glUseProgram" => unsafe extern "C" fn(u32),
    get_uniform_location: "glGetUniformLocation" => unsafe extern "C" fn(u32, *const c_char) -> i32,
    uniform2f: "glUniform2f" => unsafe extern "C" fn(i32, f32, f32),
    uniform1i: "glUniform1i" => unsafe extern "C" fn(i32, i32),
    enable_vertex_attrib_array: "glEnableVertexAttribArray" => unsafe extern "C" fn(u32),
    vertex_attrib_pointer: "glVertexAttribPointer" => unsafe extern "C" fn(u32, i32, u32, u8, i32, *const c_void),
    draw_arrays: "glDrawArrays" => unsafe extern "C" fn(u32, i32, i32),
    gen_textures: "glGenTextures" => unsafe extern "C" fn(i32, *mut u32),
    bind_texture: "glBindTexture" => unsafe extern "C" fn(u32, u32),
    tex_parameteri: "glTexParameteri" => unsafe extern "C" fn(u32, u32, i32),
    tex_image_2d: "glTexImage2D" => unsafe extern "C" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void),
    pixel_storei: "glPixelStorei" => unsafe extern "C" fn(u32, i32),
    active_texture: "glActiveTexture" => unsafe extern "C" fn(u32),
}

impl Gl {
    /// `glGetString(name)` as an owned string ("" when the driver returns NULL).
    pub fn string(&self, name: u32) -> String {
        // SAFETY: glGetString returns NULL or a static NUL-terminated string.
        unsafe {
            let p = (self.get_string)(name);
            if p.is_null() {
                String::new()
            } else {
                CStr::from_ptr(p as *const c_char).to_string_lossy().into_owned()
            }
        }
    }

    pub fn error(&self) -> u32 {
        // SAFETY: plain call, context is current.
        unsafe { (self.get_error)() }
    }
}
