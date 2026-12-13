use std::{
    ffi::{c_char, c_int, c_void, CStr},
    ptr::NonNull,
    time::{Duration, Instant},
};

pub const WIDTH: usize = 1056;
pub const HEIGHT: usize = 594;

#[repr(C)]
#[derive(Clone)]
struct Input {
    held: [u8; 256],
    tapped: [u8; 256],
    focused: c_int,
    mouse_x: c_int,
    mouse_y: c_int,
    click_x: c_int,
    click_y: c_int,
    motion: c_int,
    wheel: c_int,
}

extern "C" {
    fn anthill_open(width: c_int, height: c_int, visible: c_int) -> *mut c_void;
    fn anthill_error() -> *const c_char;
    fn anthill_poll(window: *mut c_void, input: *mut Input) -> c_int;
    fn anthill_capture(window: *mut c_void, active: c_int) -> c_int;
    fn anthill_present(window: *mut c_void, pixels: *const u32, width: c_int, height: c_int) -> c_int;
    fn anthill_close(window: *mut c_void);
}

pub fn detach_console() {}

pub struct Window {
    handle: NonNull<c_void>,
    input: Input,
}

impl Window {
    pub fn new() -> Result<Self, String> {
        Self::create(true)
    }

    pub(super) fn create(visible: bool) -> Result<Self, String> {
        let ptr = unsafe { anthill_open(WIDTH as i32, HEIGHT as i32, visible.into()) };
        let handle = NonNull::new(ptr)
            .ok_or_else(|| unsafe { CStr::from_ptr(anthill_error()).to_string_lossy().into_owned() })?;
        let input = Input {
            held: [0; 256],
            tapped: [0; 256],
            focused: 0,
            mouse_x: -1,
            mouse_y: -1,
            click_x: -1,
            click_y: -1,
            motion: 0,
            wheel: 0,
        };
        Ok(Self { handle, input })
    }

    pub fn poll(&mut self) -> bool {
        unsafe { anthill_poll(self.handle.as_ptr(), &mut self.input) != 0 }
    }
    pub fn held(&self, key: usize) -> bool {
        self.input.held[key] != 0
    }
    pub fn pressed(&self, key: usize) -> bool {
        self.input.tapped[key] != 0
    }
    pub fn focused(&self) -> bool {
        self.input.focused != 0
    }
    pub fn wheel_steps(&self) -> i32 {
        self.input.wheel
    }
    fn point(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        (self.focused() && (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y)).then_some((x, y))
    }
    pub fn cursor_in_frame(&self) -> Option<(i32, i32)> {
        self.point(self.input.mouse_x, self.input.mouse_y)
    }
    pub fn primary_click_in_frame(&self) -> Option<(i32, i32)> {
        self.point(self.input.click_x, self.input.click_y)
    }
    pub fn aim(&mut self, active: bool) -> i32 {
        let active = active && self.focused();
        let continuous = unsafe { anthill_capture(self.handle.as_ptr(), active.into()) } != 0;
        if active && continuous {
            self.input.motion
        } else {
            0
        }
    }
    pub fn present(&self, pixels: &[u32], width: usize, height: usize) -> bool {
        if width != WIDTH || height != HEIGHT || pixels.len() != WIDTH * HEIGHT {
            return false;
        }
        unsafe { anthill_present(self.handle.as_ptr(), pixels.as_ptr(), WIDTH as i32, HEIGHT as i32) != 0 }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { anthill_close(self.handle.as_ptr()) }
    }
}

pub struct FramePacer(Instant);
impl FramePacer {
    const INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 60);
    pub fn new() -> Self {
        Self(Instant::now() + Self::INTERVAL)
    }
    pub fn wait(&mut self) {
        if let Some(left) = self.0.checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        }
        let now = Instant::now();
        self.0 += Self::INTERVAL;
        if self.0 <= now {
            self.0 = now + Self::INTERVAL;
        }
    }
}

pub fn check_window(pixels: &[u32]) -> Result<(), String> {
    let mut window = Window::create(false)?;
    if !window.poll() || !window.present(pixels, WIDTH, HEIGHT) {
        return Err("Could not present the test frame".into());
    }
    if window.focused() || window.aim(true) != 0 {
        return Err("Hidden window captured input".into());
    }
    Ok(())
}
