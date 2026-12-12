mod glow;
mod mpv;

use std::ffi::c_void;
use std::time::{Duration, Instant};

use glow::{Detector, Geometry, Palette, Settings};
use mpv::Mpv;

const OVERLAY: &str = "0";
const ANIMATION_STEP: Duration = Duration::from_millis(22);
const CAPTURE: &[&str] = &["screenshot-raw", "video", "bgr0"];
const SHUTDOWN: i32 = 1;
const COMMAND_REPLY: i32 = 5;
const END_FILE: i32 = 7;
const CAPTURE_REQUEST: u64 = 10;
const FILE_LOADED: i32 = 8;
const SEEK: i32 = 20;
const PLAYBACK_RESTART: i32 = 21;
const PROPERTY_CHANGE: i32 = 22;

struct Transition {
    from: Palette,
    start: Instant,
    duration: Duration,
}

struct Glow {
    settings: Settings,
    geometry: Option<Geometry>,
    detector: Detector,
    embedded: Option<(usize, bool, usize)>,
    clock_start: Instant,
    adaptive: Option<(f32, i64)>,
    colors: Option<Palette>,
    target: Option<Palette>,
    transition: Option<Transition>,
    visible: bool,
    timings: Vec<f64>,
}

impl Glow {
    fn clear(&mut self, mpv: &Mpv) {
        if self.visible {
            mpv.command(&["osd-overlay", OVERLAY, "none", ""]);
            self.visible = false;
        }
        self.colors = None;
        self.target = None;
        self.transition = None;
        self.adaptive = None;
    }

    fn draw(&mut self, mpv: &Mpv) {
        let geometry = self.geometry.map(|geometry| match self.embedded {
            Some((size, vertical, depth)) => geometry.with_embedded_bars(size, vertical, depth),
            None => geometry,
        });
        if let (Some(geometry), Some(colors)) = (geometry.filter(|g| g.has_margins()), self.colors.as_ref()) {
            let ass = glow::render(geometry, colors, mpv.flag("fullscreen", false), &self.settings);
            self.visible = mpv.command(&[
                "osd-overlay", OVERLAY, "ass-events", &ass,
                &geometry.width.to_string(), &geometry.height.to_string(), "1",
            ]).is_some();
        } else if self.visible {
            mpv.command(&["osd-overlay", OVERLAY, "none", ""]);
            self.visible = false;
        }
    }

    fn animate(&mut self, mpv: &Mpv, now: Instant) {
        if let (Some(fade), Some(target)) = (&self.transition, &self.target) {
            let progress = (now.saturating_duration_since(fade.start).as_secs_f32()
                / fade.duration.as_secs_f32() + 0.12).min(1.0);
            if progress >= 1.0 {
                self.colors = Some(*target);
                self.transition = None;
            } else {
                self.colors = Some(glow::blend(&fade.from, target, 1.0 - (1.0 - progress).powi(2)));
            }
            self.draw(mpv);
        }
    }

    fn capture_result(&mut self, mpv: &Mpv, frame: mpv::NodeRef<'_>, started: Instant) {
        if self.settings.benchmark && self.timings.len() < 1000 {
            self.timings.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let before = self.embedded;
        let now = self.clock_start.elapsed().as_micros().min(i64::MAX as u128) as i64;
        let Some((mut next, embedded)) = glow::sample(frame, &self.settings, &mut self.detector, now) else { return };
        self.embedded = embedded;
        if before != embedded {
            self.clear(mpv);
        }
        glow::adapt_brightness(&mut next, &mut self.adaptive, now, &self.settings);
        let difference = self.target.as_ref().map_or(f32::INFINITY, |current| glow::difference(current, &next));
        if difference < 2.0 { return; }

        self.target = Some(next);
        let duration = if difference >= 40.0 { self.settings.cut_transition } else { self.settings.transition };
        if let Some(from) = self.colors.filter(|_| !duration.is_zero()) {
            let now = Instant::now();
            self.transition = Some(Transition { from, start: now, duration });
            self.animate(mpv, now);
        } else {
            self.transition = None;
            self.colors = Some(next);
            self.draw(mpv);
        }
    }

    fn report(&mut self) {
        if self.timings.is_empty() { return; }
        self.timings.sort_by(f64::total_cmp);
        let n = self.timings.len();
        let median = self.timings[n.div_ceil(2) - 1];
        let p90 = self.timings[(n * 9).div_ceil(10) - 1];
        eprintln!("Cinema Glow Rust capture: {n} samples, median {median:.1} ms, p90 {p90:.1} ms");
        self.timings.clear();
    }
}

fn run(mpv: Mpv) {
    let config = mpv.command(&["expand-path", "~~/script-opts/cinema-glow.conf"])
        .and_then(|node| std::fs::read_to_string(node.value().text()?).ok());
    let mut glow = Glow {
        settings: config.as_deref().map(Settings::read).unwrap_or_default(),
        geometry: None, colors: None, target: None, transition: None,
        detector: Detector::default(), embedded: None, clock_start: Instant::now(), adaptive: None,
        visible: false, timings: Vec::new(),
    };
    if glow.settings.benchmark {
        eprintln!("Cinema Glow mpv plugin initialized");
    }
    for (id, name, format) in [
        (1, "osd-dimensions", mpv::NODE),
        (2, "fullscreen", mpv::FLAG),
        (3, "pause", mpv::FLAG),
        (4, "vid", mpv::INT64),
        (5, "idle-active", mpv::FLAG),
    ] { mpv.observe(id, name, format); }

    let mut loaded = false;
    let mut pending: Option<(Instant, u64)> = None;
    let mut generation = 0;
    let mut dirty = true;
    let mut next_capture = Instant::now();
    let mut next_draw = next_capture;
    let mut timeout = 0.0;
    loop {
        let Some(event) = mpv.event(timeout) else { break };
        let property = event.userdata();
        match event.id() {
            SHUTDOWN => { glow.clear(&mpv); glow.report(); break; }
            FILE_LOADED => { loaded = true; dirty = true; }
            END_FILE => {
                loaded = false; generation += 1; glow.clear(&mpv); glow.report();
                glow.detector = Detector::default(); glow.embedded = None;
            }
            SEEK => {
                dirty = true; generation += 1;
                glow.detector = Detector::default(); glow.embedded = None; glow.clear(&mpv);
            }
            PLAYBACK_RESTART => { dirty = true; generation += 1; }
            COMMAND_REPLY if property == CAPTURE_REQUEST => {
                if let Some((started, ticket)) = pending.take() {
                    if loaded && generation == ticket {
                        if let Some(frame) = event.command_result() {
                            glow.capture_result(&mpv, frame, started);
                            next_draw = Instant::now() + ANIMATION_STEP;
                        }
                    }
                }
            }
            PROPERTY_CHANGE => match property {
                1 => {
                    let geometry = mpv.property("osd-dimensions").as_ref().and_then(Geometry::read);
                    if geometry != glow.geometry {
                        glow.geometry = geometry;
                        dirty = true;
                        glow.draw(&mpv);
                    }
                }
                2 => glow.draw(&mpv),
                4 => {
                    generation += 1; glow.clear(&mpv); dirty = true;
                    glow.detector = Detector::default(); glow.embedded = None;
                }
                _ => {}
            },
            _ => {}
        }

        let active = loaded && glow.geometry.is_some_and(|g| g.has_margins() || glow.settings.detect_black_bars)
            && glow.settings.brightness > 0.0
            && !mpv.flag("idle-active", true) && mpv.integer("vid").unwrap_or(0) > 0;
        if !active {
            glow.clear(&mpv);
            timeout = -1.0;
            continue;
        }
        let paused = mpv.flag("pause", false);
        let now = Instant::now();
        if pending.is_none() && (dirty || (!paused && now >= next_capture)) {
            dirty = false;
            next_capture = now + glow.settings.interval;
            if mpv.command_async(CAPTURE_REQUEST, CAPTURE) { pending = Some((now, generation)); }
        } else if glow.transition.is_some() && now >= next_draw {
            glow.animate(&mpv, now);
            next_draw = now + ANIMATION_STEP;
        }
        let sample_deadline = (!paused && pending.is_none()).then_some(next_capture);
        let draw_deadline = glow.transition.as_ref().map(|_| next_draw);
        timeout = sample_deadline.into_iter().chain(draw_deadline).min().map_or(-1.0, |deadline| {
            deadline.saturating_duration_since(Instant::now()).as_secs_f64()
        });
    }
}

/// # Safety
/// Only mpv may call this entry point, with a live plugin client handle and initialized slots.
#[no_mangle]
pub unsafe extern "C" fn mpv_open_cplugin(handle: *mut c_void) -> i32 {
    let Some(mpv) = Mpv::from_host(handle) else { return -1; };
    match std::panic::catch_unwind(|| run(mpv)) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}
