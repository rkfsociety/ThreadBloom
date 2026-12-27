use std::io::Read;
use thread_core::{solve, Level};

#[cfg(target_os = "android")]
pub static PENDING: std::sync::Mutex<Option<Level>> = std::sync::Mutex::new(None);

fn read_level(reader: impl Read) -> Option<Level> {
    const LIMIT: usize = 128 * 1024;
    let mut bytes = Vec::new();
    reader.take(LIMIT as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > LIMIT {
        return None;
    }
    let l: Level = serde_json::from_slice(&bytes).ok()?;
    if l.stitches.len() > 256
        || l.palette.len() > 6
        || l.obstacles.len() > 16
        || l.stitches.iter().any(|s| s.requires.len() > 16)
        || l.obstacles.iter().any(|o| o.unlock_after.len() > 16)
    {
        return None;
    }
    solve(&l, 4096)?;
    Some(l)
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_io_github_rkfsociety_threadbloom_ImportActivity_acceptLevel(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    fd: i32,
) -> u8 {
    use std::os::fd::FromRawFd;
    if fd < 0 {
        return 0;
    }
    // SAFETY: ParcelFileDescriptor.detachFd transfers sole ownership for this call.
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    let Some(level) = read_level(file) else {
        return 0;
    };
    let Ok(mut pending) = PENDING.lock() else {
        return 0;
    };
    *pending = Some(level);
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accept_only_bounded_solvable_documents() {
        for i in 0..thread_core::LEVEL_COUNT {
            let l = thread_core::builtin_level(i);
            assert!(read_level(&serde_json::to_vec(&l).unwrap()[..]).is_some());
        }
        let mut l = thread_core::builtin_level(3);
        l.columns = 1;
        l.rack = vec![3, 2, 1, 0];
        l.spool_capacity = 32;
        l.slots = 1;
        l.validate().unwrap();
        assert!(read_level(&serde_json::to_vec(&l).unwrap()[..]).is_none());
        assert!(read_level(&b"invalid"[..]).is_none());
        assert!(read_level(std::io::repeat(32)).is_none());
    }
}
