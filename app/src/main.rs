// Taccvis - Windows display + audio tuner (Rust + Slint). Windows only at runtime;
// the maths in fx.rs / audio.rs is cross-platform and unit-tested.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod apo;
mod audio;
mod fx;
mod settings;
#[cfg(any(windows, feature = "typecheck"))]
mod win;
#[cfg(not(any(windows, feature = "typecheck")))]
mod win {
    // Stand-in so the app still builds and the UI opens on other systems.
    use crate::fx::Fine;
    pub struct Engine;
    impl Engine {
        pub fn new() -> Self { Engine }
        pub fn apply(&mut self, _: f64, _: f64, _: f64, _: &Fine) -> String { "display control needs Windows".into() }
        pub fn cycle_mode(&mut self) -> &'static str { "Auto" }
        pub fn mode_label(&self) -> &'static str { "Auto" }
        pub fn mode(&self) -> u8 { 0 }
        pub fn set_mode(&mut self, _: u8) {}
        pub fn reapply(&mut self) -> Option<String> { None }
        pub fn reassert(&mut self) -> Option<String> { None }
        pub fn reset_all(&mut self) {}
    }
}

use audio::{Audio, Kind};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

slint::include_modules!();

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(any(windows, feature = "typecheck"))]
fn gpu_names() -> Vec<String> { win::gpus() }
#[cfg(not(any(windows, feature = "typecheck")))]
fn gpu_names() -> Vec<String> { Vec::new() }

fn fine_of(ui: &App) -> fx::Fine {
    fx::Fine {
        con: ui.get_con() as f64, bri: ui.get_bri() as f64, temp: ui.get_temp() as f64, gam: ui.get_gam() as f64,
        hil: ui.get_hil() as f64, sha: ui.get_sha() as f64, blk: ui.get_blk() as f64, wht: ui.get_wht() as f64,
        sti: ui.get_sti() as f64, hti: ui.get_hti() as f64,
    }
}

// ---------------- audio state ----------------
struct AState {
    a: Audio,
    sel: usize,
    dir: Option<PathBuf>,
    write_ok: bool,
}

/// Status as shown: the engine only counts as ready if our config file could actually be written.
fn eff_status(s: &AState) -> apo::Status {
    match apo::status(&s.dir) {
        apo::Status::Ready if !s.write_ok => apo::Status::Setup,
        other => other,
    }
}

fn snapshot(ui: &App, engine: &win::Engine, a: &Audio) -> settings::Settings {
    let d = [ui.get_sat(), ui.get_vib(), ui.get_hue(), ui.get_bri(), ui.get_con(), ui.get_gam(), ui.get_temp(),
             ui.get_hil(), ui.get_sha(), ui.get_blk(), ui.get_wht(), ui.get_sti(), ui.get_hti()];
    let mut disp = [0.0; 13];
    for (i, v) in d.iter().enumerate() { disp[i] = *v as f64; }
    settings::Settings { found: true, disp, mode: engine.mode(), tab: ui.get_tab(), audio: a.clone() }
}

fn fmt_freq(f: f64) -> String {
    if f >= 1000.0 { format!("{}k", format!("{:.2}", f / 1000.0).trim_end_matches('0').trim_end_matches('.')) } else { format!("{:.0}", f) }
}
fn f_to_pos(f: f64) -> f32 { (((f / 20.0).log10() / 3.0) * 100.0).clamp(0.0, 100.0) as f32 }
fn pos_to_f(p: f32) -> f64 { 20.0 * 1000f64.powf(p as f64 / 100.0) }

/// Response curve as an SVG path in plot pixels. The x axis is warped so that every band's frequency sits
/// exactly above its fader column (columns are evenly spaced); between faders it interpolates in log-frequency.
/// The path is closed far outside the box (the box clips it) so one shape gives both the fill and the line.
fn curve_path(a: &Audio, w: f64, h: f64) -> String {
    let n = a.bands.len().max(1);
    let col = w / n as f64;
    let mut knots: Vec<(f64, f64)> = vec![(20f64.log10(), 0.0)];
    for (k, b) in a.bands.iter().enumerate() {
        let lf = b.f.log10();
        if lf > knots.last().unwrap().0 + 1e-9 { knots.push((lf, (k as f64 + 0.5) * col)); }
    }
    if 20000f64.log10() > knots.last().unwrap().0 + 1e-9 { knots.push((20000f64.log10(), w)); } else { knots.last_mut().unwrap().1 = w; }
    let x_of = |f: f64| -> f64 {
        let lf = f.log10();
        for pair in knots.windows(2) {
            if lf <= pair[1].0 {
                let t = ((lf - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
                return pair[0].1 + t * (pair[1].1 - pair[0].1);
            }
        }
        w
    };
    let db = audio::response_db(&audio::effective_filters(a));
    let fr = audio::freqs();
    let y_of = |d: f64| (h / 2.0 - d / 15.0 * (h / 2.0)).clamp(1.0, h - 1.0);
    let (y0, y1) = (y_of(db[0]), y_of(db[db.len() - 1]));
    let mut s = format!("M -10 {:.1} L 0 {:.1} ", y0, y0);
    for (f, d) in fr.iter().zip(db.iter()) {
        s.push_str(&format!("L {:.1} {:.1} ", x_of(*f), y_of(*d)));
    }
    s.push_str(&format!("L {:.1} {:.1} L {:.1} {:.1} L -10 {:.1} Z", w + 10.0, y1, w + 10.0, h + 10.0, h + 10.0));
    s
}

fn refresh(ui: &App, st: &AState, model: &VecModel<BandUi>) {
    let a = &st.a;
    let rows: Vec<BandUi> = a.bands.iter().enumerate().map(|(i, b)| BandUi {
        kind: b.kind.label().into(), freq: fmt_freq(b.f).into(), gain: b.g as f32, sel: i == st.sel,
    }).collect();
    if model.row_count() == rows.len() {
        for (i, r) in rows.into_iter().enumerate() { model.set_row_data(i, r); }
    } else {
        model.set_vec(rows);
    }
    ui.set_curve(curve_path(a, ui.get_plot_w() as f64, ui.get_plot_h() as f64).into());
    if let Some(b) = a.bands.get(st.sel) {
        ui.set_a_fpos(f_to_pos(b.f));
        ui.set_a_ftext(format!("{} Hz", fmt_freq(b.f)).into());
        ui.set_a_q(b.q as f32);
        ui.set_a_sel_kind(b.kind.label().into());
    }
    let (pre, peak) = audio::total_preamp(a);
    ui.set_a_peak(format!("peak {:+.1} dB, preamp {:+.1} dB", peak, pre).into());
    let s = eff_status(st);
    ui.set_a_has_config(apo::configurator(&st.dir).is_some());
    ui.set_apo_state(match s { apo::Status::Missing => 0, apo::Status::Setup => 1, apo::Status::Ready => 2 });
    ui.set_apo_text(match s {
        apo::Status::Missing => "Equalizer APO: not installed",
        apo::Status::Setup => "Equalizer APO: needs setup",
        apo::Status::Ready => "Equalizer APO: ready",
    }.into());
    ui.set_a_can_setup(s == apo::Status::Setup);
    ui.set_a_missing(s == apo::Status::Missing);
    ui.set_a_status(match s {
        apo::Status::Missing => "Equalizer APO not found",
        apo::Status::Setup => "Equalizer APO needs a one-time setup",
        apo::Status::Ready => if a.enabled { "Equalizer APO: active" } else { "Equalizer APO: enhancer off" },
    }.into());
}

fn pull_scalars(ui: &App, a: &mut Audio) {
    a.enabled = ui.get_a_on();
    a.auto = ui.get_a_auto();
    a.preamp = ui.get_a_pre() as f64;
    a.bass = ui.get_a_bass() as f64;
    a.clarity = ui.get_a_clar() as f64;
    a.width = ui.get_a_width().round() as f64;
    a.hp = ui.get_a_hp().round() as f64;
    a.lp = (ui.get_a_lp() as f64 / 100.0).round() * 100.0; // 100 Hz steps keep the config tidy
}

fn push_scalars(ui: &App, a: &Audio) {
    ui.set_a_on(a.enabled); ui.set_a_auto(a.auto);
    ui.set_a_pre(a.preamp as f32); ui.set_a_bass(a.bass as f32); ui.set_a_clar(a.clarity as f32);
    ui.set_a_width(a.width as f32); ui.set_a_hp(a.hp as f32); ui.set_a_lp(a.lp as f32);
}

#[cfg(windows)]
fn pick_file() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let ps = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; \
              $d.Filter = 'EQ text (*.txt)|*.txt|All files|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    let out = std::process::Command::new("powershell").args(["-NoProfile", "-STA", "-Command", ps])
        .creation_flags(0x0800_0000).output().ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!p.is_empty()).then_some(p)
}
#[cfg(not(windows))]
fn pick_file() -> Option<String> { None }

fn main() -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    ui.set_version(VERSION.into());
    let gpus = gpu_names();
    let nvidia = gpus.iter().any(|g| g.to_lowercase().contains("nvidia"));
    ui.set_gpu(gpus.join(", ").into());

    // ---- display ----
    let engine = Rc::new(RefCell::new(win::Engine::new()));
    let saved = settings::load();
    let dirty = Rc::new(std::cell::Cell::new(false));
    engine.borrow_mut().set_mode(saved.mode);
    {
        let d = &saved.disp;
        ui.set_sat(d[0] as f32); ui.set_vib(d[1] as f32); ui.set_hue(d[2] as f32);
        ui.set_bri(d[3] as f32); ui.set_con(d[4] as f32); ui.set_gam(d[5] as f32); ui.set_temp(d[6] as f32);
        ui.set_hil(d[7] as f32); ui.set_sha(d[8] as f32); ui.set_blk(d[9] as f32); ui.set_wht(d[10] as f32);
        ui.set_sti(d[11] as f32); ui.set_hti(d[12] as f32);
        ui.set_tab(saved.tab);
    }
    let apply = {
        let w = ui.as_weak();
        let engine = engine.clone();
        let nvidia = nvidia;
        let dirty = dirty.clone();
        move || {
            dirty.set(true);
            if let Some(ui) = w.upgrade() {
                let mut note = engine.borrow_mut().apply(ui.get_sat() as f64, ui.get_vib() as f64, ui.get_hue() as f64, &fine_of(&ui));
                if nvidia && note.contains("blocked") {
                    note.push_str(" (NVIDIA: in NVIDIA Control Panel > Adjust desktop colour settings, pick \"Use NVIDIA settings\" and set the NVIDIA sliders to default)");
                }
                ui.set_status(note.into());
            }
        }
    };
    ui.on_changed(apply.clone());
    if saved.found { apply(); } // put the saved colours back on screen
    dirty.set(false);
    {
        let w = ui.as_weak();
        let apply = apply.clone();
        ui.on_reset(move || {
            if let Some(ui) = w.upgrade() {
                ui.set_sat(100.0); ui.set_vib(0.0); ui.set_hue(0.0);
                ui.set_bri(0.0); ui.set_con(100.0); ui.set_gam(1.0); ui.set_temp(0.0);
                ui.set_hil(0.0); ui.set_sha(0.0); ui.set_blk(0.0); ui.set_wht(0.0);
                ui.set_sti(0.0); ui.set_hti(0.0);
            }
            apply();
        });
    }

    ui.set_mode_label(engine.borrow().mode_label().into());
    {
        let w = ui.as_weak();
        let engine = engine.clone();
        let dirty = dirty.clone();
        ui.on_cycle_mode(move || {
            dirty.set(true);
            let note = { let mut e = engine.borrow_mut(); e.cycle_mode(); e.reapply() };
            if let Some(ui) = w.upgrade() {
                ui.set_mode_label(engine.borrow().mode_label().into());
                if let Some(n) = note { ui.set_status(n.into()); }
            }
        });
    }
    let display_timer = slint::Timer::default();
    {
        let w = ui.as_weak();
        let engine = engine.clone();
        display_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(3), move || {
            if let Some(note) = engine.borrow_mut().reassert() {
                if let Some(ui) = w.upgrade() { ui.set_status(note.into()); }
            }
        });
    }

    // ---- audio ----
    let st = Rc::new(RefCell::new(AState { a: saved.audio.clone(), sel: 0, dir: apo::find_dir(), write_ok: true }));
    let model = Rc::new(VecModel::<BandUi>::default());
    ui.set_bands(ModelRc::from(model.clone()));
    push_scalars(&ui, &st.borrow().a);
    refresh(&ui, &st.borrow(), &model);

    // run `f` on the state, then write the config and redraw
    let edit = {
        let w = ui.as_weak();
        let st = st.clone();
        let model = model.clone();
        let dirty = dirty.clone();
        Rc::new(move |f: &dyn Fn(&App, &mut AState)| {
            dirty.set(true);
            if let Some(ui) = w.upgrade() {
                let mut s = st.borrow_mut();
                f(&ui, &mut s);
                s.sel = s.sel.min(s.a.bands.len().saturating_sub(1));
                s.write_ok = apo::write(&s.dir, &audio::config_text(&s.a));
                push_scalars(&ui, &s.a);
                refresh(&ui, &s, &model);
            }
        })
    };
    { let e = edit.clone(); ui.on_a_changed(move || e(&|ui, s| pull_scalars(ui, &mut s.a))); }
    { let e = edit.clone(); ui.on_a_band_gain(move |i, g| e(&|_, s| {
        if let Some(b) = s.a.bands.get_mut(i as usize) { b.g = ((g as f64) * 2.0).round() / 2.0; }
    })); }
    { let e = edit.clone(); ui.on_a_band_pick(move |i| e(&|_, s| s.sel = i as usize)); }
    { let e = edit.clone(); ui.on_a_sel_changed(move || e(&|ui, s| {
        let (p, q) = (ui.get_a_fpos(), ui.get_a_q());
        let sel = s.sel;
        if let Some(b) = s.a.bands.get_mut(sel) {
            b.f = pos_to_f(p).round(); b.q = ((q as f64) * 100.0).round() / 100.0;
            let moved = *b;
            s.a.bands.sort_by(|x, y| x.f.partial_cmp(&y.f).unwrap());
            s.sel = s.a.bands.iter().position(|x| *x == moved).unwrap_or(sel);
        }
    })); }
    { let e = edit.clone(); ui.on_a_plot(move || e(&|_, _| {})); }
    { let e = edit.clone(); ui.on_a_kind(move || e(&|_, s| { let sel = s.sel; if let Some(b) = s.a.bands.get_mut(sel) { b.kind = b.kind.next(); } })); }
    { let e = edit.clone(); ui.on_a_add(move || e(&|_, s| s.a.add_band())); }
    { let e = edit.clone(); ui.on_a_del(move || e(&|_, s| { let sel = s.sel; s.a.remove_band(sel); })); }
    { let e = edit.clone(); ui.on_a_preset(move |i| e(&|_, s| s.a.apply_preset(&audio::PRESETS[i as usize].1))); }
    { let e = edit.clone(); ui.on_a_import(move || e(&|_, s| {
        if let Some(text) = pick_file().and_then(|p| std::fs::read_to_string(p).ok()) {
            let (pre, bands) = audio::parse_eapo(&text);
            if !bands.is_empty() { let mut bands = bands; bands.sort_by(|x, y| x.f.partial_cmp(&y.f).unwrap()); s.a.bands = bands; s.a.preamp = pre; s.a.bass = 0.0; s.a.clarity = 0.0; s.sel = 0; }
        }
    })); }
    { let e = edit.clone(); let st = st.clone(); ui.on_a_setup(move || {
        apo::setup_admin(&st.borrow().dir);
        e(&|_, s| s.dir = apo::find_dir()); // status updates once the admin step finished; press again to refresh
    }); }
    ui.on_a_get(|| apo::open_url(apo::URL));
    { let e = edit.clone(); ui.on_a_recheck(move || e(&|_, s| s.dir = apo::find_dir())); }
    { let st = st.clone(); ui.on_a_config(move || { if let Some(p) = apo::configurator(&st.borrow().dir) { apo::open_url(&p); } }); }

    // Check for Equalizer APO now and keep checking, so installing / setting it up while Taccvis is open is noticed.
    let apo_timer = slint::Timer::default();
    {
        let w = ui.as_weak();
        let st = st.clone();
        let model = model.clone();
        let prev = std::cell::Cell::new(eff_status(&st.borrow()));
        apo_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(2), move || {
            let Some(ui) = w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.dir = apo::find_dir();
            if apo::status(&s.dir) == apo::Status::Ready && !s.write_ok {
                s.write_ok = apo::write(&s.dir, &audio::config_text(&s.a)); // retry until it works
            }
            let now = eff_status(&s);
            if now != prev.get() {
                prev.set(now);
                if now == apo::Status::Ready { s.write_ok = apo::write(&s.dir, &audio::config_text(&s.a)); }
                refresh(&ui, &s, &model);
            }
        });
    }

    // Save settings about a second after the last change (and again on close).
    let save_timer = slint::Timer::default();
    {
        let (w, st, engine, dirty) = (ui.as_weak(), st.clone(), engine.clone(), dirty.clone());
        let last_tab = std::cell::Cell::new(saved.tab);
        save_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
            let Some(ui) = w.upgrade() else { return };
            if ui.get_tab() != last_tab.get() { last_tab.set(ui.get_tab()); dirty.set(true); }
            if dirty.replace(false) {
                if !settings::save(&snapshot(&ui, &engine.borrow(), &st.borrow().a)) { dirty.set(true); }
            }
        });
    }

    // write the initial (flat) config only if the engine is ready
    { let mut s = st.borrow_mut(); s.write_ok = apo::write(&s.dir, &audio::config_text(&s.a)); }

    ui.window().on_close_requested({
        let engine = engine.clone();
        let (w, st) = (ui.as_weak(), st.clone());
        move || {
            if let Some(ui) = w.upgrade() { settings::save(&snapshot(&ui, &engine.borrow(), &st.borrow().a)); }
            engine.borrow_mut().reset_all(); // hand the screen back untouched
            slint::CloseRequestResponse::HideWindow
        }
    });
    let _ = (SharedString::new(), Kind::Pk);
    let r = ui.run();
    drop((display_timer, apo_timer, save_timer));
    r
}
