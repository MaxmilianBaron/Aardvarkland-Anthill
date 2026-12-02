use std::io;

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(owner: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
}

pub fn show_error(error: &io::Error) {
    let title: Vec<u16> = "Aardvarkland: Anthill".encode_utf16().chain([0]).collect();
    let message: Vec<u16> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(0, message.as_ptr(), title.as_ptr(), 0x10); }
}

#[allow(dead_code)]
pub fn confirm_uninstall() -> bool {
    let title: Vec<u16> = "Aardvarkland: Anthill".encode_utf16().chain([0]).collect();
    let message: Vec<u16> = "Uninstall Aardvarkland: Anthill and remove its shortcuts? Saved games will be kept."
        .encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(0, message.as_ptr(), title.as_ptr(), 0x124) == 6 }
}
