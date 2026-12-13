use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const CHECKING: u8 = 0;
const DOWNLOADING: u8 = 1;
const INSTALLING: u8 = 2;
const DONE: u8 = 3;
const WAITING_FOR_CHOICE: u8 = 4;
static PHASE: AtomicU8 = AtomicU8::new(CHECKING);
static OFFLINE: AtomicBool = AtomicBool::new(false);

pub struct Status(Option<JoinHandle<()>>);

impl Status {
    pub fn new(visible: bool) -> Self {
        Self(visible.then(|| thread::spawn(window)))
    }

    pub fn downloading(&self) {
        PHASE.store(DOWNLOADING, Ordering::Relaxed);
    }
    pub fn installing(&self) {
        PHASE.store(INSTALLING, Ordering::Relaxed);
    }
    pub fn waiting_for_choice(&self) {
        PHASE.store(WAITING_FOR_CHOICE, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        OFFLINE.load(Ordering::Relaxed)
    }
}

impl Drop for Status {
    fn drop(&mut self) {
        PHASE.store(DONE, Ordering::Relaxed);
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}

type Handle = *mut c_void;
const NULL: Handle = std::ptr::null_mut();

#[repr(C)]
struct Class {
    style: u32,
    callback: extern "system" fn(Handle, u32, usize, isize) -> isize,
    extra_class: i32,
    extra_window: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u16,
    name: *const u16,
}

#[repr(C)]
struct Message {
    window: Handle,
    id: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
    private: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(object: i32) -> Handle;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const Class) -> u16;
    fn LoadCursorW(instance: Handle, name: usize) -> Handle;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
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
    fn DefWindowProcW(window: Handle, message: u32, w: usize, l: isize) -> isize;
    fn DestroyWindow(window: Handle) -> i32;
    fn ShowWindow(window: Handle, command: i32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn PeekMessageW(message: *mut Message, window: Handle, lo: u32, hi: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn SendMessageW(window: Handle, message: u32, w: usize, l: isize) -> isize;
    fn SetWindowTextW(window: Handle, text: *const u16) -> i32;
    fn EnableWindow(window: Handle, enable: i32) -> i32;
}

extern "system" fn dispatch(window: Handle, message: u32, w: usize, l: isize) -> isize {
    match (message, w) {
        (0x10, _) | (0x111, 1) => {
            if PHASE.load(Ordering::Relaxed) < INSTALLING {
                OFFLINE.store(true, Ordering::Relaxed);
            }
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn window() {
    let active = || PHASE.load(Ordering::Relaxed) != DONE && !OFFLINE.load(Ordering::Relaxed);
    let interval = Duration::from_millis(25);
    for _ in 0..18 {
        if !active() {
            return;
        }
        thread::sleep(interval);
    }
    let name = wide("AnthillUpdate");
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = Class {
            style: 0,
            callback: dispatch,
            extra_class: 0,
            extra_window: 0,
            instance,
            icon: NULL,
            cursor: LoadCursorW(NULL, 32512),
            background: 16 as Handle,
            menu: std::ptr::null(),
            name: name.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            return;
        }
        let (w, h) = (390, 142);
        let handle = CreateWindowExW(
            0x0000_0001,
            name.as_ptr(),
            wide("Aardvarkland: Anthill").as_ptr(),
            0x00c8_0000,
            (GetSystemMetrics(0) - w) / 2,
            (GetSystemMetrics(1) - h) / 2,
            w,
            h,
            NULL,
            NULL,
            instance,
            NULL,
        );
        if handle.is_null() {
            return;
        }
        let control = |class: &str, title: &str, style: u32, y, height, id| {
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                0x5000_0000 | style,
                24,
                y,
                326,
                height,
                handle,
                id,
                instance,
                NULL,
            );
            SendMessageW(child, 0x30, GetStockObject(17) as usize, 1);
            child
        };
        let label = control("STATIC", "", 0, 20, 32, NULL);
        let button = control("BUTTON", "Play offline", 0x0001_0000, 57, 28, 1 as Handle);
        let mut last = DONE;
        let mut msg: Message = std::mem::zeroed();
        while active() {
            while PeekMessageW(&mut msg, NULL, 0, 0, 1) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let phase = PHASE.load(Ordering::Relaxed);
            if phase != last {
                ShowWindow(handle, if phase == WAITING_FOR_CHOICE { 0 } else { 4 });
                let caption = match phase {
                    CHECKING => "Checking for updates...",
                    DOWNLOADING => "Downloading and verifying the update...",
                    _ => "Finishing the installation...",
                };
                SetWindowTextW(label, wide(caption).as_ptr());
                EnableWindow(button, i32::from(phase < INSTALLING));
                last = phase;
            }
            thread::sleep(interval);
        }
        DestroyWindow(handle);
    }
}
