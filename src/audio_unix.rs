use super::{io, BLOCKS, FRAMES, RATE};
use std::{
    ffi::{c_int, c_void},
    ptr::NonNull,
};

extern "C" {
    fn anthill_sound_open(rate: c_int, frames: c_int) -> *mut c_void;
    fn anthill_sound_wait(device: *mut c_void, slot: c_int) -> c_int;
    fn anthill_sound_write(device: *mut c_void, slot: c_int, data: *const i16, count: c_int) -> c_int;
    fn anthill_sound_close(device: *mut c_void);
}

pub(super) struct AudioDevice {
    handle: NonNull<c_void>,
    samples: [[i16; FRAMES]; BLOCKS],
}

impl AudioDevice {
    pub(super) fn open() -> io::Result<Self> {
        let handle = NonNull::new(unsafe { anthill_sound_open(RATE as i32, FRAMES as i32) })
            .ok_or_else(|| io::Error::other("Could not open default audio output"))?;
        Ok(Self { handle, samples: [[0; FRAMES]; BLOCKS] })
    }
    pub(super) fn block(&mut self, slot: usize) -> &mut [i16] {
        &mut self.samples[slot]
    }
    pub(super) fn wait(&self, slot: usize) -> io::Result<()> {
        if unsafe { anthill_sound_wait(self.handle.as_ptr(), slot as i32) } != 0 {
            Ok(())
        } else {
            Err(io::Error::other("Audio output timed out"))
        }
    }
    pub(super) fn queue(&mut self, slot: usize) -> io::Result<()> {
        if unsafe { anthill_sound_write(self.handle.as_ptr(), slot as i32, self.samples[slot].as_ptr(), FRAMES as i32) }
            != 0
        {
            Ok(())
        } else {
            Err(io::Error::other("Could not submit audio to the default output"))
        }
    }
}

impl Drop for AudioDevice {
    fn drop(&mut self) {
        unsafe { anthill_sound_close(self.handle.as_ptr()) }
    }
}
