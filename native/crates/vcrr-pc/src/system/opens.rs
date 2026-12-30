//! The engine's paths at the Windows file calls, and how its own files are read through Windows' cache (docs/PC_SYSTEM.md, "Files").
//!
//! It opens those it only reads past the cache, as is best on the console's drive. Here a second start, or a second load of the same things, then reads
//! them from the drive again. So such a file is opened without that wish, and Windows is told that it is read from front to back unless the engine says
//! otherwise. (`VCRR_FILES_BUFFERED=0`: as the engine asks. What comes by DirectStorage has its own files: `files.rs`.)
//!
//! From VCRR's `crates/vcrr-hle/src/modules/files/opens.rs` (GPL-3.0-or-later), there after upstream v0.6.3.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{GENERIC_ALL, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    self as fs, CreateFileW, FILE_APPEND_DATA, FILE_FLAG_NO_BUFFERING, FILE_FLAG_RANDOM_ACCESS, FILE_FLAG_SEQUENTIAL_SCAN, FILE_READ_DATA,
    FILE_WRITE_DATA, WIN32_FIND_DATAW,
};

use super::files::with_path;
use super::imports::Ours;

// The game forms search patterns, paths and sometimes both sides of a rename in its own buffers. Only the Windows calls see host paths.
macro_rules! one_path {
    ($ours:ident, $api:ident($($arg:ident: $ty:ty),*) -> $result:ty) => {
        unsafe extern "system" fn $ours(name: *const u16, $($arg: $ty),*) -> $result {
            // SAFETY: the arguments of this Windows call, with the translated name alive until it returns.
            unsafe { with_path(name, |name| fs::$api(name, $($arg),*)) }
        }
    };
}

one_path!(first, FindFirstFileW(data: *mut WIN32_FIND_DATAW) -> HANDLE);
one_path!(attributes, GetFileAttributesW() -> u32);
one_path!(details, GetFileAttributesExW(level: i32, data: *mut std::ffi::c_void) -> i32);
one_path!(set_attributes, SetFileAttributesW(flags: u32) -> i32);
one_path!(make_dir, CreateDirectoryW(security: *const SECURITY_ATTRIBUTES) -> i32);
one_path!(remove_dir, RemoveDirectoryW() -> i32);
one_path!(delete, DeleteFileW() -> i32);
one_path!(space, GetDiskFreeSpaceExW(available: *mut u64, total: *mut u64, free: *mut u64) -> i32);

unsafe extern "system" fn rename(from: *const u16, to: *const u16, flags: u32) -> i32 {
    // SAFETY: as above, with two paths (the second may be null).
    unsafe { with_path(from, |from| with_path(to, |to| fs::MoveFileExW(from, to, flags))) }
}

pub(super) fn imports() -> Vec<Ours> {
    const FILE: &str = "api-ms-win-core-file-l1-1-0.dll";
    let off = std::env::var("VCRR_FILES_BUFFERED").is_ok_and(|v| v == "0" || v.eq_ignore_ascii_case("off"));
    let create = if off { open::<false> as *const () } else { open::<true> as *const () };
    vec![
        (FILE, "CreateFileW", create as usize),
        (FILE, "FindFirstFileW", first as *const () as usize),
        (FILE, "GetFileAttributesW", attributes as *const () as usize),
        (FILE, "GetFileAttributesExW", details as *const () as usize),
        (FILE, "SetFileAttributesW", set_attributes as *const () as usize),
        (FILE, "CreateDirectoryW", make_dir as *const () as usize),
        (FILE, "RemoveDirectoryW", remove_dir as *const () as usize),
        (FILE, "DeleteFileW", delete as *const () as usize),
        (FILE, "GetDiskFreeSpaceExW", space as *const () as usize),
        ("api-ms-win-core-file-l2-1-0.dll", "MoveFileExW", rename as *const () as usize),
    ]
}

/// How a file is opened that the engine wants so.
fn cached(access: u32, how: u32) -> u32 {
    const ANY: u32 = 0x0200_0000;
    let reads = access & (GENERIC_READ | FILE_READ_DATA) != 0;
    let writes = access & (GENERIC_WRITE | GENERIC_ALL | ANY | FILE_WRITE_DATA | FILE_APPEND_DATA) != 0;
    if !reads || writes {
        return how;
    }
    let how = how & !FILE_FLAG_NO_BUFFERING;
    if how & FILE_FLAG_RANDOM_ACCESS != 0 { how } else { how | FILE_FLAG_SEQUENTIAL_SCAN }
}

unsafe extern "system" fn open<const BUFFERED: bool>(
    name: *const u16,
    access: u32,
    share: u32,
    security: *const SECURITY_ATTRIBUTES,
    make: u32,
    how: u32,
    like: HANDLE,
) -> HANDLE {
    static SAID: AtomicBool = AtomicBool::new(false);
    let given = if BUFFERED { cached(access, how) } else { how };
    if how & !given & FILE_FLAG_NO_BUFFERING != 0 && !SAID.swap(true, Relaxed) {
        tracing::info!("files: the engine reads files past Windows' cache; they go through it here (VCRR_FILES_BUFFERED=0: they do not)");
    }
    // SAFETY: as the engine asked, but for that.
    unsafe { with_path(name, |name| CreateFileW(name, access, share, security, make, given, like)) }
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::{Folder, mount_gallery, widened};
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_PATH_NOT_FOUND, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, OPEN_EXISTING, ReadFile};

    // The gallery (+28D1BE0) searches the whole root. An invalid handle means failure even on the first visit.
    fn gallery(root: &str) -> Vec<String> {
        let mut pattern = widened(root);
        pattern.pop();
        pattern.extend([u16::from(b'*'), 0]);
        assert!(pattern.len() <= 256);
        let mut photos = Vec::new();
        // SAFETY: a terminated pattern, room for one entry, and the search handle until FindClose.
        unsafe {
            let mut data = WIN32_FIND_DATAW::default();
            let found = first(pattern.as_ptr(), &mut data);
            assert_ne!(found, INVALID_HANDLE_VALUE, "{}", std::io::Error::last_os_error());
            loop {
                let end = data.cFileName.iter().position(|&word| word == 0).unwrap();
                let name = String::from_utf16(&data.cFileName[..end]).unwrap();
                if data.dwFileAttributes & fs::FILE_ATTRIBUTE_DIRECTORY == 0 && name.starts_with("GA") {
                    photos.push(name);
                }
                if fs::FindNextFileW(found, &mut data) == 0 {
                    assert_eq!(GetLastError(), ERROR_NO_MORE_FILES);
                    break;
                }
            }
            fs::FindClose(found);
        }
        photos
    }

    #[test]
    fn the_gallery_lists_an_empty_profile_then_reads_and_removes_a_photo() {
        // The mount table lives for the process. Keep the other file tests on their own drives.
        const CHILD: &str = "VCRR_TEST_GALLERY_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success() && log.contains("1 passed"), "{log}{}", String::from_utf8_lossy(&out.stderr));
            return;
        }
        let folder = Folder::new("gallery");
        let profile = folder.0.join("long profile_".repeat(10)).join("世界".repeat(64));
        for name in ["game", "temporary", "storage"] {
            std::fs::create_dir_all(profile.join(name)).unwrap();
        }
        let storage = profile.join("storage");
        assert!(storage.as_os_str().encode_wide().count() > 256);
        mount_gallery(&profile);

        let (mut bytes, mut used) = ([0xFF; 256], 0);
        assert!(super::super::title::folder(bytes.len(), bytes.as_mut_ptr(), &mut used).is_ok());
        let root = std::ffi::CStr::from_bytes_with_nul(&bytes[..used]).unwrap().to_str().unwrap();
        assert!(gallery(root).is_empty());
        let settings = widened(&format!("{root}settings"));
        let photo = widened(&format!("{root}/GA0001"));
        let other = widened(&format!("{root}GA0002"));
        // Existing files and directories on the two other drives are not part of the gallery.
        for (drive, name) in [("xg:", "game"), ("T:", "temporary")] {
            std::fs::write(profile.join(name).join("GA0003"), name).unwrap();
            let path = widened(&format!("{drive}/GA0003"));
            // SAFETY: a terminated path and space for its attributes.
            unsafe {
                let mut info = fs::WIN32_FILE_ATTRIBUTE_DATA::default();
                assert_ne!(details(path.as_ptr(), fs::GetFileExInfoStandard, (&raw mut info).cast()), 0, "{}", std::io::Error::last_os_error());
                assert_eq!(info.nFileSizeLow as usize, name.len());
            }
        }
        // SAFETY: the game's NUL-terminated paths and valid handles and buffers until each call returns.
        unsafe {
            let mut free = 0;
            assert_ne!(space(widened(root).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()), 0);
            assert_ne!(make_dir(settings.as_ptr(), std::ptr::null()), 0);
            let file = open::<false>(photo.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), fs::CREATE_NEW, 0, std::ptr::null_mut());
            assert_ne!(file, INVALID_HANDLE_VALUE);
            let mut n = 0;
            assert_ne!(fs::WriteFile(file, b"abc".as_ptr(), 3, &mut n, std::ptr::null_mut()), 0);
            CloseHandle(file);
            assert_eq!(std::fs::read(storage.join("GA0001")).unwrap(), b"abc");
            assert_eq!(gallery(root), ["GA0001"]);
            assert_ne!(rename(photo.as_ptr(), other.as_ptr(), 0), 0);
            assert_eq!(attributes(photo.as_ptr()), fs::INVALID_FILE_ATTRIBUTES);
            assert_eq!(GetLastError(), ERROR_FILE_NOT_FOUND);
            assert_ne!(set_attributes(other.as_ptr(), fs::FILE_ATTRIBUTE_NORMAL), 0);
            assert_ne!(attributes(other.as_ptr()), fs::INVALID_FILE_ATTRIBUTES);
            let file = open::<true>(other.as_ptr(), GENERIC_READ, FILE_SHARE_READ, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
            assert_ne!(file, INVALID_HANDLE_VALUE);
            let mut data = [0u8; 3];
            assert_ne!(ReadFile(file, data.as_mut_ptr(), 3, &mut n, std::ptr::null_mut()), 0);
            CloseHandle(file);
            assert_eq!((&data, n), (b"abc", 3));
            assert_ne!(delete(other.as_ptr()), 0);
            assert_ne!(remove_dir(settings.as_ptr()), 0);
            // A genuinely missing directory still fails. Only a successful empty search is an empty gallery.
            let missing = widened(&format!("{root}settings/*"));
            let mut data = WIN32_FIND_DATAW::default();
            assert_eq!(first(missing.as_ptr(), &mut data), INVALID_HANDLE_VALUE);
            assert_eq!(GetLastError(), ERROR_PATH_NOT_FOUND);
        }
        assert!(gallery(root).is_empty());
    }

    #[test]
    fn only_what_is_read_goes_through_the_cache() {
        const OVERLAPPED: u32 = 0x4000_0000;
        assert_eq!(cached(GENERIC_READ, FILE_FLAG_NO_BUFFERING | OVERLAPPED), FILE_FLAG_SEQUENTIAL_SCAN | OVERLAPPED);
        assert_eq!(cached(FILE_READ_DATA, FILE_FLAG_NO_BUFFERING | FILE_FLAG_RANDOM_ACCESS), FILE_FLAG_RANDOM_ACCESS);
        for access in [GENERIC_READ | GENERIC_WRITE, GENERIC_WRITE, GENERIC_ALL, 0, FILE_READ_DATA | FILE_APPEND_DATA] {
            assert_eq!(cached(access, FILE_FLAG_NO_BUFFERING), FILE_FLAG_NO_BUFFERING, "{access:#x}");
        }
    }

    #[test]
    fn a_file_is_opened_as_ever() {
        let path = std::env::temp_dir().join(format!("vcrr-opens-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: a file of the test's. (Past the cache a read of three bytes would be refused.)
        unsafe {
            let file = open::<true>(name.as_ptr(), GENERIC_READ, FILE_SHARE_READ, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_NO_BUFFERING, std::ptr::null_mut());
            assert_ne!(file, INVALID_HANDLE_VALUE);
            let (mut bytes, mut n) = ([0u8; 3], 0);
            assert!(ReadFile(file, bytes.as_mut_ptr().cast(), 3, &mut n, std::ptr::null_mut()) != 0 && n == 3 && &bytes == b"abc");
            CloseHandle(file);
        }
        std::fs::remove_file(path).unwrap();
    }
}
