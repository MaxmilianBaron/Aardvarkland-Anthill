//! The Windows 7 channel uses stored ZIP members so a stock installation can
//! extract updates before .NET 4.5 and the system tar utility are available.
use crate::release_install::FILES;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    path::Path,
};

pub(super) fn extract(archive: &Path, stage: &Path) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid stored update archive");
    let mut zip = File::open(archive)?;
    let mut seen = [false; FILES.len()];
    loop {
        let mut signature = [0; 4];
        zip.read_exact(&mut signature)?;
        if &signature == b"PK\x01\x02" {
            break;
        }
        if &signature != b"PK\x03\x04" {
            return Err(invalid());
        }
        let mut header = [0; 26];
        zip.read_exact(&mut header)?;
        let word = |n| u16::from_le_bytes([header[n], header[n + 1]]);
        let size = u32::from_le_bytes(header[14..18].try_into().unwrap());
        if word(2) & !0x800 != 0
            || word(4) != 0
            || header[14..18] != header[18..22]
            || size > 128 * 1024 * 1024
            || word(22) > 128
        {
            return Err(invalid());
        }
        let mut name = vec![0; word(22) as usize];
        zip.read_exact(&mut name)?;
        let index = FILES.iter().position(|s| s.as_bytes() == name).ok_or_else(invalid)?;
        if seen[index] {
            return Err(invalid());
        }
        seen[index] = true;
        io::copy(&mut (&mut zip).take(word(24).into()), &mut io::sink())?;
        let mut out = OpenOptions::new().write(true).create_new(true).open(stage.join(FILES[index]))?;
        if io::copy(&mut (&mut zip).take(size.into()), &mut out)? != u64::from(size) {
            return Err(invalid());
        }
        out.sync_all()?;
    }
    if seen.iter().all(|seen| *seen) {
        Ok(())
    } else {
        Err(invalid())
    }
}
