use super::{MAX_FILE, PickError, PickResult, read_limited};
use std::{
    ffi::OsString,
    path::Path,
    process::{Command, Output},
};

#[cfg(target_os = "macos")]
fn dialog(animation: bool) -> std::io::Result<Output> {
    let types = if animation {
        r#"{"public.json"}"#
    } else {
        r#"{"public.png", "public.jpeg"}"#
    };
    Command::new("/usr/bin/osascript").args(["-e", &format!("try\nset p to choose file of type {types}\nreturn POSIX path of p\non error number -128\nreturn \"\"\nend try")]).output()
}

#[cfg(target_os = "windows")]
fn dialog(animation: bool) -> std::io::Result<Output> {
    let filter = if animation {
        "Animation|*.json"
    } else {
        "PNG, JPEG|*.png;*.jpg;*.jpeg"
    };
    Command::new("powershell.exe").args(["-NoProfile","-STA","-NonInteractive","-Command",
        &"[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); Add-Type -AssemblyName System.Windows.Forms; $d = [Windows.Forms.OpenFileDialog]::new(); $d.Filter='PNG, JPEG|*.png;*.jpg;*.jpeg'; if ($d.ShowDialog() -eq 'OK') { [Console]::Write($d.FileName) }".replace("PNG, JPEG|*.png;*.jpg;*.jpeg",filter)]).output()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn dialog(animation: bool) -> std::io::Result<Output> {
    match Command::new("zenity")
        .args([
            "--file-selection",
            if animation {
                "--file-filter=Animation | *.json"
            } else {
                "--file-filter=PNG, JPEG | *.png *.PNG *.jpg *.JPG *.jpeg *.JPEG"
            },
        ])
        .output()
    {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Command::new("kdialog")
            .args([
                "--getopenfilename",
                ".",
                if animation {
                    "*.json"
                } else {
                    "*.png *.jpg *.jpeg *.PNG *.JPG *.JPEG"
                },
            ])
            .output(),
        result => result,
    }
}

pub(super) fn pick() -> PickResult {
    pick_kind(false)
}
pub(super) fn pick_animation() -> PickResult {
    pick_kind(true)
}
fn pick_kind(animation: bool) -> PickResult {
    let output = dialog(animation).map_err(|_| PickError::Picker)?;
    if !output.status.success() {
        if output.status.code() == Some(1) && output.stderr.is_empty() {
            return Ok(None);
        }
        return Err(PickError::Picker);
    }
    let mut raw = output.stdout;
    if raw.last() == Some(&b'\n') {
        raw.pop();
        if raw.last() == Some(&b'\r') {
            raw.pop();
        }
    }
    if raw.is_empty() {
        return Ok(None);
    }
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(raw)
    };
    #[cfg(not(unix))]
    let path = OsString::from(String::from_utf8(raw).map_err(|_| PickError::File)?);
    read_limited(
        Path::new(&path),
        if animation {
            super::MAX_BYTES
        } else {
            MAX_FILE
        },
    )
    .map(Some)
    .map_err(|_| PickError::File)
}
