//! Windows display layer: per-monitor gamma ramps (gdi32) and the full-screen colour matrix (Magnification API).
//! Hand-written FFI, so there is no dependency on the `windows` crate.
//! Compiles on Windows; on other systems it only builds with `--features typecheck` (type-check only, never run).
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

use crate::fx::{self, Fine, Mat, Ramp};
use std::ffi::c_void;

type HDC = *mut c_void;
type BOOL = i32;

#[repr(C)]
struct DISPLAY_DEVICEW {
    cb: u32,
    device_name: [u16; 32],
    device_string: [u16; 128],
    state_flags: u32,
    device_id: [u16; 128],
    device_key: [u16; 128],
}

#[repr(C)]
struct MAGCOLOREFFECT {
    transform: [[f32; 5]; 5],
}

#[cfg_attr(windows, link(name = "gdi32"))]
extern "system" {
    fn CreateDCW(driver: *const u16, device: *const u16, port: *const u16, init: *const c_void) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn SetDeviceGammaRamp(hdc: HDC, ramp: *const c_void) -> BOOL;
    fn GetDeviceGammaRamp(hdc: HDC, ramp: *mut c_void) -> BOOL;
}
#[cfg_attr(windows, link(name = "user32"))]
extern "system" {
    fn EnumDisplayDevicesW(device: *const u16, index: u32, dd: *mut DISPLAY_DEVICEW, flags: u32) -> BOOL;
    fn GetDC(hwnd: *mut c_void) -> HDC;
    fn ReleaseDC(hwnd: *mut c_void, hdc: HDC) -> i32;
}
#[cfg_attr(windows, link(name = "magnification"))]
extern "system" {
    fn MagInitialize() -> BOOL;
    fn MagUninitialize() -> BOOL;
    fn MagSetFullscreenColorEffect(effect: *const MAGCOLOREFFECT) -> BOOL;
}

const ACTIVE: u32 = 0x1; // DISPLAY_DEVICE_ATTACHED_TO_DESKTOP
const PRIMARY: u32 = 0x4;
const FRACTIONS: [f64; 7] = [1.0, 0.85, 0.7, 0.55, 0.4, 0.25, 0.1];

struct Monitor {
    name: [u16; 32],
    primary: bool,
    gpu: String,
}

fn monitors() -> Vec<Monitor> {
    let mut out = Vec::new();
    for i in 0..16 {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.state_flags & ACTIVE != 0 {
            let end = dd.device_string.iter().position(|&c| c == 0).unwrap_or(dd.device_string.len());
            out.push(Monitor { name: dd.device_name, primary: dd.state_flags & PRIMARY != 0, gpu: String::from_utf16_lossy(&dd.device_string[..end]) });
        }
    }
    out
}

fn flat(r: &Ramp) -> Vec<u16> {
    r.iter().flat_map(|c| c.iter().copied()).collect()
}

/// Set a ramp on one device context and read it back to make sure Windows really kept it.
unsafe fn set_verified(dc: HDC, r: &Ramp) -> bool {
    let buf = flat(r);
    if SetDeviceGammaRamp(dc, buf.as_ptr() as *const c_void) == 0 {
        return false;
    }
    let mut back = vec![0u16; 768];
    if GetDeviceGammaRamp(dc, back.as_mut_ptr() as *mut c_void) == 0 {
        return true; // cannot verify, trust the Set
    }
    // compare a few samples with a tolerance (drivers round)
    [32usize, 128, 224].iter().all(|&i| {
        (0..3).all(|ch| (back[ch * 256 + i] as i32 - buf[ch * 256 + i] as i32).abs() <= 1024)
    })
}

/// Try the ramp at decreasing strength until Windows accepts it. Returns the accepted fraction (0 = rejected).
fn try_ramp(mon: &Monitor, target: &Ramp) -> f64 {
    for &t in FRACTIONS.iter() {
        let r = fx::lerp_ramp(target, t);
        unsafe {
            let dc = CreateDCW(std::ptr::null(), mon.name.as_ptr(), std::ptr::null(), std::ptr::null());
            let mut ok = false;
            if !dc.is_null() {
                ok = set_verified(dc, &r);
                DeleteDC(dc);
            }
            if !ok && mon.primary {
                let desk = GetDC(std::ptr::null_mut());
                if !desk.is_null() {
                    ok = set_verified(desk, &r);
                    ReleaseDC(std::ptr::null_mut(), desk);
                }
            }
            if ok {
                return t;
            }
        }
    }
    0.0
}

/// Current value of the green channel at index 128 on this monitor (None if it cannot be read).
fn probe(mon: &Monitor) -> Option<u16> {
    unsafe {
        let dc = CreateDCW(std::ptr::null(), mon.name.as_ptr(), std::ptr::null(), std::ptr::null());
        if dc.is_null() { return None; }
        let mut back = vec![0u16; 768];
        let ok = GetDeviceGammaRamp(dc, back.as_mut_ptr() as *mut c_void) != 0;
        DeleteDC(dc);
        ok.then(|| back[256 + 128])
    }
}

fn set_matrix(m: &Mat) -> bool {
    let mut e = MAGCOLOREFFECT { transform: [[0.0; 5]; 5] };
    for i in 0..5 {
        for j in 0..5 {
            e.transform[i][j] = m[i][j] as f32;
        }
    }
    unsafe { MagSetFullscreenColorEffect(&e) != 0 }
}

/// Names of the graphics adapters Windows reports (e.g. "NVIDIA GeForce RTX 4070"), without duplicates.
pub fn gpus() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in 0..16 {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) } == 0 {
            break;
        }
        let n = dd.device_string.iter().position(|&c| c == 0).unwrap_or(dd.device_string.len());
        let name = String::from_utf16_lossy(&dd.device_string[..n]);
        if !name.is_empty() && !name.to_lowercase().contains("basic") && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

pub struct Engine {
    mag: bool,
    last: Option<(f64, f64, f64, Fine)>,
    expect: Option<u16>, // what the primary monitor's ramp should read back as
}

impl Engine {
    pub fn new() -> Self {
        Engine { mag: unsafe { MagInitialize() != 0 }, last: None, expect: None }
    }

    /// Apply everything. Returns a short status line for the UI.
    pub fn apply(&mut self, sat: f64, vib: f64, hue: f64, fine: &Fine) -> String {
        let neutral_fine = *fine == Fine::default();
        let target = fx::gamma_ramp(fine);
        let mut worst = 1.0f64;
        let mut prim = 0.0f64;
        for m in monitors() {
            let t = try_ramp(&m, &target);
            if m.primary { prim = t; }
            worst = worst.min(t);
        }
        self.last = Some((sat, vib, hue, *fine));
        self.expect = (prim > 0.0).then(|| fx::lerp_ramp(&target, prim)[1][128]);
        let ramp_ok = worst >= 0.3;
        let mut cm = fx::color_matrix(sat, vib, hue);
        let mut note = String::new();
        if !ramp_ok && !neutral_fine {
            // Windows refuses ramps: do the tone curve through the colour matrix instead.
            cm = fx::mul(&fx::tone_matrix(fine), &cm);
            note = "gamma ramp blocked, using matrix fallback".to_string();
        } else if worst < 1.0 {
            note = format!("Windows limited the ramp to {:.0}%", worst * 100.0);
        }
        if self.mag {
            set_matrix(&cm);
        } else {
            note = "Magnification API unavailable".to_string();
        }
        note
    }

    /// Names of the graphics adapters, plus a note when an NVIDIA card is present.
    pub fn gpus(&self) -> String {
        let mut names: Vec<String> = Vec::new();
        for m in monitors() {
            if !m.gpu.is_empty() && !names.contains(&m.gpu) { names.push(m.gpu); }
        }
        let mut out = names.join(", ");
        if names.iter().any(|n| n.to_ascii_uppercase().contains("NVIDIA")) {
            out.push_str("  (NVIDIA: colours are re-applied automatically if the driver resets them)");
        }
        out
    }

    /// Drivers (NVIDIA especially) reset gamma ramps after a mode change, a game exiting or a control-panel
    /// change. Call this on a timer: if the primary monitor's ramp no longer reads back as ours, apply again.
    pub fn reassert(&mut self) -> Option<String> {
        let (sat, vib, hue, fine) = self.last?;
        let want = self.expect?;
        let prim = monitors().into_iter().find(|m| m.primary)?;
        let now = probe(&prim)?;
        if (now as i32 - want as i32).abs() > 2048 {
            return Some(format!("re-applied after the driver reset the colours. {}", self.apply(sat, vib, hue, &fine)));
        }
        None
    }

    pub fn reset_all(&mut self) {
        let id = fx::gamma_ramp(&Fine::default());
        for m in monitors() {
            try_ramp(&m, &id);
        }
        if self.mag {
            set_matrix(&fx::ident());
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.reset_all();
        if self.mag {
            unsafe { MagUninitialize() };
        }
    }
}
