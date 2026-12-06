use std::fmt::Write;
use std::time::Duration;

use crate::mpv::{NodeRef, OwnedNode};

const SIDES: usize = 4;
const ANCHORS: usize = 8;
type Color = [f32; 3];
pub type Palette = [[Color; ANCHORS]; SIDES];

pub struct Settings {
    pub brightness: f32,
    pub spread: f32,
    pub interval: Duration,
    pub transition: Duration,
    pub cut_transition: Duration,
    pub benchmark: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            brightness: 0.58,
            spread: 0.30,
            interval: Duration::from_millis(100),
            transition: Duration::from_millis(80),
            cut_transition: Duration::from_millis(50),
            benchmark: false,
        }
    }
}

impl Settings {
    pub fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.trim_start_matches('\u{feff}').split('#').next()
                .and_then(|line| line.split_once('=')) else { continue };
            let (key, value) = (key.trim(), value.trim());
            if key == "benchmark" {
                settings.benchmark = value == "yes";
                continue;
            }
            let Ok(number) = value.parse::<f32>() else { continue };
            if !number.is_finite() { continue; }
            match key {
                "brightness" => settings.brightness = number.clamp(0.0, 1.0),
                "spread" => settings.spread = number.clamp(0.0, 1.0),
                "sample_interval" => settings.interval = Duration::from_secs_f32(number.clamp(0.06, 5.0)),
                "transition" => settings.transition = Duration::from_secs_f32(number.clamp(0.0, 1.0)),
                "cut_transition" => settings.cut_transition = Duration::from_secs_f32(number.clamp(0.0, 1.0)),
                _ => {}
            }
        }
        settings
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Geometry {
    pub width: i32,
    pub height: i32,
    margins: [i32; SIDES],
}

impl Geometry {
    pub fn read(node: &OwnedNode) -> Option<Self> {
        let field = |name| i32::try_from(node.value().field(name)?.integer()?).ok();
        let (width, height) = (field("w")?, field("h")?);
        if width < 1 || height < 1 { return None; }
        let margins = [
            field("mt")?.clamp(0, height), field("mb")?.clamp(0, height),
            field("ml")?.clamp(0, width), field("mr")?.clamp(0, width),
        ];
        margins.iter().any(|&size| size > 0).then_some(Self { width, height, margins })
    }
}

pub fn sample(node: NodeRef<'_>, brightness: f32) -> Option<Palette> {
    let integer = |name| usize::try_from(node.field(name)?.integer()?).ok();
    if !matches!(node.field("format")?.text()?, "bgr0" | "bgra") { return None; }
    let (width, height, stride) = (integer("w")?, integer("h")?, integer("stride")?);
    let data = node.field("data")?.bytes()?;
    sample_pixels(data, width, height, stride, brightness)
}

fn sample_pixels(data: &[u8], width: usize, height: usize, stride: usize, brightness: f32) -> Option<Palette> {
    let row_bytes = width.checked_mul(4)?;
    if width == 0 || height == 0 || stride < row_bytes
        || data.len() < (height - 1).checked_mul(stride)?.checked_add(row_bytes)? { return None; }

    let mut palette = [[[0.0; 3]; ANCHORS]; SIDES];
    for (side, edge) in palette.iter_mut().enumerate() {
        let horizontal = side < 2;
        for (anchor, color) in edge.iter_mut().enumerate() {
            for row in 0..5 {
                let depth = 0.025 + row as f32 * 0.023;
                let depth = if side % 2 == 1 { 1.0 - depth } else { depth };
                for column in -4..=4 {
                    let along = (anchor as f32 / (ANCHORS - 1) as f32 + column as f32 * 0.016).clamp(0.0, 1.0);
                    let (x, y) = if horizontal { (along, depth) } else { (depth, along) };
                    let pixel = (y * (height - 1) as f32) as usize * stride
                        + (x * (width - 1) as f32) as usize * 4;
                    for (channel, sum) in color.iter_mut().enumerate() {
                        *sum += f32::from(*data.get(pixel + channel)?);
                    }
                }
            }
            for channel in color { *channel *= brightness / 45.0; }
        }
    }
    Some(palette)
}

pub fn difference(a: &Palette, b: &Palette) -> f32 {
    a.iter().flatten().flatten().zip(b.iter().flatten().flatten())
        .map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

pub fn blend(a: &Palette, b: &Palette, fraction: f32) -> Palette {
    let mut result = *a;
    for (output, (&source, &target)) in result.iter_mut().flatten().flatten()
        .zip(a.iter().flatten().flatten().zip(b.iter().flatten().flatten())) {
        *output = source + (target - source) * fraction;
    }
    result
}

struct Band {
    length: i32,
    size: i32,
    position: i32,
    offset: i32,
    horizontal: bool,
    reverse: bool,
}

impl Band {
    fn rectangle(&self, out: &mut String, color: [u8; 3], alpha: u8, a: i32, b: i32, u: i32, v: i32) {
        let (low, high) = if self.reverse { (self.position - b, self.position - a) }
            else { (self.position + a, self.position + b) };
        let (u, v) = (self.offset + u, self.offset + v);
        let (x1, y1, x2, y2) = if self.horizontal { (u, low, v, high) } else { (low, u, high, v) };
        let [blue, green, red] = color;
        let _ = writeln!(out,
            "{{\\an7\\pos(0,0)\\bord0\\shad0\\1c&H{blue:02X}{green:02X}{red:02X}&\\1a&H{alpha:02X}&\\p1}}m {x1} {y1} l {x2} {y1} {x2} {y2} {x1} {y2}");
    }

    fn draw(&self, out: &mut String, palette: &[Color; ANCHORS], fullscreen: bool, spread: f32) {
        if self.length < 1 || self.size < 1 { return; }
        let columns = self.length.min(256);
        let mut run = None;
        for i in 0..columns {
            let point = (i as f32 + 0.5) / columns as f32 * (ANCHORS - 1) as f32;
            let index = (point as usize).min(ANCHORS - 2);
            let fraction = point.fract();
            let [a, b] = [palette[index], palette[index + 1]];
            let color = std::array::from_fn(|c| (a[c] + (b[c] - a[c]) * fraction).round() as u8);
            match run {
                Some((previous, _)) if previous == color => {}
                previous => {
                    let x = i * self.length / columns;
                    if let Some((previous, start)) = previous {
                        self.rectangle(out, previous, 0, 0, self.size, start, x);
                    }
                    run = Some((color, x));
                }
            }
        }
        if let Some((color, start)) = run {
            self.rectangle(out, color, 0, 0, self.size, start, self.length);
        }
        let steps = self.size.min(72);
        for i in 0..steps {
            let a = i * self.size / steps;
            let b = (i + 1) * self.size / steps;
            let distance = (a + b) as f32 / 2.0;
            let p = distance / self.size as f32;
            let fade = 1.0 - p * p * (3.0 - 2.0 * p);
            let light = if fullscreen { spread + (1.0 - spread) * 0.83 * fade }
                else { 0.72 * fade * (-distance / 100.0).exp() };
            self.rectangle(out, [0; 3], (255.0 * light).round() as u8, a, b, 0, self.length);
        }
    }
}

pub fn render(geometry: Geometry, palette: &Palette, fullscreen: bool, spread: f32) -> String {
    let [top, bottom, left, right] = geometry.margins;
    let middle = (geometry.height - top - bottom).max(0);
    let bands = [
        Band { length: geometry.width, size: top, position: top, offset: 0, horizontal: true, reverse: true },
        Band { length: geometry.width, size: bottom, position: geometry.height - bottom, offset: 0, horizontal: true, reverse: false },
        Band { length: middle, size: left, position: left, offset: top, horizontal: false, reverse: true },
        Band { length: middle, size: right, position: geometry.width - right, offset: top, horizontal: false, reverse: false },
    ];
    let mut out = String::with_capacity(24 * 1024);
    for (band, edge) in bands.iter().zip(palette) { band.draw(&mut out, edge, fullscreen, spread); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_reject_nan_and_clamp_ranges() {
        let s = Settings::read("brightness=9\nspread=-2\nsample_interval=0\ntransition=NaN\nbenchmark=yes");
        assert_eq!(s.brightness, 1.0);
        assert_eq!(s.spread, 0.0);
        assert!((s.interval.as_secs_f32() - 0.06).abs() < 0.000001);
        assert_eq!(s.transition, Settings::default().transition);
        assert!(s.benchmark);
    }
    #[test]
    fn uniform_frame_and_invalid_buffers() {
        let p = sample_pixels(&[20, 40, 80, 0].repeat(16), 4, 4, 16, 0.5).unwrap();
        for color in p.iter().flatten() {
            for (a,b) in color.iter().zip([10.0,20.0,40.0]) { assert!((a-b).abs() < 0.001); }
        }
        assert!(sample_pixels(&[0; 5], 4, 4, 16, 1.0).is_none());
        assert!(sample_pixels(&[], 0, 4, 0, 1.0).is_none());
        assert!(sample_pixels(&[0; 64], 4, 4, 8, 1.0).is_none());
    }
    #[test]
    fn blend_and_difference() {
        let a = [[[0.;3];8];4]; let b = [[[100.;3];8];4];
        assert_eq!(difference(&a,&b),100.);
        assert_eq!(blend(&a,&b,0.),a);
        assert_eq!(blend(&a,&b,1.),b);
        assert_eq!(blend(&a,&b,0.5),[[[50.;3];8];4]);
    }
    #[test]
    fn renders_only_margins() {
        let p = [[[40.;3];8];4];
        assert!(render(Geometry { width: 1920,height:1080,margins:[0;4] }, &p,true,0.3).is_empty());
        let result=render(Geometry { width:1920,height:1080,margins:[100,100,0,0] }, &p,true,0.3);
        assert!(result.contains("m 0 0 l 1920 0 1920 100 0 100"));
        assert!(result.contains("m 0 980 l 1920 980 1920 1080 0 1080"));
    }
}
