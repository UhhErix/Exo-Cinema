use std::path::PathBuf;

#[cfg(windows)]
pub(crate) fn path(url: &str, bucket: u32) -> Option<PathBuf> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let (_, suffix) = url.rsplit_once("/Items/")?;
    let (path, query) = suffix.split_once('?')?;
    let tag = query.split('&').find(|p| p.starts_with("tag="))?;
    let key = format!("/Items/{path}?{tag}#{bucket}");
    let mut hash = [0u8; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            key.as_ptr(),
            key.len().try_into().ok()?,
            hash.as_mut_ptr(),
            32,
        )
    };
    if status < 0 {
        return None;
    }
    let mut name = String::with_capacity(64);
    for b in hash {
        use std::fmt::Write;
        write!(name, "{b:02X}").ok()?;
    }
    Some(
        crate::window_placement::data_dir()?
            .join("cache/art")
            .join(name),
    )
}

#[cfg(not(windows))]
fn path(_: &str, _: u32) -> Option<PathBuf> {
    None
}

pub(super) fn read(url: &str, bucket: u32) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::time::{Duration, SystemTime};
    let path = path(url, bucket)?;
    let mut file = std::fs::File::open(&path).ok()?;
    let stale = file
        .metadata()
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .is_some_and(|age| age >= Duration::from_secs(1800));
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    if bytes.is_empty() {
        return None;
    }
    if stale && let Ok(writable) = std::fs::File::options().write(true).open(&path) {
        let _ = writable.set_modified(SystemTime::now());
    }
    Some(bytes)
}
