//! What the player needs of SDL2 and of OpenGL ES 2, found when it starts: the box brings its own SDL (it knows its
//! screen, its pads and its sound), and a build needs none of it.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

macro_rules! table {
    ($(#[$doc:meta])* $name:ident { $($field:ident = $sym:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        $(#[$doc])*
        pub struct $name { $(pub $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }
        impl $name {
            /// `find` names where a function is; one that is missing is an error, not a crash later.
            fn from(mut find: impl FnMut(&CStr) -> *const c_void) -> Result<$name, String> {
                Ok($name { $($field: {
                    let p = find($sym);
                    if p.is_null() { return Err(format!("{} is missing", $sym.to_string_lossy())); }
                    // SAFETY: the name says which function it is, and its signature is the one of its header
                    unsafe { std::mem::transmute::<*const c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(p) }
                },)* })
            }
        }
    };
}

table!(
    /// SDL2.
    Sdl {
        init = c"SDL_Init": fn(u32) -> c_int;
        quit = c"SDL_Quit": fn();
        error = c"SDL_GetError": fn() -> *const c_char;
        window = c"SDL_CreateWindow": fn(*const c_char, c_int, c_int, c_int, c_int, u32) -> *mut c_void;
        gl_attribute = c"SDL_GL_SetAttribute": fn(c_int, c_int) -> c_int;
        gl_context = c"SDL_GL_CreateContext": fn(*mut c_void) -> *mut c_void;
        gl_interval = c"SDL_GL_SetSwapInterval": fn(c_int) -> c_int;
        gl_size = c"SDL_GL_GetDrawableSize": fn(*mut c_void, *mut c_int, *mut c_int);
        gl_swap = c"SDL_GL_SwapWindow": fn(*mut c_void);
        gl_proc = c"SDL_GL_GetProcAddress": fn(*const c_char) -> *const c_void;
        poll = c"SDL_PollEvent": fn(*mut Event) -> c_int;
        cursor = c"SDL_ShowCursor": fn(c_int) -> c_int;
        pad_open = c"SDL_GameControllerOpen": fn(c_int) -> *mut c_void;
        saver_off = c"SDL_DisableScreenSaver": fn();
    }
);

table!(
    /// OpenGL ES 2.
    Gl {
        create_shader = c"glCreateShader": fn(u32) -> u32;
        shader_source = c"glShaderSource": fn(u32, c_int, *const *const c_char, *const c_int);
        compile = c"glCompileShader": fn(u32);
        shader_log = c"glGetShaderInfoLog": fn(u32, c_int, *mut c_int, *mut c_char);
        create_program = c"glCreateProgram": fn() -> u32;
        attach = c"glAttachShader": fn(u32, u32);
        bind_attribute = c"glBindAttribLocation": fn(u32, u32, *const c_char);
        link = c"glLinkProgram": fn(u32);
        program_value = c"glGetProgramiv": fn(u32, u32, *mut c_int);
        use_program = c"glUseProgram": fn(u32);
        uniform_at = c"glGetUniformLocation": fn(u32, *const c_char) -> c_int;
        uniform2 = c"glUniform2f": fn(c_int, f32, f32);
        gen_buffers = c"glGenBuffers": fn(c_int, *mut u32);
        bind_buffer = c"glBindBuffer": fn(u32, u32);
        buffer_data = c"glBufferData": fn(u32, isize, *const c_void, u32);
        attribute = c"glVertexAttribPointer": fn(u32, c_int, u32, u8, c_int, *const c_void);
        enable_attribute = c"glEnableVertexAttribArray": fn(u32);
        gen_textures = c"glGenTextures": fn(c_int, *mut u32);
        bind_texture = c"glBindTexture": fn(u32, u32);
        texture_value = c"glTexParameteri": fn(u32, u32, c_int);
        texture = c"glTexImage2D": fn(u32, c_int, c_int, c_int, c_int, c_int, u32, u32, *const c_void);
        texture_part = c"glTexSubImage2D": fn(u32, c_int, c_int, c_int, c_int, c_int, u32, u32, *const c_void);
        viewport = c"glViewport": fn(c_int, c_int, c_int, c_int);
        clear_color = c"glClearColor": fn(f32, f32, f32, f32);
        clear = c"glClear": fn(u32);
        draw = c"glDrawArrays": fn(u32, c_int, c_int);
    }
);

/// SDL_Event: 56 bytes, of which the player reads a few by their place.
#[repr(C, align(8))]
pub struct Event([u8; 128]);

impl Event {
    pub fn new() -> Event {
        Event([0; 128])
    }
    pub fn kind(&self) -> u32 {
        self.int(0) as u32
    }
    pub fn int(&self, at: usize) -> i32 {
        i32::from_ne_bytes(self.0[at..at + 4].try_into().unwrap())
    }
    pub fn short(&self, at: usize) -> i16 {
        i16::from_ne_bytes(self.0[at..at + 2].try_into().unwrap())
    }
    pub fn byte(&self, at: usize) -> u8 {
        self.0[at]
    }
}

pub struct Screen {
    pub sdl: Sdl,
    pub gl: Gl,
    window: *mut c_void,
}

const VIDEO_AND_PADS: u32 = 0x20 | 0x200 | 0x2000 | 0x4000;
const WHOLE_SCREEN: u32 = 0x1001 | 0x2 | 0x2000; // the desktop's own size, OpenGL, every pixel of it

impl Screen {
    pub fn open(title: &str) -> Result<Screen, String> {
        // SAFETY: SDL's own library; its functions are called as its headers say
        unsafe {
            let lib = ["libSDL2-2.0.so.0", "libSDL2.so"].iter().find_map(|n| libloading::Library::new(n).ok()).ok_or("SDL2 is not here")?;
            let lib: &'static libloading::Library = Box::leak(Box::new(lib)); // (it stays as long as the player does)
            let sdl = Sdl::from(|n| lib.get::<*const c_void>(n.to_bytes_with_nul()).map_or(std::ptr::null(), |s| *s))?;
            let why = |what: &str| format!("{what}: {}", CStr::from_ptr((sdl.error)()).to_string_lossy());
            if (sdl.init)(VIDEO_AND_PADS) != 0 {
                return Err(why("SDL"));
            }
            for (k, v) in [(17, 2), (18, 0), (21, 4), (5, 1), (6, 0), (7, 0)] {
                (sdl.gl_attribute)(k, v); // OpenGL ES 2.0, two pictures in turn, no depth, no stencil
            }
            let title = CString::new(title.replace('\0', "")).unwrap();
            let window = (sdl.window)(title.as_ptr(), 0x1FFF_0000, 0x1FFF_0000, 1280, 720, WHOLE_SCREEN);
            if window.is_null() {
                return Err(why("a window"));
            }
            if (sdl.gl_context)(window).is_null() {
                return Err(why("OpenGL ES 2"));
            }
            (sdl.gl_interval)(1);
            (sdl.cursor)(0);
            (sdl.saver_off)();
            let gl = Gl::from(|n| (sdl.gl_proc)(n.as_ptr()))?;
            Ok(Screen { sdl, gl, window })
        }
    }

    pub fn size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        unsafe { (self.sdl.gl_size)(self.window, &mut w, &mut h) };
        (w.max(1), h.max(1))
    }

    /// Shows what was drawn, and waits until the screen wants the next one.
    pub fn show(&self) {
        unsafe { (self.sdl.gl_swap)(self.window) }
    }

    pub fn event(&self, e: &mut Event) -> bool {
        unsafe { (self.sdl.poll)(e) != 0 }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe { (self.sdl.quit)() }
    }
}
