use std::{ffi::CString, fs};

use super::{MAX_FILE, PickError, PickResult, read_limited};

unsafe extern "C" {
    fn omoba_pick_face_photo(destination: *const std::ffi::c_char) -> i32;
}

/// Called from the file-picker worker; the Swift bridge presents on the main queue.
pub(super) fn pick() -> PickResult {
    let nonce = getrandom::u64().map_err(|_| PickError::Picker)?;
    let path = std::env::temp_dir().join(format!("omoba-face-{nonce:016x}.png"));
    let cpath = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| PickError::Picker)?;
    // The C string stays alive until the synchronous worker operation returns.
    let status = unsafe { omoba_pick_face_photo(cpath.as_ptr()) };
    let result = match status {
        1 => read_limited(&path, MAX_FILE)
            .map(Some)
            .map_err(|_| PickError::File),
        0 => Ok(None),
        -2 => Err(PickError::File),
        _ => Err(PickError::Picker),
    };
    let _ = fs::remove_file(path);
    result
}
