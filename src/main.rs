//! NetFiles Native: Rust/SDL2/OpenGL ES 2.0 rewrite of the NetFiles network file manager
//! for LG webOS 4.x televisions.
//!
//! STAGE 3a: a persistent native application with a text engine (bidi + Arabic shaping),
//! on-screen keyboard, list/grid file browser and local + fake backends, on the Stage 2
//! SDL2 + OpenGL ES 2.0 foundation. The Stage 1 platform probe is still available as `--probe`.

mod app;
mod backend;
mod dl;
mod elf;
mod gfx;
mod input;
mod logger;
mod platform;
mod probe;
mod screens;
mod selftest;
mod text;
mod ui;

use std::os::raw::c_void;

use app::{App, SysInfo};
use gfx::gl::{self, Gl};
use gfx::renderer::Renderer;
use input::{map_key, map_mouse_button, Key};
use platform::sdl::{self, Event, Handle, Sdl};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// After the TV minimises the window while the home screen is showing (Back/Home pressed with
/// nothing left to go back to), the app closes itself once it has been hidden this long.
const HIDDEN_EXIT_SECS: f64 = 20.0;

fn print_help() {
    println!("netfiles-native {}", VERSION);
    println!("Stage 3a: native SDL2 + OpenGL ES 2.0 application (browser, text engine, keyboard).");
    println!();
    println!("USAGE: netfiles-native [--probe] [--selftest] [--version] [--help]");
    println!("  (no option)  run the graphical application");
    println!("  --probe      Stage 1 platform report (printed and written to a file), then exit");
    println!("  --selftest   run the non-graphical self checks, then exit");
    println!("  --version    print the version");
    println!();
    println!("The UI writes a log to $NETFILES_LOG, else /media/developer/netfiles-stage2.log,");
    println!("else /tmp/netfiles-stage2.log, else ./netfiles-stage2.log.");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("netfiles-native {}", VERSION);
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|a| a == "--selftest") {
        let failures = selftest::run();
        println!("{}", if failures == 0 { "selftest OK" } else { "selftest FAILED" });
        std::process::exit(if failures == 0 { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--probe") {
        let report = probe::build_report();
        print!("{}", report);
        match probe::write_report(&report) {
            Ok(path) => println!("\nReport written to {}", path.display()),
            Err(e) => eprintln!("\nCould not write the report file: {}", e),
        }
        return;
    }
    std::process::exit(run_ui());
}

/// Everything that exists once a window and a GL context are up.
struct Session {
    sdl: Sdl,
    window: Handle,
    context: Handle,
}

/// Brings up SDL2 video, a window and an OpenGL ES 2.0 context, trying a short, logged list
/// of configurations. Returns the session and a description of what finally worked.
fn bring_up(sdl: Sdl) -> Result<(Session, String), String> {
    nlog!("SDL2 {} loaded; compiled-in video drivers: {:?}", sdl.version(), sdl.compiled_video_drivers());
    if let Err(e) = sdl.init(sdl::SDL_INIT_VIDEO | sdl::SDL_INIT_EVENTS) {
        return Err(format!("{} (SDL_VIDEODRIVER={:?})", e, std::env::var("SDL_VIDEODRIVER").ok()));
    }
    nlog!("SDL_Init(VIDEO) ok, driver in use: {}", sdl.current_video_driver());

    let window_modes: [(&str, u32); 2] = [
        ("fullscreen-desktop", sdl::SDL_WINDOW_OPENGL | sdl::SDL_WINDOW_SHOWN | sdl::SDL_WINDOW_FULLSCREEN_DESKTOP),
        ("windowed 1920x1080", sdl::SDL_WINDOW_OPENGL | sdl::SDL_WINDOW_SHOWN),
    ];
    let mut failures: Vec<String> = Vec::new();
    for alpha in [8, 0] {
        for (mode_name, flags) in window_modes.iter() {
            let attrs = [
                (sdl::SDL_GL_CONTEXT_PROFILE_MASK, sdl::SDL_GL_CONTEXT_PROFILE_ES),
                (sdl::SDL_GL_CONTEXT_MAJOR_VERSION, 2),
                (sdl::SDL_GL_CONTEXT_MINOR_VERSION, 0),
                (sdl::SDL_GL_RED_SIZE, 8),
                (sdl::SDL_GL_GREEN_SIZE, 8),
                (sdl::SDL_GL_BLUE_SIZE, 8),
                (sdl::SDL_GL_ALPHA_SIZE, alpha),
                (sdl::SDL_GL_DEPTH_SIZE, 0),
                (sdl::SDL_GL_DOUBLEBUFFER, 1),
            ];
            for (a, v) in attrs {
                if let Err(e) = sdl.gl_set_attribute(a, v) {
                    nlog!("warning: {}", e);
                }
            }
            nlog!("trying window: {} with alpha={}", mode_name, alpha);
            let window = match sdl.create_window("NetFiles Native", 1920, 1080, *flags) {
                Ok(w) => w,
                Err(e) => {
                    nlog!("  {}", e);
                    failures.push(e);
                    continue;
                }
            };
            match sdl.gl_create_context(window) {
                Ok(context) => {
                    let desc = format!("{} (alpha bits requested: {})", mode_name, alpha);
                    nlog!("  window + GLES2 context created: {}", desc);
                    return Ok((Session { sdl, window, context }, desc));
                }
                Err(e) => {
                    nlog!("  {}", e);
                    failures.push(e);
                    sdl.destroy_window(window);
                }
            }
        }
    }
    sdl.quit();
    Err(format!("no window/context configuration worked: {}", failures.join(" | ")))
}

/// Resolves GLES2 functions: the TV's libGLESv2 first (its symbols were confirmed in
/// Stage 1; EGL 1.4 `eglGetProcAddress` need not return core functions), SDL second.
fn load_gl(sdl: &Sdl) -> Result<Gl, String> {
    let gles = ["libGLESv2.so.2", "libGLESv2.so"].iter().find_map(|n| dl::Library::open(n).ok());
    let resolver = |name: &str| -> *const c_void {
        if let Some(lib) = &gles {
            if let Some(p) = lib.symbol(name) {
                return p as *const c_void;
            }
        }
        sdl.gl_proc(name)
    };
    let gl = Gl::load(&resolver)?;
    // Keep libGLESv2 mapped for the lifetime of the process (function pointers point into it).
    std::mem::forget(gles);
    Ok(gl)
}

fn describe_event(sdl: &Sdl, ev: &Event) -> Option<(String, bool)> {
    match ev {
        Event::Key { down, repeat, scancode, keycode, modifiers, lg_layout } => {
            let mapped = map_key(*scancode, *keycode);
            let line = format!(
                "KEY {}{} sc={} sym=0x{:x} name='{}' mod=0x{:x} layout={} -> {}",
                if *down { "down" } else { "up" },
                if *repeat { " (repeat)" } else { "" },
                scancode,
                keycode,
                sdl.key_name(*keycode),
                modifiers,
                if *lg_layout { "lg" } else { "std" },
                mapped.name()
            );
            Some((line, true))
        }
        Event::MouseButton { down, button, x, y } => Some((
            format!("MOUSE button {} {} at {},{} -> {}", button, if *down { "down" } else { "up" }, x, y, map_mouse_button(*button).name()),
            true,
        )),
        Event::MouseWheel { x, y } => Some((format!("MOUSE wheel {},{}", x, y), true)),
        Event::MouseMotion { x, y } => Some((format!("MOUSE move {},{}", x, y), false)),
        Event::Window { event, data1, data2 } => Some((format!("WINDOW {} {} {}", sdl::window_event_name(*event), data1, data2), true)),
        Event::Quit => Some(("SDL_QUIT".to_string(), true)),
        Event::Other(t) => Some((format!("event type 0x{:x}", t), false)),
    }
}

fn run_ui() -> i32 {
    let log_path = logger::init();
    std::panic::set_hook(Box::new(|info| {
        nlog!("PANIC: {}", info);
    }));
    nlog!("NetFiles Native {} starting (Stage 3a UI)", VERSION);
    nlog!("log file: {:?}", log_path);
    nlog!("argv: {:?}", std::env::args().collect::<Vec<_>>());
    for k in ["SDL_VIDEODRIVER", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "EGL_PLATFORM", "LD_LIBRARY_PATH", "HOME"] {
        nlog!("env {}={:?}", k, std::env::var(k).ok());
    }

    let sdl = match Sdl::load() {
        Ok(s) => s,
        Err(e) => {
            nlog!("FATAL: {}", e);
            return 2;
        }
    };
    let (sess, window_mode) = match bring_up(sdl) {
        Ok(v) => v,
        Err(e) => {
            nlog!("FATAL: {}", e);
            return 3;
        }
    };
    let Session { sdl, window, context } = sess;

    let swap_rc = sdl.gl_set_swap_interval(1);
    let vsync_ok = swap_rc == 0;
    let swap_note = if vsync_ok { "vsync".to_string() } else { sdl.error() };
    nlog!("SDL_GL_SetSwapInterval(1) -> {} ({})", swap_rc, swap_note);

    let gl = match load_gl(&sdl) {
        Ok(g) => g,
        Err(e) => {
            nlog!("FATAL: {}", e);
            return 4;
        }
    };
    let mut info = SysInfo {
        sdl_version: sdl.version(),
        sdl_video_driver: sdl.current_video_driver(),
        compiled_drivers: sdl.compiled_video_drivers().join(","),
        window_size: sdl.window_size(window),
        drawable_size: sdl.drawable_size(window),
        display_mode: match sdl.display_mode() {
            Some((w, h, hz)) => format!("{}x{} @ {} Hz", w, h, hz),
            None => format!("unavailable ({})", sdl.error()),
        },
        gl_version: gl.string(gl::GL_VERSION),
        gl_renderer: gl.string(gl::GL_RENDERER),
        gl_vendor: gl.string(gl::GL_VENDOR),
        glsl_version: gl.string(gl::GL_SHADING_LANGUAGE_VERSION),
        window_mode,
        vsync: if vsync_ok { "on".to_string() } else { "unavailable".to_string() },
    };
    nlog!("{:?}", info);
    nlog!("GL extensions: {}", gl.string(gl::GL_EXTENSIONS));

    let mut renderer = match Renderer::new(gl) {
        Ok(r) => r,
        Err(e) => {
            nlog!("FATAL: renderer setup failed: {}", e);
            return 5;
        }
    };
    if info.window_size.0 <= 0 {
        info.window_size = (1920, 1080);
    }
    let mut app = App::new(info);
    nlog!("entering render loop");

    let mut size_logged = (0, 0);
    // webOS minimises the window (and gives no key event) when Back/Home is pressed; the process
    // keeps running, so stop drawing until the window comes back.
    let mut paused = false;
    let mut back_done_for_this_hide = false;
    let mut hidden_deadline: Option<f64> = None;
    let mut last_report = 0.0;
    'main: loop {
        while let Some(ev) = sdl.poll_event() {
            if let Some((line, log_it)) = describe_event(&sdl, &ev) {
                if log_it {
                    nlog!("{}", line);
                }
                app.note_input(line, log_it);
            }
            let now = logger::uptime();
            match ev {
                Event::Quit => break 'main,
                Event::Window { event, .. } => match event {
                    2 | 7 => {
                        if !paused {
                            nlog!("window hidden/minimised: pausing rendering");
                        }
                        paused = true;
                        if event == 7 && !back_done_for_this_hide {
                            // webOS minimises the window when Back/Home is pressed and sends no
                            // key (TV log): treat it as Back.
                            back_done_for_this_hide = true;
                            let popped = app.on_system_back(now);
                            nlog!("system Back (window minimised) -> {} (screen now {})", if popped { "went back" } else { "nothing to go back to" }, app.screen_name());
                            if !popped {
                                hidden_deadline = Some(now + HIDDEN_EXIT_SECS);
                            }
                        }
                    }
                    1 | 3 | 9 | 12 => {
                        if paused {
                            nlog!("window visible again: resuming rendering");
                        }
                        paused = false;
                        back_done_for_this_hide = false;
                        hidden_deadline = None;
                    }
                    _ => {}
                },
                Event::Key { down, repeat, scancode, keycode, modifiers, .. } => {
                    if down {
                        paused = false;
                    }
                    let mut k = map_key(scancode, keycode);
                    if let Key::Char(c) = k {
                        if modifiers & 0x3 != 0 {
                            k = Key::Char(c.to_ascii_uppercase());
                        }
                    }
                    app.on_key(k, down, repeat, now);
                }
                Event::MouseButton { down, button, .. } => {
                    app.on_key(map_mouse_button(button), down, false, now);
                }
                Event::MouseWheel { y, .. } => {
                    // Magic Remote wheel acts as Up/Down.
                    if y > 0 {
                        app.on_key(Key::Up, true, false, now);
                        app.on_key(Key::Up, false, false, now);
                    } else if y < 0 {
                        app.on_key(Key::Down, true, false, now);
                        app.on_key(Key::Down, false, false, now);
                    }
                }
                _ => {}
            }
        }
        if app.should_quit() {
            break;
        }
        if paused {
            if let Some(deadline) = hidden_deadline {
                if logger::uptime() >= deadline {
                    nlog!("closing: hidden for {:.0} s at the home screen", HIDDEN_EXIT_SECS);
                    break 'main;
                }
            }
            sdl.delay(100);
            continue;
        }

        let now = logger::uptime();
        app.update(now);
        let mut size = sdl.drawable_size(window);
        if size.0 <= 0 || size.1 <= 0 {
            size = sdl.window_size(window);
        }
        if size.0 <= 0 || size.1 <= 0 {
            size = (1920, 1080);
        }
        if size != size_logged {
            nlog!("drawable size {}x{}", size.0, size.1);
            size_logged = size;
            app.info.drawable_size = size;
            app.info.window_size = sdl.window_size(window);
        }
        renderer.begin(size.0, size.1);
        app.draw(&mut renderer, now);
        renderer.end();
        let err = renderer.gl().error();
        if err != 0 {
            app.push_error(format!("GL error 0x{:x}", err));
            nlog!("GL error 0x{:x} in frame {}", err, app.frames());
        }
        sdl.gl_swap(window);
        if !vsync_ok {
            sdl.delay(8);
        }
        if now - last_report >= 10.0 {
            nlog!("alive: frame {} fps {:.1}", app.frames(), app.fps());
            last_report = now;
        }
    }

    nlog!("leaving render loop after {} frames; shutting down", app.frames());
    sdl.gl_delete_context(context);
    sdl.destroy_window(window);
    sdl.quit();
    nlog!("clean exit");
    0
}
