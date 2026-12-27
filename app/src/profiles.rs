//! Named profiles for Display and Audio, kept in %APPDATA%\Taccvis\profiles.txt.
//! Each profile is a block `[display] Name` / `[audio] Name` followed by the same key=value lines the
//! settings file uses, so parsing and clamping are shared with settings.rs.
use crate::audio::Audio;
use crate::settings::{self, Settings};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profiles {
    pub display: Vec<(String, [f64; 13])>,
    pub audio: Vec<(String, Audio)>,
}

pub fn path() -> Option<PathBuf> { settings::path().map(|p| p.with_file_name("profiles.txt")) }

/// Trim, strip control characters / brackets, cap the length. None if nothing is left.
pub fn clean_name(raw: &str) -> Option<String> {
    let n: String = raw.chars().filter(|c| !c.is_control() && *c != '[' && *c != ']').collect();
    let n: String = n.trim().chars().take(24).collect();
    (!n.is_empty()).then_some(n)
}

impl Profiles {
    pub fn display_names(&self) -> Vec<String> { self.display.iter().map(|p| p.0.clone()).collect() }
    pub fn audio_names(&self) -> Vec<String> { self.audio.iter().map(|p| p.0.clone()).collect() }

    pub fn upsert_display(&mut self, name: &str, vals: [f64; 13]) {
        match self.display.iter_mut().find(|p| p.0 == name) {
            Some(p) => p.1 = vals,
            None => self.display.push((name.to_string(), vals)),
        }
    }
    pub fn upsert_audio(&mut self, name: &str, a: &Audio) {
        match self.audio.iter_mut().find(|p| p.0 == name) {
            Some(p) => p.1 = a.clone(),
            None => self.audio.push((name.to_string(), a.clone())),
        }
    }
    pub fn remove_display(&mut self, name: &str) { self.display.retain(|p| p.0 != name); }
    pub fn remove_audio(&mut self, name: &str) { self.audio.retain(|p| p.0 != name); }

    pub fn to_text(&self) -> String {
        let mut t = String::from("# Taccvis profiles (edited by the app)\n");
        for (n, d) in &self.display { t.push_str(&format!("[display] {}\n{}", n, settings::disp_lines(d))); }
        for (n, a) in &self.audio { t.push_str(&format!("[audio] {}\n{}", n, settings::audio_lines(a))); }
        t
    }

    pub fn from_text(text: &str) -> Profiles {
        let mut out = Profiles::default();
        let mut blocks: Vec<(bool, String, String)> = Vec::new(); // (is_display, name, body)
        for line in text.lines() {
            let l = line.trim_end();
            let head = l.strip_prefix("[display]").map(|n| (true, n)).or_else(|| l.strip_prefix("[audio]").map(|n| (false, n)));
            if let Some((is_d, n)) = head {
                if let Some(name) = clean_name(n) { blocks.push((is_d, name, String::new())); } else { blocks.push((is_d, String::new(), String::new())); }
            } else if let Some(b) = blocks.last_mut() {
                b.2.push_str(l); b.2.push('\n');
            }
        }
        for (is_d, name, body) in blocks {
            if name.is_empty() { continue; }
            let s = settings::from_text(&body);
            if is_d { out.upsert_display(&name, s.disp); } else { out.upsert_audio(&name, &s.audio); }
        }
        out
    }

    pub fn load() -> Profiles {
        path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Profiles::from_text(&t)).unwrap_or_default()
    }

    pub fn save(&self) -> bool {
        let Some(p) = path() else { return false };
        if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, self.to_text()).is_ok() && std::fs::rename(&tmp, &p).is_ok()
    }
}

/// Settings -> display values helper for callers that only have a Settings.
#[allow(dead_code)]
pub fn disp_of(s: &Settings) -> [f64; 13] { s.disp }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_upsert() {
        let mut p = Profiles::default();
        let mut d = Settings::default().disp; d[0] = 180.0; d[5] = 0.8;
        p.upsert_display("Gaming", d);
        let mut a = Audio::default(); a.bass = 4.0; a.bands[2].g = 3.5;
        p.upsert_audio("Warm", &a);
        d[0] = 220.0; p.upsert_display("Gaming", d); // replaces, does not duplicate
        assert_eq!(p.display.len(), 1);
        let back = Profiles::from_text(&p.to_text());
        assert_eq!(back, p);
        let mut p2 = back.clone(); p2.remove_audio("Warm");
        assert!(p2.audio.is_empty() && !p2.display.is_empty());
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  [Evil]\n name  ").as_deref(), Some("Evil name"));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"x".repeat(60)).unwrap().len(), 24);
    }
}
