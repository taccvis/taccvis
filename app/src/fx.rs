//! Colour maths, ported 1:1 from the Python version: colour matrix (saturation / vibrance / hue) and the
//! per-channel tone curve (contrast, brightness, temperature, gamma, shadows, highlights, blacks, whites, tints).
//! Pure functions, no Windows calls, so they are unit-tested on any OS.

pub type Mat = [[f64; 5]; 5];
pub type Ramp = [[u16; 256]; 3];

const WR: f64 = 0.2126;
const WG: f64 = 0.7152;
const WB: f64 = 0.0722;

pub fn ident() -> Mat {
    let mut m = [[0.0; 5]; 5];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut r = [[0.0; 5]; 5];
    for i in 0..5 {
        for j in 0..5 {
            r[i][j] = (0..5).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    r
}

fn sat_matrix(s: f64) -> Mat {
    let mut m = ident();
    let w = [WR, WG, WB];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = (1.0 - s) * w[i] + if i == j { s } else { 0.0 };
        }
    }
    m
}

fn hue_matrix(deg: f64) -> Mat {
    let a = deg.to_radians();
    let (s, c) = a.sin_cos();
    let (lr, lg, lb) = (0.213, 0.715, 0.072);
    let col = [
        [lr + c * (1.0 - lr) - s * lr, lg - c * lg - s * lg, lb - c * lb + s * (1.0 - lb)],
        [lr - c * lr + s * 0.143, lg + c * (1.0 - lg) + s * 0.140, lb - c * lb - s * 0.283],
        [lr - c * lr - s * (1.0 - lr), lg - c * lg + s * lg, lb + c * (1.0 - lb) + s * lb],
    ];
    let mut m = ident();
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = col[j][i]; // transposed: Magnification multiplies row vectors
        }
    }
    m
}

/// Saturation (%), vibrance (-100..100, treated as extra saturation), hue (degrees).
pub fn color_matrix(sat: f64, vib: f64, hue: f64) -> Mat {
    let s = (sat / 100.0).max(0.0) * (1.0 + vib / 100.0 * 0.5).max(0.0);
    mul(&sat_matrix(s), &hue_matrix(hue))
}

/// The ten "fine tune" values (the ones that live in the per-monitor gamma ramp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fine {
    pub con: f64,
    pub bri: f64,
    pub temp: f64,
    pub gam: f64,
    pub hil: f64,
    pub sha: f64,
    pub blk: f64,
    pub wht: f64,
    pub sti: f64,
    pub hti: f64,
}

impl Default for Fine {
    fn default() -> Self {
        Fine { con: 100.0, bri: 0.0, temp: 0.0, gam: 1.0, hil: 0.0, sha: 0.0, blk: 0.0, wht: 0.0, sti: 0.0, hti: 0.0 }
    }
}

/// Unclipped tone curve per channel (0..1 nominal).
fn curve(f: &Fine) -> [[f64; 256]; 3] {
    let c = f.con / 100.0;
    let off = f.bri / 200.0;
    let t = f.temp / 100.0;
    let gains = [
        (1.0 - 0.35 * (-t).max(0.0)).max(0.0),
        (1.0 - 0.12 * t.abs()).max(0.0),
        (1.0 - 0.35 * t.max(0.0)).max(0.0),
    ];
    let bp = -f.blk / 100.0 * 0.10;
    let wp = 1.0 - f.wht / 100.0 * 0.10;
    let inv_g = 1.0 / f.gam.max(0.1);
    let span = (wp - bp).max(0.2);
    let mut xs = [0.0f64; 256];
    for (i, slot) in xs.iter_mut().enumerate() {
        let mut x = ((i as f64 / 255.0 - bp) / span).clamp(0.0, 1.0);
        x += f.sha / 100.0 * 0.2 * (6.75 * x * (1.0 - x).powi(2)) + f.hil / 100.0 * 0.2 * (6.75 * x * x * (1.0 - x));
        *slot = x.clamp(0.0, 1.0).powf(inv_g);
    }
    let mut out = [[0.0f64; 256]; 3];
    for (ch, g) in gains.iter().enumerate() {
        let sign = match ch {
            0 => 1.0,
            2 => -1.0,
            _ => 0.0,
        };
        for (i, x) in xs.iter().enumerate() {
            let mut y = ((x - 0.5) * c + 0.5 + off) * g;
            if sign != 0.0 {
                y += sign * 0.06 * (f.sti / 100.0 * (1.0 - x).powi(2) + f.hti / 100.0 * x * x);
            }
            out[ch][i] = y;
        }
    }
    out
}

/// 3 x 256 gamma ramp (16-bit), clipped and forced to be non-decreasing (Windows insists on that).
pub fn gamma_ramp(f: &Fine) -> Ramp {
    let raw = curve(f);
    let mut out = [[0u16; 256]; 3];
    for ch in 0..3 {
        let mut prev = 0.0f64;
        for i in 0..256 {
            let y = raw[ch][i].clamp(0.0, 1.0).max(prev);
            prev = y;
            out[ch][i] = (y * 65535.0).round() as u16;
        }
    }
    out
}

/// Fallback when Windows blocks gamma ramps: the same curve as a straight line per channel (gain + offset),
/// which the colour matrix can do. Exact for brightness / contrast / temperature / blacks / whites,
/// approximate for gamma, shadows, highlights and the tints.
pub fn tone_matrix(f: &Fine) -> Mat {
    let raw = curve(f);
    let mut m = ident();
    let mx = 0.5;
    let xs: Vec<f64> = (0..256).map(|i| i as f64 / 255.0).collect();
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    for ch in 0..3 {
        let my: f64 = raw[ch].iter().sum::<f64>() / 256.0;
        let a: f64 = xs.iter().zip(raw[ch].iter()).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / sxx;
        m[ch][ch] = a.max(0.0);
        m[4][ch] = my - a * mx;
    }
    m
}

/// `t` = 0 gives the identity ramp, 1 gives `target`.
pub fn lerp_ramp(target: &Ramp, t: f64) -> Ramp {
    let mut out = [[0u16; 256]; 3];
    for ch in 0..3 {
        for i in 0..256 {
            let id = (i * 257) as f64;
            out[ch][i] = (id + (target[ch][i] as f64 - id) * t).round() as u16;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_identity() {
        let r = gamma_ramp(&Fine::default());
        for i in 0..256 {
            assert!((r[1][i] as i32 - (i * 257) as i32).abs() <= 1, "i={i} got {}", r[1][i]);
        }
        let m = tone_matrix(&Fine::default());
        for c in 0..3 {
            assert!((m[c][c] - 1.0).abs() < 1e-9 && m[4][c].abs() < 1e-9);
        }
        let cm = color_matrix(100.0, 0.0, 0.0);
        for i in 0..5 {
            for j in 0..5 {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((cm[i][j] - want).abs() < 1e-3, "[{i}][{j}] = {}", cm[i][j]);
            }
        }
    }

    // Reference values produced by the Python implementation (gamma_ramp / tone_matrix in FlakksUtils.pyw).
    #[test]
    fn matches_python_reference() {
        let f = Fine { con: 110.0, bri: 5.0, temp: 20.0, gam: 1.2, hil: 10.0, sha: 10.0, blk: 5.0, wht: 5.0, sti: 10.0, hti: 10.0 };
        let r = gamma_ramp(&f);
        let want: [(usize, usize, i32); 6] = include!("../tests/py_ref_ramp.in");
        for (ch, i, v) in want {
            assert!((r[ch][i] as i32 - v).abs() <= 1, "ch{ch} i{i}: {} vs {v}", r[ch][i]);
        }
        let m = tone_matrix(&f);
        let wm: [(usize, f64, f64); 3] = include!("../tests/py_ref_tone.in");
        for (c, a, b) in wm {
            assert!((m[c][c] - a).abs() < 1e-6 && (m[4][c] - b).abs() < 1e-6, "c{c}: {} {}", m[c][c], m[4][c]);
        }
    }

    #[test]
    fn lerp_ends() {
        let t = gamma_ramp(&Fine { bri: 50.0, ..Fine::default() });
        assert_eq!(lerp_ramp(&t, 1.0), t);
        let id = lerp_ramp(&t, 0.0);
        assert_eq!(id[0][255], 65535);
        assert_eq!(id[2][100], 100 * 257);
    }
}
