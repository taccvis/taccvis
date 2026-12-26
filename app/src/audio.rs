//! Audio model + maths, ported from the Python version: RBJ biquads (response curve / headroom),
//! Equalizer APO config text, and AutoEq / Equalizer APO import. Pure and cross-platform.
use std::f64::consts::PI;

pub const MAX_BANDS: usize = 16;
pub const BAND_FREQS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const CURVE_N: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Pk, Ls, Hs }

impl Kind {
    pub fn label(self) -> &'static str { match self { Kind::Pk => "PK", Kind::Ls => "LS", Kind::Hs => "HS" } }
    pub fn from_label(s: &str) -> Option<Kind> {
        match s { "PK" => Some(Kind::Pk), "LS" => Some(Kind::Ls), "HS" => Some(Kind::Hs), _ => None }
    }
    pub fn next(self) -> Kind { match self { Kind::Pk => Kind::Ls, Kind::Ls => Kind::Hs, Kind::Hs => Kind::Pk } }
    fn eapo(self) -> &'static str { match self { Kind::Pk => "PK", Kind::Ls => "LSC", Kind::Hs => "HSC" } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band { pub kind: Kind, pub f: f64, pub g: f64, pub q: f64 }

#[derive(Clone, Debug, PartialEq)]
pub struct Audio {
    pub enabled: bool,
    pub auto: bool,
    pub bands: Vec<Band>,
    pub preamp: f64,
    pub bass: f64,
    pub clarity: f64,
    pub width: f64,
    pub hp: f64,
    pub lp: f64,
}

pub fn default_bands(gains: &[f64; 10]) -> Vec<Band> {
    BAND_FREQS.iter().zip(gains).enumerate().map(|(i, (&f, &g))| {
        let kind = if i == 0 { Kind::Ls } else if i == 9 { Kind::Hs } else { Kind::Pk };
        Band { kind, f, g, q: if kind == Kind::Pk { 1.41 } else { 0.71 } }
    }).collect()
}

impl Default for Audio {
    fn default() -> Self {
        Audio { enabled: true, auto: true, bands: default_bands(&[0.0; 10]), preamp: 0.0, bass: 0.0,
                clarity: 0.0, width: 100.0, hp: 0.0, lp: 20000.0 }
    }
}

pub const PRESETS: [(&str, [f64; 10]); 6] = [
    ("Flat", [0.0; 10]),
    ("Bass boost", [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Vocal", [-2.0, -1.5, -1.0, 0.0, 1.5, 3.0, 3.5, 2.0, 0.0, -1.0]),
    ("Treble boost", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 5.0, 5.5]),
    ("Loudness", [5.0, 4.0, 2.0, 0.0, -1.0, -1.0, 0.0, 2.0, 4.0, 5.0]),
    ("Night (soft highs)", [1.0, 1.0, 0.5, 0.0, 0.0, -0.5, -1.5, -3.0, -4.0, -5.0]),
];

impl Audio {
    pub fn apply_preset(&mut self, gains: &[f64; 10]) {
        self.bands = default_bands(gains);
        self.preamp = 0.0; self.bass = 0.0; self.clarity = 0.0;
    }
    pub fn add_band(&mut self) {
        if self.bands.len() >= MAX_BANDS { return; }
        let f = match self.bands.last() { Some(b) => (b.f * 1.5).min(20000.0), None => 1000.0 };
        self.bands.push(Band { kind: Kind::Pk, f, g: 0.0, q: 1.41 });
        self.bands.sort_by(|a, b| a.f.partial_cmp(&b.f).unwrap());
    }
    pub fn remove_band(&mut self, i: usize) {
        if self.bands.len() > 1 && i < self.bands.len() { self.bands.remove(i); }
    }
}

pub fn freqs() -> Vec<f64> { (0..CURVE_N).map(|i| 20.0 * 1000f64.powf(i as f64 / (CURVE_N - 1) as f64)).collect() }

/// (type, fc, gain, q). Types are Equalizer APO names: PK LSC HSC HP LP.
pub type Filter = (&'static str, f64, f64, f64);

fn coeffs(t: &str, f: f64, gain: f64, q: f64, fs: f64) -> [f64; 6] {
    let a = 10f64.powf(gain / 40.0);
    let w0 = 2.0 * PI * f.min(fs * 0.49) / fs;
    let (s, c) = w0.sin_cos();
    let alpha = s / (2.0 * q.max(0.05));
    match t {
        "PK" => [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
        "LSC" | "HSC" => {
            let beta = 2.0 * a.sqrt() * alpha;
            if t == "LSC" {
                [a * ((a + 1.0) - (a - 1.0) * c + beta), 2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                 a * ((a + 1.0) - (a - 1.0) * c - beta), (a + 1.0) + (a - 1.0) * c + beta,
                 -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - beta]
            } else {
                [a * ((a + 1.0) + (a - 1.0) * c + beta), -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                 a * ((a + 1.0) + (a - 1.0) * c - beta), (a + 1.0) - (a - 1.0) * c + beta,
                 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - beta]
            }
        }
        "HP" => [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha],
        _ => [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha],
    }
}

pub fn response_db(filters: &[Filter]) -> Vec<f64> {
    let fs = 48000.0;
    let fr = freqs();
    let mut out = vec![0.0; fr.len()];
    for &(t, f, g, q) in filters {
        let [b0, b1, b2, a0, a1, a2] = coeffs(t, f, g, q, fs);
        for (i, &x) in fr.iter().enumerate() {
            let w = -2.0 * PI * x / fs;
            let (z1r, z1i) = (w.cos(), w.sin());
            let (z2r, z2i) = ((2.0 * w).cos(), (2.0 * w).sin());
            let nr = b0 + b1 * z1r + b2 * z2r;
            let ni = b1 * z1i + b2 * z2i;
            let dr = a0 + a1 * z1r + a2 * z2r;
            let di = a1 * z1i + a2 * z2i;
            let mag = ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt();
            out[i] += 20.0 * mag.max(1e-9).log10();
        }
    }
    out
}

pub fn effective_filters(a: &Audio) -> Vec<Filter> {
    let mut v: Vec<Filter> = Vec::new();
    if a.hp > 0.0 { v.push(("HP", a.hp, 0.0, 0.707)); }
    if a.lp < 20000.0 { v.push(("LP", a.lp, 0.0, 0.707)); }
    if a.bass > 0.0 { v.push(("LSC", 90.0, a.bass, 0.6)); }
    if a.clarity > 0.0 { v.push(("HSC", 6000.0, a.clarity, 0.6)); }
    for b in &a.bands {
        if b.g.abs() >= 0.05 { v.push((b.kind.eapo(), b.f, b.g, b.q)); }
    }
    v
}

/// (preamp to write, peak boost in dB)
pub fn total_preamp(a: &Audio) -> (f64, f64) {
    let fl = effective_filters(a);
    let peak = if fl.is_empty() { 0.0 } else { response_db(&fl).into_iter().fold(f64::MIN, f64::max) };
    let head = if a.auto { -peak.max(0.0) } else { 0.0 };
    (a.preamp + head, peak)
}

fn g(v: f64) -> String { // like Python's :g
    let s = format!("{:.6}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

pub fn body_lines(a: &Audio) -> Vec<String> {
    let mut l = Vec::new();
    let (pre, _) = total_preamp(a);
    if pre.abs() >= 0.05 { l.push(format!("Preamp: {:.1} dB", pre)); }
    for (n, (t, f, gain, q)) in effective_filters(a).into_iter().enumerate() {
        if t == "HP" || t == "LP" {
            l.push(format!("Filter {}: ON {} Fc {} Hz", n + 1, t, g(f)));
        } else {
            l.push(format!("Filter {}: ON {} Fc {} Hz Gain {:.1} dB Q {:.2}", n + 1, t, g(f), gain, q));
        }
    }
    let w = a.width / 100.0;
    if (w - 1.0).abs() > 0.01 {
        let (p, m) = ((1.0 + w) / 2.0, (1.0 - w) / 2.0);
        l.push(format!("Copy: L={:.3}*L+{:.3}*R R={:.3}*R+{:.3}*L", p, m, p, m));
    }
    l
}

pub fn config_text(a: &Audio) -> String {
    let mut s = String::from("# Taccvis - generated automatically; change settings in the app.\n");
    if !a.enabled {
        s.push_str("# Enhancer is switched off.\n");
        return s;
    }
    for l in body_lines(a) { s.push_str(&l); s.push('\n'); }
    s
}

/// Parse an Equalizer APO / AutoEq ParametricEQ text. Returns (preamp_db, bands).
pub fn parse_eapo(text: &str) -> (f64, Vec<Band>) {
    let mut pre = 0.0;
    let mut bands = Vec::new();
    for line in text.lines() {
        let tok: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ':').filter(|t| !t.is_empty()).collect();
        if tok.is_empty() { continue; }
        if tok[0].eq_ignore_ascii_case("preamp") {
            if let Some(v) = tok.get(1).and_then(|t| t.parse::<f64>().ok()) { pre = v; }
            continue;
        }
        if !tok[0].eq_ignore_ascii_case("filter") { continue; }
        let Some(on) = tok.iter().position(|t| t.eq_ignore_ascii_case("on")) else { continue };
        let kind = match tok.get(on + 1).map(|t| t.to_ascii_uppercase()).as_deref() {
            Some("PK") | Some("PEQ") | Some("MODAL") => Kind::Pk,
            Some("LS") | Some("LSC") => Kind::Ls,
            Some("HS") | Some("HSC") => Kind::Hs,
            _ => continue,
        };
        let after = |key: &str| -> Option<f64> {
            let i = tok.iter().position(|t| t.eq_ignore_ascii_case(key))?;
            tok.get(i + 1)?.parse().ok()
        };
        let (Some(f), Some(gain)) = (after("Fc"), after("Gain")) else { continue };
        let q = if let Some(q) = after("Q") { q } else if let Some(bw) = {
            let i = tok.iter().position(|t| t.eq_ignore_ascii_case("BW"));
            i.and_then(|i| tok.get(i + 2)).and_then(|t| t.parse::<f64>().ok())
        } {
            let p = 2f64.powf(bw);
            if p == 1.0 { continue; }
            p.sqrt() / (p - 1.0)
        } else if kind == Kind::Pk { 1.41 } else { 0.71 };
        bands.push(Band { kind, f: f.clamp(20.0, 20000.0), g: gain.clamp(-30.0, 30.0), q: q.clamp(0.1, 18.0) });
        if bands.len() >= MAX_BANDS { break; }
    }
    (pre, bands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_config_is_empty() {
        let c = config_text(&Audio::default());
        assert!(!c.contains("Filter") && !c.contains("Preamp"));
    }

    // Reference produced by the Python body_lines() for the same settings.
    #[test]
    fn matches_python_reference() {
        let mut a = Audio::default();
        a.apply_preset(&PRESETS[4].1);
        a.bass = 3.0; a.clarity = 2.0; a.width = 130.0; a.hp = 30.0; a.lp = 18000.0; a.preamp = -1.0;
        let want: [&str; 14] = include!("../tests/py_ref_audio.in");
        let got = body_lines(&a);
        assert_eq!(got.len(), want.len(), "{got:#?}");
        for (g, w) in got.iter().zip(want.iter()) {
            assert_eq!(g, w);
        }
    }

    #[test]
    fn import_roundtrip() {
        let txt = "Preamp: -4.5 dB\nFilter 1: ON PK Fc 100 Hz Gain 3.0 dB Q 1.00\nFilter 2: ON HSC Fc 8000 Hz Gain -2.0 dB Q 0.71\nFilter 3: ON PK Fc 1000 Hz Gain 1.0 dB BW Oct 1.0\n";
        let (pre, b) = parse_eapo(txt);
        assert_eq!(pre, -4.5);
        assert_eq!(b.len(), 3);
        assert_eq!(b[1].kind, Kind::Hs);
        assert!((b[2].q - 1.4142135).abs() < 1e-6); // sqrt(2)/(2-1)
    }
}
