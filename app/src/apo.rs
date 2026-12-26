//! Equalizer APO glue: find the config folder, check it is linked, write our file, one-time admin setup.
use std::path::PathBuf;

pub const NAME: &str = "taccvis.txt";
pub const URL: &str = "https://sourceforge.net/projects/equalizerapo/";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status { Missing, Setup, Ready }

#[cfg(any(windows, feature = "typecheck"))]
mod sys {
    use std::ffi::c_void;
    #[cfg_attr(windows, link(name = "advapi32"))]
    extern "system" {
        pub fn RegGetValueW(hkey: isize, sub: *const u16, val: *const u16, flags: u32, ty: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    }
    #[cfg_attr(windows, link(name = "shell32"))]
    extern "system" {
        pub fn ShellExecuteW(hwnd: *mut c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    pub fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
}

#[cfg(any(windows, feature = "typecheck"))]
fn registry_path() -> Option<PathBuf> {
    let sub = sys::w(r"SOFTWARE\EqualizerAPO");
    let val = sys::w("ConfigPath");
    let mut buf = vec![0u16; 520];
    let mut len = (buf.len() * 2) as u32;
    // HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY
    let r = unsafe { sys::RegGetValueW(0x8000_0002u32 as i32 as isize, sub.as_ptr(), val.as_ptr(), 0x2 | 0x1_0000, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) };
    if r != 0 { return None; }
    let n = (len as usize / 2).saturating_sub(1);
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}
#[cfg(not(any(windows, feature = "typecheck")))]
fn registry_path() -> Option<PathBuf> { None }

pub fn find_dir() -> Option<PathBuf> {
    if let Some(p) = registry_path() { if p.is_dir() { return Some(p); } }
    for var in ["ProgramW6432", "ProgramFiles"] {
        if let Ok(base) = std::env::var(var) {
            let p = PathBuf::from(base).join("EqualizerAPO").join("config");
            if p.is_dir() { return Some(p); }
        }
    }
    let p = PathBuf::from(r"C:\Program Files\EqualizerAPO\config");
    p.is_dir().then_some(p)
}

pub fn status(dir: &Option<PathBuf>) -> Status {
    let Some(d) = dir else { return Status::Missing };
    let linked = std::fs::read_to_string(d.join("config.txt")).map(|t| {
        t.lines().any(|l| {
            let l = l.trim().to_ascii_lowercase();
            l.strip_prefix("include").map(|r| r.trim_start().strip_prefix(':').map(|r| r.trim() == NAME).unwrap_or(false)).unwrap_or(false)
        })
    }).unwrap_or(false);
    // Read-only on purpose: this runs on a timer, and touching files in Equalizer APO's folder makes it reload.
    if linked { Status::Ready } else { Status::Setup }
}

/// Writes the config unless it is already identical (every write makes Equalizer APO reload).
pub fn write(dir: &Option<PathBuf>, text: &str) -> bool {
    let Some(d) = dir else { return false };
    let path = d.join(NAME);
    if std::fs::read_to_string(&path).map(|old| old == text).unwrap_or(false) { return true; }
    std::fs::write(path, text).is_ok()
}

/// One UAC prompt: let normal users edit the config folder and add our Include line.
#[cfg(any(windows, feature = "typecheck"))]
pub fn setup_admin(dir: &Option<PathBuf>) -> bool {
    let Some(d) = dir else { return false };
    let main = d.join("config.txt");
    let bat = std::env::temp_dir().join("taccvis_setup.bat");
    let script = format!(
        "@echo off\r\nicacls \"{d}\" /grant *S-1-5-32-545:(OI)(CI)M /T /C >nul\r\nfindstr /i /c:\"Include: {n}\" \"{m}\" >nul 2>&1\r\nif errorlevel 1 (\r\n  (echo.& echo Include: {n})>>\"{m}\"\r\n)\r\n",
        d = d.display(), n = NAME, m = main.display());
    if std::fs::write(&bat, script).is_err() { return false; }
    unsafe { sys::ShellExecuteW(std::ptr::null_mut(), sys::w("runas").as_ptr(), sys::w(&bat.to_string_lossy()).as_ptr(), std::ptr::null(), std::ptr::null(), 0) > 32 }
}
#[cfg(not(any(windows, feature = "typecheck")))]
pub fn setup_admin(_: &Option<PathBuf>) -> bool { false }

#[cfg(any(windows, feature = "typecheck"))]
pub fn open_url(url: &str) {
    unsafe { sys::ShellExecuteW(std::ptr::null_mut(), sys::w("open").as_ptr(), sys::w(url).as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
}
#[cfg(not(any(windows, feature = "typecheck")))]
pub fn open_url(_: &str) {}

/// Equalizer APO's own settings program, so users can tick their playback device.
pub fn configurator(dir: &Option<PathBuf>) -> Option<String> {
    let p = dir.as_ref()?.parent()?.join("Configurator.exe");
    p.is_file().then(|| p.to_string_lossy().into_owned())
}
