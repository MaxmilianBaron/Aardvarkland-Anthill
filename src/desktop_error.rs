use std::io;

#[repr(C)]
struct MessageBoxParams {
    size: u32,
    owner: usize,
    module: *mut std::ffi::c_void,
    text: *const u16,
    title: *const u16,
    style: u32,
    icon: *const u16,
    help_id: usize,
    help_callback: Option<unsafe extern "system" fn(*mut std::ffi::c_void)>,
    language: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(owner: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn MessageBoxIndirectW(params: *const MessageBoxParams) -> i32;
}

pub fn show_error(error: &io::Error) {
    let title: Vec<u16> = "Aardvarkland: Anthill".encode_utf16().chain([0]).collect();
    let message: Vec<u16> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(0, message.as_ptr(), title.as_ptr(), 0x10);
    }
}

#[allow(dead_code)]
pub fn confirm_update(version: &str) -> bool {
    let title: Vec<u16> = "Aardvarkland: Anthill".encode_utf16().chain([0]).collect();
    let message: Vec<u16> =
        format!("Update available ({version}). Install it now? Select No to continue with the installed version.")
            .encode_utf16()
            .chain([0])
            .collect();
    unsafe { MessageBoxW(0, message.as_ptr(), title.as_ptr(), 0x124) == 6 }
}

#[allow(dead_code)]
pub fn confirm_uninstall() -> bool {
    let title: Vec<u16> = "Aardvarkland: Anthill".encode_utf16().chain([0]).collect();
    let message: Vec<u16> = "Uninstall Aardvarkland: Anthill and remove its shortcuts? Saved games will be kept."
        .encode_utf16()
        .chain([0])
        .collect();
    const DEFEATED_ICON_RESOURCE: usize = 102;
    const YES_NO_DEFAULT_NO_CUSTOM_ICON: u32 = 0x184;
    let params = MessageBoxParams {
        size: std::mem::size_of::<MessageBoxParams>() as u32,
        owner: 0,
        module: unsafe { GetModuleHandleW(std::ptr::null()) },
        text: message.as_ptr(),
        title: title.as_ptr(),
        style: YES_NO_DEFAULT_NO_CUSTOM_ICON,
        icon: DEFEATED_ICON_RESOURCE as *const u16,
        help_id: 0,
        help_callback: None,
        language: 0,
    };
    unsafe { MessageBoxIndirectW(&params) == 6 }
}
