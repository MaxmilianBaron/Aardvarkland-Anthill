use std::ffi::c_void;
use std::time::{Duration, Instant};

pub const WIDTH: usize = 1056;
pub const HEIGHT: usize = 594;
const FRAME_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 60);

pub struct FramePacer {
    deadline: Instant,
    timer: Handle,
}

impl FramePacer {
    pub fn new() -> Self {
        const HIGH_RESOLUTION: u32 = 2;
        const TIMER_ACCESS: u32 = 0x0010_0002;
        let timer = unsafe { CreateWaitableTimerExW(NULL, NULL, HIGH_RESOLUTION, TIMER_ACCESS) };
        Self { deadline: Instant::now() + FRAME_INTERVAL, timer }
    }

    pub fn wait(&mut self) {
        if let Some(remaining) = self.deadline.checked_duration_since(Instant::now()) {
            let due = -(remaining.as_nanos().div_ceil(100).max(1) as i64);
            let precise = !self.timer.is_null()
                && unsafe {
                    SetWaitableTimer(self.timer, &due, 0, NULL, NULL, 0) != 0
                        && WaitForSingleObject(self.timer, 100) == 0
                };
            if !precise {
                if let Some(rest) = self.deadline.checked_duration_since(Instant::now()) {
                    std::thread::sleep(rest);
                }
            }
        }
        let now = Instant::now();
        let next = self.deadline + FRAME_INTERVAL;
        self.deadline = if now >= next { now + FRAME_INTERVAL } else { next };
    }
}
impl Drop for FramePacer {
    fn drop(&mut self) {
        if !self.timer.is_null() {
            unsafe {
                CloseHandle(self.timer);
            }
        }
    }
}
type Handle = *mut c_void;
const NULL: Handle = std::ptr::null_mut();

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    bounds: Rect,
    work: Rect,
    flags: u32,
}
#[repr(C)]
struct Message {
    window: Handle,
    id: u32,
    w: usize,
    l: isize,
    time: u32,
    point: Point,
    private: u32,
}
#[repr(C)]
struct WindowClass {
    style: u32,
    callback: extern "system" fn(Handle, u32, usize, isize) -> isize,
    extra_class: i32,
    extra_window: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u8,
    class: *const u8,
}
#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    depth: u16,
    compression: u32,
    bytes: u32,
    x_density: i32,
    y_density: i32,
    colors: u32,
    important: u32,
}
#[repr(C)]
struct RawDevice {
    usage_page: u16,
    usage: u16,
    flags: u32,
    target: Handle,
}
#[repr(C)]
struct RawHeader {
    kind: u32,
    size: u32,
    device: Handle,
    w: usize,
}
#[repr(C)]
struct RawMouse {
    flags: u16,
    buttons: u32,
    raw_buttons: u32,
    x: i32,
    y: i32,
    extra: u32,
}
#[repr(C)]
struct RawInput {
    header: RawHeader,
    mouse: RawMouse,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(name: Handle) -> Handle;
    fn FreeConsole() -> i32;
    fn CreateWaitableTimerExW(attributes: Handle, name: Handle, flags: u32, access: u32) -> Handle;
    fn SetWaitableTimer(timer: Handle, due: *const i64, period: i32, callback: Handle, arg: Handle, resume: i32)
        -> i32;
    fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
    fn CloseHandle(handle: Handle) -> i32;
}

pub fn detach_console() {
    unsafe {
        FreeConsole();
    }
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassA(class: *const WindowClass) -> u16;
    fn CreateWindowExA(
        ex: u32,
        class: *const u8,
        title: *const u8,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        arg: Handle,
    ) -> Handle;
    fn DefWindowProcA(window: Handle, message: u32, w: usize, l: isize) -> isize;
    fn PostQuitMessage(code: i32);
    fn PeekMessageA(message: *mut Message, window: Handle, lo: u32, hi: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageA(message: *const Message) -> isize;
    fn DestroyWindow(window: Handle) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn ScreenToClient(window: Handle, point: *mut Point) -> i32;
    fn ClientToScreen(window: Handle, point: *mut Point) -> i32;
    fn GetClientRect(window: Handle, rect: *mut Rect) -> i32;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
    fn ShowCursor(show: i32) -> i32;
    fn LoadIconA(instance: Handle, name: usize) -> Handle;
    fn LoadCursorA(instance: Handle, name: usize) -> Handle;
    fn RegisterRawInputDevices(devices: *const RawDevice, count: u32, bytes: u32) -> i32;
    fn GetRawInputData(input: Handle, kind: u32, data: Handle, size: *mut u32, header_size: u32) -> u32;
    fn ClipCursor(rect: *const Rect) -> i32;
    fn MonitorFromPoint(point: Point, flags: u32) -> Handle;
    fn GetMonitorInfoA(monitor: Handle, info: *mut MonitorInfo) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        pixels: *const u32,
        header: *const BitmapHeader,
        use_colors: u32,
        mode: u32,
    ) -> i32;
}

extern "system" fn callback(window: Handle, id: u32, w: usize, l: isize) -> isize {
    unsafe {
        match id {
            2 => {
                PostQuitMessage(0);
                0
            }
            20 => 1,
            _ => DefWindowProcA(window, id, w, l),
        }
    }
}

fn first_key_press(msg: &Message) -> Option<usize> {
    (matches!(msg.id, 0x100 | 0x104) && msg.w < 256 && msg.l & (1 << 30) == 0).then_some(msg.w)
}

fn mouse_motion(input: Handle) -> Option<(bool, i32)> {
    unsafe {
        let mut raw = std::mem::MaybeUninit::<RawInput>::zeroed();
        let mut bytes = std::mem::size_of::<RawInput>() as u32;
        const RID_INPUT: u32 = 0x10000003;
        let read = GetRawInputData(
            input,
            RID_INPUT,
            raw.as_mut_ptr().cast(),
            &mut bytes,
            std::mem::size_of::<RawHeader>() as u32,
        );
        if read != std::mem::size_of::<RawInput>() as u32 {
            return None;
        }
        let raw = raw.assume_init();
        (raw.header.kind == 0).then_some((raw.mouse.flags & 1 != 0, raw.mouse.x))
    }
}

pub struct Window {
    handle: Handle,
    mouse_hidden: bool,
    input: [bool; 256],
    pressed: [bool; 256],
    was_focused: bool,
    primary_click: Option<(i32, i32)>,
    wheel_delta: i32,
    wheel_steps: i32,
    relative_mouse: bool,
    raw_x: i32,
    clip: Option<Rect>,
}
impl Window {
    pub fn new() -> Result<Self, String> {
        Self::create(true)
    }

    pub(super) fn create(visible: bool) -> Result<Self, String> {
        unsafe {
            let instance = GetModuleHandleA(NULL);
            let name = b"AardvarklandRust\0".as_ptr();
            let class = WindowClass {
                style: 0,
                callback,
                extra_class: 0,
                extra_window: 0,
                instance,
                icon: LoadIconA(instance, 101),
                cursor: LoadCursorA(NULL, 32512),
                background: NULL,
                menu: std::ptr::null(),
                class: name,
            };
            if RegisterClassA(&class) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let (style, x, y, width, height) = if visible {
                let mut cursor = Point::default();
                GetCursorPos(&mut cursor);
                let monitor = MonitorFromPoint(cursor, 2);
                let mut info = MonitorInfo {
                    size: std::mem::size_of::<MonitorInfo>() as u32,
                    bounds: Rect::default(),
                    work: Rect::default(),
                    flags: 0,
                };
                if GetMonitorInfoA(monitor, &mut info) != 0 {
                    let bounds = info.bounds;
                    (0x90000000, bounds.left, bounds.top, bounds.right - bounds.left, bounds.bottom - bounds.top)
                } else {
                    (0x10cf0000, i32::MIN, i32::MIN, 1072, 633)
                }
            } else {
                (0x00cf0000, i32::MIN, i32::MIN, 1072, 633)
            };
            let handle = CreateWindowExA(
                0,
                name,
                b"Aardvarkland\0".as_ptr(),
                style,
                x,
                y,
                width,
                height,
                NULL,
                NULL,
                instance,
                NULL,
            );
            if handle.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let mouse = RawDevice { usage_page: 1, usage: 2, flags: 0, target: handle };
            RegisterRawInputDevices(&mouse, 1, std::mem::size_of::<RawDevice>() as u32);
            Ok(Self {
                handle,
                mouse_hidden: false,
                input: [false; 256],
                pressed: [false; 256],
                was_focused: GetForegroundWindow() == handle,
                primary_click: None,
                wheel_delta: 0,
                wheel_steps: 0,
                relative_mouse: false,
                raw_x: 0,
                clip: None,
            })
        }
    }

    pub fn poll(&mut self) -> bool {
        if self.handle.is_null() {
            return false;
        }
        unsafe {
            let mut msg: Message = std::mem::zeroed();
            self.primary_click = None;
            self.raw_x = 0;
            let mut taps = [false; 256];
            while PeekMessageA(&mut msg, NULL, 0, 0, 1) != 0 {
                if msg.id == 0x12 {
                    self.handle = NULL;
                    return false;
                }
                if msg.window == self.handle {
                    if let Some(key) = first_key_press(&msg) {
                        taps[key] = true;
                    }
                    match msg.id {
                        0x0008 => {
                            // The OS can drop confinement during a focus change.
                            self.aim(false);
                            self.primary_click = None;
                            self.raw_x = 0;
                            self.wheel_delta = 0;
                            taps.fill(false);
                        }
                        0x201 => {
                            let x = msg.l as i16 as i32;
                            let y = (msg.l >> 16) as i16 as i32;
                            self.primary_click = Some((x, y));
                        }
                        0x20a => self.wheel_delta = self.wheel_delta.saturating_add((msg.w >> 16) as i16 as i32),
                        0xff => {
                            if let Some((absolute, movement)) = mouse_motion(msg.l as Handle) {
                                self.relative_mouse = !absolute;
                                self.raw_x = if absolute { 0 } else { self.raw_x.saturating_add(movement) };
                            }
                        }
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageA(&msg);
            }
            let focus = GetForegroundWindow() == self.handle;
            if !focus {
                self.wheel_delta = 0;
                self.raw_x = 0;
            }
            self.wheel_steps = self.wheel_delta / 120;
            self.wheel_delta %= 120;
            let held = std::array::from_fn(|i| focus && GetAsyncKeyState(i as i32) < 0);
            self.pressed = std::array::from_fn(|i| focus && (taps[i] || self.was_focused && held[i] && !self.input[i]));
            self.input = held;
            self.was_focused = focus;
            true
        }
    }
    pub fn wheel_steps(&self) -> i32 {
        self.wheel_steps
    }
    pub fn focused(&self) -> bool {
        unsafe { GetForegroundWindow() == self.handle }
    }
    pub fn held(&self, key: usize) -> bool {
        self.input[key]
    }
    pub fn pressed(&self, key: usize) -> bool {
        self.pressed[key]
    }
    fn frame_point(&self, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        let mut rect = Rect::default();
        unsafe {
            GetClientRect(self.handle, &mut rect);
        }
        if !(0..rect.right).contains(&x) || !(0..rect.bottom).contains(&y) {
            return None;
        }
        Some((
            (i64::from(x) * WIDTH as i64 / i64::from(rect.right)) as i32,
            (i64::from(y) * HEIGHT as i64 / i64::from(rect.bottom)) as i32,
        ))
    }
    pub fn cursor_in_frame(&self) -> Option<(i32, i32)> {
        let mut cursor = Point::default();
        if !self.focused() || unsafe { GetCursorPos(&mut cursor) == 0 || ScreenToClient(self.handle, &mut cursor) == 0 }
        {
            return None;
        }
        self.frame_point((cursor.x, cursor.y))
    }
    pub fn primary_click_in_frame(&self) -> Option<(i32, i32)> {
        if !self.focused() {
            return None;
        }
        self.frame_point(self.primary_click?)
    }
    pub fn aim(&mut self, capture: bool) -> i32 {
        unsafe {
            let mut rect = Rect::default();
            GetClientRect(self.handle, &mut rect);
            let active = capture && GetForegroundWindow() == self.handle && rect.right > 0 && rect.bottom > 0;
            let changed = active != self.mouse_hidden;
            if changed {
                ShowCursor(i32::from(!active));
                self.mouse_hidden = active;
            }
            if !active {
                if self.clip.take().is_some() {
                    ClipCursor(std::ptr::null());
                }
                return 0;
            }
            let mut first = Point { x: rect.left, y: rect.top };
            let mut last = Point { x: rect.right, y: rect.bottom };
            if ClientToScreen(self.handle, &mut first) != 0 && ClientToScreen(self.handle, &mut last) != 0 {
                let clip = Rect { left: first.x, top: first.y, right: last.x, bottom: last.y };
                if self.clip == Some(clip) || ClipCursor(&clip) != 0 {
                    self.clip = Some(clip);
                    if changed {
                        SetCursorPos(first.x + (last.x - first.x) / 2, first.y + (last.y - first.y) / 2);
                        return 0;
                    }
                    if self.relative_mouse {
                        return self.raw_x;
                    }
                }
            }
            let mut center = Point { x: rect.right / 2, y: rect.bottom / 2 };
            let mut cursor = Point::default();
            if ClientToScreen(self.handle, &mut center) == 0 || GetCursorPos(&mut cursor) == 0 {
                return 0;
            }
            SetCursorPos(center.x, center.y);
            if changed {
                0
            } else {
                cursor.x - center.x
            }
        }
    }
    pub fn present(&self, pixels: &[u32], width: usize, height: usize) -> bool {
        if pixels.len() != width.saturating_mul(height) {
            return false;
        }
        unsafe {
            let mut rect = Rect::default();
            GetClientRect(self.handle, &mut rect);
            if rect.right <= 0 || rect.bottom <= 0 {
                return false;
            }
            let dc = GetDC(self.handle);
            if dc.is_null() {
                return false;
            }
            let header = BitmapHeader {
                size: 40,
                width: width as i32,
                height: -(height as i32),
                planes: 1,
                depth: 32,
                compression: 0,
                bytes: 0,
                x_density: 0,
                y_density: 0,
                colors: 0,
                important: 0,
            };
            let copied = StretchDIBits(
                dc,
                0,
                0,
                rect.right,
                rect.bottom,
                0,
                0,
                width as i32,
                height as i32,
                pixels.as_ptr(),
                &header,
                0,
                0xcc0020,
            );
            ReleaseDC(self.handle, dc);
            copied > 0
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if self.clip.is_some() {
                ClipCursor(std::ptr::null());
            }
            if self.mouse_hidden {
                ShowCursor(1);
            }
            if !self.handle.is_null() {
                DestroyWindow(self.handle);
            }
        }
    }
}

pub fn check_window(pixels: &[u32]) -> Result<(), String> {
    let mut window = Window::create(false)?;
    if !window.poll() {
        return Err("Hidden Windows window stopped before its first frame".into());
    }
    if !window.present(pixels, WIDTH, HEIGHT) {
        return Err("GDI did not accept the test frame".into());
    }
    if window.focused() || window.aim(true) != 0 {
        return Err("Hidden test window captured real input".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_messages_preserve_initial_press_and_ignore_autorepeat() {
        let mut message: Message = unsafe { std::mem::zeroed() };
        message.id = 0x100;
        message.w = 32;
        assert_eq!(first_key_press(&message), Some(32));
        message.l = 1 << 30;
        assert_eq!(first_key_press(&message), None);
        message.id = 0x104;
        message.l = 0;
        assert_eq!(first_key_press(&message), Some(32));
        message.id = 0x101;
        assert_eq!(first_key_press(&message), None);
    }
}
