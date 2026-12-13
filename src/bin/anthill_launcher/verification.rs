use std::ffi::c_void;
use std::io;

const PUBLIC_KEY: &[u8] = include_bytes!("../../../assets/update-rsa-public.bin");
pub const SIGNATURE_BYTES: u64 = 384;
pub const MANIFEST_BYTES: u64 = 128;
pub const MAX_PACKAGE_BYTES: u64 = 128 * 1024 * 1024;
const SHA256: &[u16] = &[83, 72, 65, 50, 53, 54, 0];
const RSA: &[u16] = &[82, 83, 65, 0];
const RSA_PUBLIC_BLOB: &[u16] = &[82, 83, 65, 80, 85, 66, 76, 73, 67, 66, 76, 79, 66, 0];

type Handle = *mut c_void;

#[repr(C)]
struct Padding {
    algorithm: *const u16,
}

#[link(name = "bcrypt")]
extern "system" {
    fn BCryptOpenAlgorithmProvider(
        handle: *mut Handle,
        algorithm: *const u16,
        implementation: *const u16,
        flags: u32,
    ) -> i32;
    fn BCryptCloseAlgorithmProvider(handle: Handle, flags: u32) -> i32;
    fn BCryptCreateHash(
        algorithm: Handle,
        handle: *mut Handle,
        object: *mut u8,
        object_size: u32,
        secret: *const u8,
        secret_size: u32,
        flags: u32,
    ) -> i32;
    fn BCryptHashData(handle: Handle, data: *const u8, length: u32, flags: u32) -> i32;
    fn BCryptFinishHash(handle: Handle, output: *mut u8, size: u32, flags: u32) -> i32;
    fn BCryptDestroyHash(handle: Handle) -> i32;
    fn BCryptImportKeyPair(
        algorithm: Handle,
        import_key: Handle,
        blob_type: *const u16,
        key: *mut Handle,
        blob: *const u8,
        blob_size: u32,
        flags: u32,
    ) -> i32;
    fn BCryptDestroyKey(key: Handle) -> i32;
    fn BCryptVerifySignature(
        key: Handle,
        padding: *const Padding,
        digest: *const u8,
        digest_size: u32,
        signature: *const u8,
        signature_size: u32,
        flags: u32,
    ) -> i32;
}

fn check(status: i32, operation: &str) -> io::Result<()> {
    if status < 0 {
        Err(io::Error::other(format!("{operation} ({status:#010x})")))
    } else {
        Ok(())
    }
}

struct Algorithm(Handle);

impl Algorithm {
    fn open(name: &[u16]) -> io::Result<Self> {
        let mut handle = std::ptr::null_mut();
        check(
            unsafe { BCryptOpenAlgorithmProvider(&mut handle, name.as_ptr(), std::ptr::null(), 0) },
            "Could not open Windows cryptography provider",
        )?;
        Ok(Self(handle))
    }
}

impl Drop for Algorithm {
    fn drop(&mut self) {
        unsafe {
            BCryptCloseAlgorithmProvider(self.0, 0);
        }
    }
}

struct Key(Handle);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            BCryptDestroyKey(self.0);
        }
    }
}

pub fn hash(bytes: &[u8]) -> io::Result<[u8; 32]> {
    let length = u32::try_from(bytes.len()).map_err(|_| io::Error::other("File exceeds supported size"))?;
    let algorithm = Algorithm::open(SHA256)?;
    let mut digest = [0; 32];
    let mut handle = std::ptr::null_mut();
    check(
        unsafe { BCryptCreateHash(algorithm.0, &mut handle, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) },
        "Could not start SHA-256",
    )?;
    let result =
        check(unsafe { BCryptHashData(handle, bytes.as_ptr(), length, 0) }, "Could not hash data").and_then(|()| {
            check(
                unsafe { BCryptFinishHash(handle, digest.as_mut_ptr(), digest.len() as u32, 0) },
                "Could not finish SHA-256",
            )
        });
    unsafe {
        BCryptDestroyHash(handle);
    }
    result?;
    Ok(digest)
}

pub fn manifest<'a>(bytes: &'a [u8], signature: &[u8]) -> io::Result<(&'a str, [u8; 32])> {
    if bytes.len() as u64 > MANIFEST_BYTES || signature.len() as u64 != SIGNATURE_BYTES {
        return Err(io::Error::other("Invalid update metadata size"));
    }
    let algorithm = Algorithm::open(RSA)?;
    let mut key = std::ptr::null_mut();
    check(
        unsafe {
            BCryptImportKeyPair(
                algorithm.0,
                std::ptr::null_mut(),
                RSA_PUBLIC_BLOB.as_ptr(),
                &mut key,
                PUBLIC_KEY.as_ptr(),
                PUBLIC_KEY.len() as u32,
                0,
            )
        },
        "Could not import update verification key",
    )?;
    let key = Key(key);
    let digest = hash(bytes)?;
    let padding = Padding { algorithm: SHA256.as_ptr() };
    const PKCS1: u32 = 2;
    check(
        unsafe {
            BCryptVerifySignature(
                key.0,
                &padding,
                digest.as_ptr(),
                digest.len() as u32,
                signature.as_ptr(),
                signature.len() as u32,
                PKCS1,
            )
        },
        "Update signature was not valid",
    )?;
    parse_manifest(bytes).ok_or_else(|| io::Error::other("Invalid signed update manifest"))
}

fn parse_manifest(bytes: &[u8]) -> Option<(&str, [u8; 32])> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    if lines.next()? != crate::release_install::PROTOCOL {
        return None;
    }
    let tag = lines.next()?;
    crate::release_install::parse_version(tag)?;
    let checksum = lines.next()?.as_bytes();
    if checksum.len() != 64 || lines.next().is_some() {
        return None;
    }
    let mut digest = [0; 32];
    for (hex, byte) in checksum.chunks_exact(2).zip(&mut digest) {
        let nibble = |digit: u8| char::from(digit).to_digit(16).map(|value| value as u8);
        *byte = (nibble(hex[0])? << 4) | nibble(hex[1])?;
    }
    Some((tag, digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_sha256_matches_the_known_digest() -> io::Result<()> {
        let expected = parse_manifest(
            format!(
                "{}\nv1.0.0\nba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
                crate::release_install::PROTOCOL
            )
            .as_bytes(),
        )
        .unwrap()
        .1;
        assert_eq!(hash(b"abc")?, expected);
        Ok(())
    }

    #[test]
    fn rejects_unsigned_or_ambiguous_metadata() {
        let bytes = b"anthill-update-2\nv1.0.0\nba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n";
        assert!(manifest(bytes, &[0; 384]).is_err());
        assert!(parse_manifest(b"anthill-update-2\nv1.0.+0\n00\n").is_none());
    }
}
