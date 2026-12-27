//! Saved settings: a small key=value text file in %APPDATA%\Taccvis\settings.txt (no extra dependencies).
//! Loading is forgiving: unknown / broken lines are ignored and every value is clamped to its slider range.
use crate::audio::{Audio, Band, Kind, MAX_BANDS};
use std::path::PathBuf;

/// Display sliders in file order, with their limits.
pub const DISP: [(&str, f64, f64, f64); 13] = [
    ("sat", 0.0, 500.0, 100.0), ("vib", -100.0, 100.0, 0.0), ("hue", -180.0, 180.0, 0.0),
    ("bri", -100.0, 100.0, 0.0), ("con", 0.0, 200.0, 100.0), ("gam", 0.5, 2.0, 1.0), ("temp", -100.0, 100.0, 0.0),
    ("hil", -100.0, 100.0, 0.0), ("sha", -100.0, 100.0, 0.0), ("blk", -100.0, 100.0, 0.0),
    ("wht", -100.0, 100.0, 0.0), ("sti", -100.0, 100.0, 0.0), ("hti", -100.0, 100.0, 0.0),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub found: bool, // a settings file existed
    pub disp: [f64; 13],
    pub mode: u8,
    pub tab: i32,
    pub audio: Audio,
    pub cur_disp: String,  // name of the last display profile used
    pub cur_audio: String, // name of the last audio profile used
}

impl Default for Settings {
    fn default() -> Self {
        let mut disp = [0.0; 13];
        for (i, d) in DISP.iter().enumerate() { disp[i] = d.3; }
        Settings { found: false, disp, mode: 0, tab: 0, audio: Audio::default(), cur_disp: String::new(), cur_audio: String::new() }
    }
}

pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Taccvis").join("settings.txt"))
}

pub fn disp_lines(d: &[f64; 13]) -> String {
    DISP.iter().enumerate().map(|(i, k)| format!("{}={}\n", k.0, d[i])).collect()
}

pub fn audio_lines(a: &Audio) -> String {
    let mut t = format!("audio.enabled={}\naudio.preamp={}\naudio.bass={}\naudio.clarity={}\naudio.width={}\naudio.hp={}\naudio.lp={}\n",
        a.enabled as u8, a.preamp, a.bass, a.clarity, a.width, a.hp, a.lp);
    for b in &a.bands { t.push_str(&format!("band={},{},{},{}\n", b.kind.label(), b.f, b.g, b.q)); }
    t
}

pub fn to_text(s: &Settings) -> String {
    let mut t = String::from("# Taccvis settings (edited by the app)\n");
    t.push_str(&disp_lines(&s.disp));
    t.push_str(&format!("mode={}\ntab={}\nprofile.display={}\nprofile.audio={}\n", s.mode, s.tab, s.cur_disp, s.cur_audio));
    t.push_str(&audio_lines(&s.audio));
    t
}

pub fn from_text(text: &str) -> Settings {
    let mut s = Settings::default();
    s.found = true;
    let mut bands: Vec<Band> = Vec::new();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let num = v.parse::<f64>().ok().filter(|x| x.is_finite());
        if let Some(i) = DISP.iter().position(|d| d.0 == k) {
            if let Some(n) = num { s.disp[i] = n.clamp(DISP[i].1, DISP[i].2); }
            continue;
        }
        match k {
            "mode" => if let Some(n) = num { s.mode = (n as i64).clamp(0, 2) as u8 },
            "tab" => if let Some(n) = num { s.tab = (n as i64).clamp(0, 2) as i32 },
            "profile.display" => s.cur_disp = v.to_string(),
            "profile.audio" => s.cur_audio = v.to_string(),
            "audio.enabled" => s.audio.enabled = v == "1",
            "audio.preamp" => if let Some(n) = num { s.audio.preamp = n.clamp(-20.0, 20.0) },
            "audio.bass" => if let Some(n) = num { s.audio.bass = n.clamp(0.0, 15.0) },
            "audio.clarity" => if let Some(n) = num { s.audio.clarity = n.clamp(0.0, 15.0) },
            "audio.width" => if let Some(n) = num { s.audio.width = n.clamp(0.0, 200.0) },
            "audio.hp" => if let Some(n) = num { s.audio.hp = n.clamp(0.0, 500.0) },
            "audio.lp" => if let Some(n) = num { s.audio.lp = n.clamp(1000.0, 20000.0) },
            "band" => {
                let p: Vec<&str> = v.split(',').map(|x| x.trim()).collect();
                if p.len() == 4 && bands.len() < MAX_BANDS {
                    if let (Some(kind), Ok(f), Ok(g), Ok(q)) = (Kind::from_label(p[0]), p[1].parse::<f64>(), p[2].parse::<f64>(), p[3].parse::<f64>()) {
                        if f.is_finite() && g.is_finite() && q.is_finite() {
                            bands.push(Band { kind, f: f.clamp(20.0, 20000.0), g: g.clamp(-30.0, 30.0), q: q.clamp(0.1, 18.0) });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !bands.is_empty() {
        bands.sort_by(|a, b| a.f.partial_cmp(&b.f).unwrap());
        s.audio.bands = bands;
    }
    s
}

pub fn load() -> Settings {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| from_text(&t)).unwrap_or_default()
}

/// Writes via a temp file + rename so a crash mid-write cannot leave a half file.
pub fn save(s: &Settings) -> bool {
    let Some(p) = path() else { return false };
    if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, to_text(s)).is_ok() && std::fs::rename(&tmp, &p).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.disp[0] = 130.0; s.disp[5] = 1.25; s.mode = 2; s.tab = 1;
        s.audio.enabled = false; s.audio.preamp = -2.5; s.audio.lp = 16000.0;
        s.audio.bands[3].g = 4.5; s.audio.add_band(); s.cur_disp = "Gaming".into(); s.cur_audio = "Warm".into();
        let back = from_text(&to_text(&s));
        assert_eq!(back.disp, s.disp);
        assert_eq!((back.mode, back.tab), (2, 1));
        assert_eq!(back.audio, s.audio);
        assert_eq!((back.cur_disp.as_str(), back.cur_audio.as_str()), ("Gaming", "Warm"));
    }

    #[test]
    fn garbage_is_clamped_or_ignored() {
        let s = from_text("sat=99999\nhue=abc\nband=XX,1,2,3\nnonsense\nmode=9\nband=PK,50000,99,0\n");
        assert_eq!(s.disp[0], 500.0);
        assert_eq!(s.disp[2], 0.0);
        assert_eq!(s.mode, 2);
        assert_eq!(s.audio.bands.len(), 1);
        assert_eq!(s.audio.bands[0].f, 20000.0);
        assert_eq!(s.audio.bands[0].g, 30.0);
    }
}
