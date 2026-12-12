use std::fmt::Write;
use std::time::Duration;

use crate::mpv::{NodeRef, OwnedNode};
#[path = "../../../black_bars.rs"]
mod black_bars;
pub use black_bars::Detector;

const SIDES: usize = 4;
const ANCHORS: usize = 8;
const BLUR_DEPTH: usize = 4;
type Color = [f32; 3];
type Edges = [[Color; ANCHORS]; SIDES];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    ambient: Edges,
    seam: Option<Edges>,
    blurred: Option<[Edges; BLUR_DEPTH]>,
}

pub struct Settings {
    pub brightness: f32,
    pub spread: f32,
    pub edge_feather: u8,
    pub detect_black_bars: bool,
    pub blurred: bool,
    pub adaptive: bool,
    pub saturation: f32,
    pub warmth: f32,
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
            edge_feather: 2,
            detect_black_bars: false,
            blurred: false,
            adaptive: false,
            saturation: 1.0,
            warmth: 0.0,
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
            if key.trim() == "preset" {
                match value.trim() {
                    "subtle" => { settings.brightness = 0.35; settings.spread = 0.15; settings.edge_feather = 1; }
                    "balanced" => { settings.brightness = 0.58; settings.spread = 0.30; settings.edge_feather = 2; }
                    "vivid" => { settings.brightness = 0.80; settings.spread = 0.50; settings.edge_feather = 3; }
                    _ => {}
                }
            }
        }
        for line in text.lines() {
            let Some((key, value)) = line.trim_start_matches('\u{feff}').split('#').next()
                .and_then(|line| line.split_once('=')) else { continue };
            let (key, value) = (key.trim(), value.trim());
            if key == "mode" {
                settings.blurred = value == "blurred";
                continue;
            }
            if key == "benchmark" || key == "detect_black_bars" || key == "adaptive_brightness" {
                match key {
                    "benchmark" => settings.benchmark = value == "yes",
                    "detect_black_bars" => settings.detect_black_bars = value == "yes",
                    _ => settings.adaptive = value == "yes",
                }
                continue;
            }
            if key == "edge_feather" {
                settings.edge_feather = value.parse().ok().filter(|&value| value <= 4)
                    .unwrap_or(Self::default().edge_feather);
                continue;
            }
            let Ok(number) = value.parse::<f32>() else { continue };
            if !number.is_finite() { continue; }
            match key {
                "brightness" => settings.brightness = number.clamp(0.0, 1.0),
                "spread" => settings.spread = number.clamp(0.0, 1.0),
                "saturation" => settings.saturation = number.clamp(0.0, 2.0),
                "warmth" => settings.warmth = number.clamp(-1.0, 1.0),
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
        Some(Self { width, height, margins })
    }

    pub fn with_embedded_bars(mut self, size: usize, vertical: bool, depth: usize) -> Self {
        let [top, bottom, left, right] = self.margins;
        let available = if vertical { self.width - left - right } else { self.height - top - bottom };
        let extra = (i64::from(available.max(0)) * size as i64 / depth as i64) as i32;
        let sides = if vertical { 2..4 } else { 0..2 };
        for side in sides { self.margins[side] += extra; }
        self
    }

    pub fn has_margins(self) -> bool {
        self.margins.iter().any(|&margin| margin > 0)
    }
}

pub fn sample(
    node: NodeRef<'_>, settings: &Settings, detector: &mut Detector, now: i64,
) -> Option<(Palette, Option<(usize, bool, usize)>)> {
    let integer = |name| usize::try_from(node.field(name)?.integer()?).ok();
    if !matches!(node.field("format")?.text()?, "bgr0" | "bgra") { return None; }
    let (width, height, stride) = (integer("w")?, integer("h")?, integer("stride")?);
    let data = node.field("data")?.bytes()?;
    if !settings.detect_black_bars {
        let mut palette = sample_pixels(data, width, height, stride, settings.brightness, settings.edge_feather != 0)?;
        apply_visuals(&mut palette, data, width, height, stride, settings);
        return Some((palette, None));
    }
    if width == 0 || height == 0 || width.checked_mul(4)? > stride ||
        data.len() < (height - 1).checked_mul(stride)?.checked_add(width * 4)? {
        return None;
    }
    let bars = detector.update(width, height, now, |x, y| {
        let offset = y * stride + x * 4;
        data[offset..offset + 3].iter().all(|&channel| channel <= 20)
    });
    let vertical = bars & 1 != 0;
    let size = bars & !1;
    let (x, y) = if vertical { (size, 0) } else { (0, size) };
    let cropped = data.get(y * stride + x * 4..)?;
    let mut palette = sample_pixels(cropped, width - 2 * x, height - 2 * y,
        stride, settings.brightness, settings.edge_feather != 0)?;
    apply_visuals(&mut palette, cropped, width - 2 * x, height - 2 * y, stride, settings);
    let embedded = (size != 0).then_some((size, vertical, if vertical { width } else { height }));
    Some((palette, embedded))
}

fn sample_pixels(data: &[u8], width: usize, height: usize, stride: usize, brightness: f32, feather: bool) -> Option<Palette> {
    let row_bytes = width.checked_mul(4)?;
    if width == 0 || height == 0 || stride < row_bytes
        || data.len() < (height - 1).checked_mul(stride)?.checked_add(row_bytes)? { return None; }

    Some(Palette {
        ambient: sample_edges(data, width, height, stride, if brightness > 0.0 { (brightness + 0.10).min(1.0) } else { 0.0 }, 0.025, 0.023),
        seam: feather.then(|| sample_edges(data, width, height, stride, 0.86, 0.0, 0.003)),
        blurred: None,
    })
}

fn apply_visuals(palette: &mut Palette, data: &[u8], width: usize, height: usize, stride: usize, settings: &Settings) {
    if settings.blurred {
        palette.blurred = Some(std::array::from_fn(|layer| {
            sample_edges(data, width, height, stride, settings.brightness, layer as f32 * 0.10, 0.025)
        }));
    }
    for edge in std::iter::once(&mut palette.ambient)
        .chain(palette.seam.iter_mut())
        .chain(palette.blurred.iter_mut().flatten())
    {
        for color in edge.iter_mut().flatten() {
            let luma = color[0] * 0.114 + color[1] * 0.587 + color[2] * 0.299;
            for channel in color.iter_mut() {
                *channel = (luma + (*channel - luma) * settings.saturation).clamp(0.0, 255.0);
            }
            color[0] = (color[0] * (1.0 - settings.warmth * 0.25)).clamp(0.0, 255.0);
            color[2] = (color[2] * (1.0 + settings.warmth * 0.25)).clamp(0.0, 255.0);
        }
    }
}

pub fn adapt_brightness(palette: &mut Palette, previous: &mut Option<(f32, i64)>, now: i64, settings: &Settings) {
    if !settings.adaptive { return; }
    let average = palette.ambient.iter().flatten()
        .map(|color| color[0] * 0.114 + color[1] * 0.587 + color[2] * 0.299)
        .sum::<f32>() / (SIDES * ANCHORS) as f32 / settings.brightness.max(0.001);
    let desired = (0.55 + average / 255.0 * 0.75).clamp(0.55, 1.0);
    let factor = if let Some((old, last)) = *previous {
        let elapsed = (now - last).clamp(0, 1_000_000) as f32 / 1_000_000.0;
        old + (desired - old) * (elapsed / (2.0 + elapsed))
    } else { desired };
    *previous = Some((factor, now));
    for edge in std::iter::once(&mut palette.ambient).chain(palette.blurred.iter_mut().flatten()) {
        for value in edge.iter_mut().flatten().flatten() { *value *= factor; }
    }
}

fn sample_edges(data: &[u8], width: usize, height: usize, stride: usize, brightness: f32, start: f32, step: f32) -> Edges {
    let mut palette = [[[0.0; 3]; ANCHORS]; SIDES];
    for (side, edge) in palette.iter_mut().enumerate() {
        let horizontal = side < 2;
        for (anchor, color) in edge.iter_mut().enumerate() {
            for row in 0..5 {
                let depth = start + row as f32 * step;
                let depth = if side % 2 == 1 { 1.0 - depth } else { depth };
                for column in -4..=4 {
                    let along = (anchor as f32 / (ANCHORS - 1) as f32 + column as f32 * 0.016).clamp(0.0, 1.0);
                    let (x, y) = if horizontal { (along, depth) } else { (depth, along) };
                    let pixel = (y * (height - 1) as f32) as usize * stride
                        + (x * (width - 1) as f32) as usize * 4;
                    for (channel, sum) in color.iter_mut().enumerate() {
                        *sum += f32::from(data[pixel + channel]);
                    }
                }
            }
            for channel in color { *channel *= brightness / 45.0; }
        }
    }
    palette.map(|edge| {
        let mean: Color = std::array::from_fn(|channel| {
            edge.iter().map(|color| color[channel]).sum::<f32>() / ANCHORS as f32
        });
        std::array::from_fn(|i| std::array::from_fn(|channel| {
            let local = (edge[i.saturating_sub(1)][channel] + 2.0 * edge[i][channel]
                + edge[(i + 1).min(ANCHORS - 1)][channel]) / 4.0;
            0.20 * local + 0.80 * mean[channel]
        }))
    })
}

pub fn difference(a: &Palette, b: &Palette) -> f32 {
    let difference = |a: &Edges, b: &Edges| {
        a.iter().flatten().flatten().zip(b.iter().flatten().flatten())
            .map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    let seam = a.seam.as_ref().zip(b.seam.as_ref()).map_or(0.0, |(a, b)| difference(a, b));
    let blurred = a.blurred.as_ref().zip(b.blurred.as_ref()).map_or(0.0, |(a, b)|
        a.iter().zip(b).map(|(a, b)| difference(a, b)).fold(0.0, f32::max));
    difference(&a.ambient, &b.ambient).max(seam).max(blurred)
}

pub fn blend(a: &Palette, b: &Palette, fraction: f32) -> Palette {
    Palette {
        ambient: blend_edges(&a.ambient, &b.ambient, fraction),
        seam: a.seam.as_ref().zip(b.seam.as_ref()).map(|(a, b)| blend_edges(a, b, fraction)),
        blurred: a.blurred.as_ref().zip(b.blurred.as_ref()).map(|(a, b)|
            std::array::from_fn(|index| blend_edges(&a[index], &b[index], fraction))),
    }
}

fn blend_edges(a: &Edges, b: &Edges, fraction: f32) -> Edges {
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

fn color_at(palette: &[Color; ANCHORS], column: i32, columns: i32) -> [u8; 3] {
    let point = (column as f32 + 0.5) / columns as f32 * (ANCHORS - 1) as f32;
    let index = (point as usize).min(ANCHORS - 2);
    let fraction = point.fract();
    let [a, b] = [palette[index], palette[index + 1]];
    std::array::from_fn(|c| (a[c] + (b[c] - a[c]) * fraction).round() as u8)
}

fn falloff(distance: f32) -> f32 {
    1.0 - distance * distance * (3.0 - 2.0 * distance)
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
            let color = color_at(palette, i, columns);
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
            let fade = falloff(p);
            let light = if fullscreen { spread + (1.0 - spread) * 0.83 * fade }
                else { 0.72 * fade * (-distance / 100.0).exp() };
            self.rectangle(out, [0; 3], (255.0 * light).round() as u8, a, b, 0, self.length);
        }
    }

    fn draw_blurred(&self, out: &mut String, layers: &[Edges; BLUR_DEPTH], side: usize) {
        if self.length < 1 || self.size < 1 { return; }
        let columns = self.length.min(64);
        let rows = self.size.min(16);
        for row in 0..rows {
            let position = (row as f32 + 0.5) / rows as f32 * (BLUR_DEPTH - 1) as f32;
            let first = (position as usize).min(BLUR_DEPTH - 2);
            let fraction = position - first as f32;
            let mixed = std::array::from_fn(|anchor| std::array::from_fn(|channel|
                layers[first][side][anchor][channel] * (1.0 - fraction)
                    + layers[first + 1][side][anchor][channel] * fraction));
            let mut start = 0;
            let colors: Vec<_> = (0..columns).map(|column| color_at(&mixed, column, columns)).collect();
            for end in 1..=colors.len() {
                if colors.get(end) == colors.get(start) { continue; }
                self.rectangle(out, colors[start], 65, row * self.size / rows,
                    (row + 1) * self.size / rows, start as i32 * self.length / columns,
                    end as i32 * self.length / columns);
                start = end;
            }
        }
    }

    fn draw_feather(
        &self, out: &mut String, palette: &[Color; ANCHORS], width: i32, brightness: f32,
        picture: std::ops::Range<i32>,
    ) {
        if width == 0 || self.length < 1 { return; }
        let columns = self.length.min(64);
        let colors: Vec<_> = (0..columns).map(|i| color_at(palette, i, columns)).collect();
        for (span, inward, opacity) in [
            ((4 * width).min(self.size), false, (brightness / Settings::default().brightness).min(1.0)),
            ((2 * width).min(self.size), true, 0.80 * (brightness / Settings::default().brightness).min(1.0)),
        ] {
            let steps = span.min(24);
            for i in 0..steps {
                let a = i * span / steps;
                let b = (i + 1) * span / steps;
                let distance = (a + b) as f32 / (2.0 * span as f32);
                let alpha = (255.0 * (1.0 - opacity * falloff(distance))).round() as u8;
                if alpha == 255 { continue; }
                let (a, b) = if inward { (-b, -a) } else { (a, b) };
                // Merge adjacent runs of equal color into one ASS event.
                let mut start = 0;
                for end in 1..=colors.len() {
                    if colors.get(end) == colors.get(start) { continue; }
                    let mut left = start as i32 * self.length / columns;
                    let mut right = end as i32 * self.length / columns;
                    if inward {
                        left = left.max(picture.start);
                        right = right.min(picture.end);
                    }
                    if left < right {
                        self.rectangle(out, colors[start], alpha, a, b, left, right);
                    }
                    start = end;
                }
            }
        }
    }
}

pub fn render(geometry: Geometry, palette: &Palette, fullscreen: bool, settings: &Settings) -> String {
    let [top, bottom, left, right] = geometry.margins;
    let middle = (geometry.height - top - bottom).max(0);
    let picture_width = (geometry.width - left - right).max(0);
    let bands = [
        Band { length: geometry.width, size: top, position: top, offset: 0, horizontal: true, reverse: true },
        Band { length: geometry.width, size: bottom, position: geometry.height - bottom, offset: 0, horizontal: true, reverse: false },
        Band { length: middle, size: left, position: left, offset: top, horizontal: false, reverse: true },
        Band { length: middle, size: right, position: geometry.width - right, offset: top, horizontal: false, reverse: false },
    ];
    let mut out = String::with_capacity(24 * 1024);
    for (band, edge) in bands.iter().zip(&palette.ambient) {
        band.draw(&mut out, edge, fullscreen, settings.spread);
    }
    if let Some(blurred) = &palette.blurred {
        for (side, band) in bands.iter().enumerate() { band.draw_blurred(&mut out, blurred, side); }
    }
    if let Some(seam) = &palette.seam {
        for (band, edge) in bands.iter().zip(seam) {
            let depth = if band.horizontal { middle } else { picture_width };
            let width = ((i64::from(depth) * i64::from(settings.edge_feather) / 100) as i32)
                .min(band.size / 4);
            let picture = if band.horizontal { left..geometry.width - right } else { 0..middle };
            band.draw_feather(&mut out, edge, width, settings.brightness, picture);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_reject_nan_and_clamp_ranges() {
        let s = Settings::read("brightness=9\nspread=-2\nsample_interval=0\ntransition=NaN\nbenchmark=yes\nedge_feather=0");
        assert_eq!(s.brightness, 1.0);
        assert_eq!(s.spread, 0.0);
        assert!((s.interval.as_secs_f32() - 0.06).abs() < 0.000001);
        assert_eq!(s.transition, Settings::default().transition);
        assert!(s.benchmark);
        assert_eq!(s.edge_feather, 0);
        assert_eq!(Settings::read("edge_feather=4").edge_feather, 4);
        for value in ["-1", "5", "2.5", "NaN"] {
            assert_eq!(Settings::read(&format!("edge_feather={value}")).edge_feather, 2);
        }
    }
    #[test]
    fn uniform_frame_and_invalid_buffers() {
        let p = sample_pixels(&[20, 40, 80, 0].repeat(16), 4, 4, 16, 0.5, true).unwrap();
        for color in p.ambient.iter().flatten() {
            for (a,b) in color.iter().zip([12.0,24.0,48.0]) { assert!((a-b).abs() < 0.001); }
        }
        for color in p.seam.unwrap().iter().flatten() {
            for (actual, expected) in color.iter().zip([17.2, 34.4, 68.8]) {
                assert!((actual - expected).abs() < 0.001);
            }
        }
        assert!(sample_pixels(&[0; 5], 4, 4, 16, 1.0, true).is_none());
        assert!(sample_pixels(&[], 0, 4, 0, 1.0, true).is_none());
        assert!(sample_pixels(&[0; 64], 4, 4, 8, 1.0, true).is_none());
    }
    #[test]
    fn blend_and_difference() {
        let a = Palette { ambient: [[[0.; 3]; 8]; 4], seam: Some([[[20.; 3]; 8]; 4]), blurred: None };
        let b = Palette { ambient: [[[100.; 3]; 8]; 4], seam: Some([[[140.; 3]; 8]; 4]), blurred: None };
        assert_eq!(difference(&a,&b),120.);
        assert_eq!(blend(&a,&b,0.),a);
        assert_eq!(blend(&a,&b,1.),b);
        assert_eq!(blend(&a,&b,0.5).ambient, [[[50.; 3]; 8]; 4]);
        assert_eq!(blend(&a,&b,0.5).seam, Some([[[80.; 3]; 8]; 4]));
    }
    #[test]
    fn renders_only_margins() {
        let p = Palette { ambient: [[[40.; 3]; 8]; 4], seam: Some([[[200.; 3]; 8]; 4]), blurred: None };
        let settings = Settings { edge_feather: 0, ..Settings::default() };
        assert!(render(Geometry { width: 1920,height:1080,margins:[0;4] }, &p,true,&Settings::default()).is_empty());
        let result=render(Geometry { width:1920,height:1080,margins:[100,100,0,0] }, &p,true,&settings);
        assert!(result.contains("m 0 0 l 1920 0 1920 100 0 100"));
        assert!(result.contains("m 0 980 l 1920 980 1920 1080 0 1080"));
        assert!(!result.contains("C8C8C8"));
    }

    #[test]
    fn feather_crosses_both_orientations_and_skips_tiny_margins() {
        let p = Palette { ambient: [[[40.; 3]; 8]; 4], seam: Some([[[200.; 3]; 8]; 4]), blurred: None };
        let settings = Settings::default();
        let horizontal = Geometry { width: 200, height: 200, margins: [50, 50, 0, 0] };
        let result = render(horizontal, &p, true, &settings);
        assert!(result.contains("m 0 50 l 200 50 200 51 0 51"));
        assert!(result.contains("m 0 149 l 200 149 200 150 0 150"));
        let vertical = Geometry { width: 200, height: 200, margins: [0, 0, 50, 50] };
        let result = render(vertical, &p, false, &settings);
        assert!(result.contains("m 50 0 l 51 0 51 200 50 200"));
        assert!(result.contains("m 149 0 l 150 0 150 200 149 200"));
        let tiny = Geometry { width: 200, height: 200, margins: [3, 3, 0, 0] };
        assert!(!render(tiny, &p, true, &settings).contains("C8C8C8"));
    }
}
