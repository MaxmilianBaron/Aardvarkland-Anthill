use super::{io, BLOCKS, FRAMES, RATE};
use std::{cell::UnsafeCell, ffi::c_void};

#[repr(C, packed(2))]
struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    block_align: u16,
    bits_per_sample: u16,
    extra_size: u16,
}

#[repr(C)]
struct WaveHeader {
    data: *mut i16,
    bytes: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut WaveHeader,
    reserved: usize,
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(
        handle: *mut usize,
        device: u32,
        format: *const WaveFormat,
        callback: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(handle: usize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutWrite(handle: usize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutReset(handle: usize) -> u32;
    fn waveOutUnprepareHeader(handle: usize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutClose(handle: usize) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attributes: *mut c_void, manual: i32, signaled: i32, name: *const u16) -> *mut c_void;
    fn ResetEvent(event: *mut c_void) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, timeout: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

const HEADER_BYTES: u32 = std::mem::size_of::<WaveHeader>() as u32;
type Blocks = [UnsafeCell<[i16; FRAMES]>; BLOCKS];
type Headers = [UnsafeCell<WaveHeader>; BLOCKS];

fn wave_result(result: u32, operation: &str) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("{operation} (WinMM {result})")))
    }
}

pub(super) struct AudioDevice {
    device: usize,
    event: *mut c_void,
    blocks: Box<Blocks>,
    headers: Box<Headers>,
    prepared: usize,
}

impl AudioDevice {
    pub(super) fn open() -> io::Result<Self> {
        let event = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        let format = WaveFormat {
            tag: 1,
            channels: 1,
            rate: RATE as u32,
            bytes_per_second: (RATE * 2) as u32,
            block_align: 2,
            bits_per_sample: 16,
            extra_size: 0,
        };
        let mut device = 0;
        const CALLBACK_EVENT: u32 = 0x50000;
        if let Err(failure) = wave_result(
            unsafe { waveOutOpen(&mut device, u32::MAX, &format, event as usize, 0, CALLBACK_EVENT) },
            "Could not open the default output",
        ) {
            unsafe {
                CloseHandle(event);
            }
            return Err(failure);
        }
        let blocks = Box::new(std::array::from_fn(|_| UnsafeCell::new([0; FRAMES])));
        let headers = Box::new(std::array::from_fn(|i| {
            UnsafeCell::new(WaveHeader {
                data: blocks[i].get().cast(),
                bytes: (FRAMES * 2) as u32,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: std::ptr::null_mut(),
                reserved: 0,
            })
        }));
        let mut output = Self { device, event, blocks, headers, prepared: 0 };
        for header in output.headers.iter_mut() {
            wave_result(
                unsafe { waveOutPrepareHeader(device, header.get(), HEADER_BYTES) },
                "Could not prepare an audio buffer",
            )?;
            output.prepared += 1;
        }
        Ok(output)
    }

    pub(super) fn wait(&self, index: usize) -> io::Result<()> {
        use std::{
            ptr::addr_of,
            time::{Duration, Instant},
        };
        const DONE: u32 = 1;
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            // Reset before inspecting WHDR_DONE so a later completion signals the event.
            if unsafe { ResetEvent(self.event) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let header = self.headers[index].get();
            if unsafe { addr_of!((*header).flags).read_volatile() } & DONE != 0 {
                return Ok(());
            }
            let remaining = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
            match unsafe { WaitForSingleObject(self.event, remaining) } {
                0 if remaining > 0 => {}
                0 | 0x102 => {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "Output stopped returning audio buffers"))
                }
                _ => return Err(io::Error::last_os_error()),
            }
        }
    }

    pub(super) fn block(&mut self, index: usize) -> &mut [i16] {
        // The mixer waits until the driver releases this slot before borrowing it.
        unsafe { &mut *self.blocks[index].get() }
    }

    pub(super) fn queue(&mut self, index: usize) -> io::Result<()> {
        wave_result(
            unsafe { waveOutWrite(self.device, self.headers[index].get(), HEADER_BYTES) },
            "Could not submit an audio buffer",
        )
    }
}

impl Drop for AudioDevice {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.device);
            for header in &mut self.headers[..self.prepared] {
                waveOutUnprepareHeader(self.device, header.get(), HEADER_BYTES);
            }
            if waveOutClose(self.device) == 0 {
                CloseHandle(self.event);
            } else {
                // A failed driver may still own these addresses and signal this event.
                // Keep that memory alive and let Windows reclaim it when the process exits.
                let buffers = std::mem::replace(
                    &mut self.blocks,
                    Box::new(std::array::from_fn(|_| UnsafeCell::new([0; FRAMES]))),
                );
                let headers = std::mem::replace(
                    &mut self.headers,
                    Box::new(std::array::from_fn(|_| UnsafeCell::new(std::mem::zeroed()))),
                );
                std::mem::forget(buffers);
                std::mem::forget(headers);
            }
        }
    }
}
