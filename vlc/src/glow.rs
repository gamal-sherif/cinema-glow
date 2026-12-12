#![cfg_attr(not(test), no_std)]

#[path = "../../black_bars.rs"]
mod black_bars;
use black_bars::Detector;

/// The caller supplies a valid visible luma plane and a zero-initialized detector.
#[no_mangle]
pub unsafe extern "C" fn cinema_glow_detect(
    detector: &mut Detector, src: *const u8, pitch: usize, width: usize, height: usize,
    timestamp: i64, black: u8,
) -> usize {
    detector.update(width, height, timestamp, |x, y| {
        *src.add(y * pitch + x) <= black + 12
    })
}

#[cfg(not(test))]
use core::panic::PanicInfo;

const ANCHORS: usize = 8;

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    extern "C" {
        fn abort() -> !;
    }
    unsafe { abort() }
}

// The precompiled core can reference this symbol even in a panic-abort DLL.
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> i32 {
    8 // Continue unwinding an exception that did not originate in Rust.
}

fn falloff(distance: f32) -> f32 {
    1.0 - distance * distance * (3.0 - 2.0 * distance)
}

fn gradient(edge: &[f32; ANCHORS], position: usize, last: usize) -> i32 {
    let coordinate = position * ((ANCHORS - 1) * 256) / last.max(1);
    let slot = (coordinate / 256).min(ANCHORS - 2);
    let mix = (coordinate - slot * 256) as i32;
    let first = edge[slot] as i32;
    first + ((edge[slot + 1] as i32 - first) * mix + 128) / 256
}

#[repr(C)]
pub struct VisualOptions {
    blur: u32,
    saturation: u32,
    warmth: i32,
    plane: u32,
    cut_smoothing: u32,
}

/// Copies one YUV plane and blends the bands on either side of it.
///
/// # Safety
/// The caller provides valid 8-bit plane buffers, matching pitches and dimensions,
/// and a writable palette containing ambient and seam samples for each side.
#[no_mangle]
pub unsafe extern "C" fn cinema_glow_plane(
    src: *const u8,
    src_pitch: usize,
    dst: *mut u8,
    dst_pitch: usize,
    width: usize,
    height: usize,
    pad: usize,
    vertical: i32,
    neutral: u8,
    palette: &mut [[[f32; ANCHORS]; 2]; 2],
    initialized: i32,
    brightness: u32,
    spread: u32,
    smoothing: u32,
    feather: usize,
) {
    let options = VisualOptions { blur: 0, saturation: 100, warmth: 0, plane: 0, cut_smoothing: 100 };
    cinema_glow_plane_visual(src, src_pitch, dst, dst_pitch, width, height, pad, vertical,
        neutral, palette, initialized, brightness, spread, smoothing, feather, &options);
}

#[no_mangle]
pub unsafe extern "C" fn cinema_glow_plane_visual(
    src: *const u8, src_pitch: usize, dst: *mut u8, dst_pitch: usize,
    width: usize, height: usize, pad: usize, vertical: i32, neutral: u8,
    palette: &mut [[[f32; ANCHORS]; 2]; 2], initialized: i32,
    brightness: u32, spread: u32, smoothing: u32, feather: usize,
    options: &VisualOptions,
) {
    if width == 0 || height == 0 || pad == 0 { return; }
    let brightness = brightness.min(100) as f32 / 100.0;
    let spread = spread.min(100) as f32 / 100.0;
    let smoothing = smoothing.min(100) as f32 / 100.0;
    let vertical = vertical != 0;
    let (length, depth) = if vertical { (height, width) } else { (width, height) };
    let feather = feather.min(pad / 2).min(depth / 2);
    let picture_offset = if vertical { pad } else { pad * dst_pitch };
    for y in 0..height {
        core::ptr::copy_nonoverlapping(src.add(y * src_pitch),
            dst.add(picture_offset + y * dst_pitch), width);
    }
    let last = length.saturating_sub(1);
    for (side, [edge, seam]) in palette.iter_mut().enumerate() {
        let sample = |colors: &mut [f32; ANCHORS], near: bool| {
            for (index, color) in colors.iter_mut().enumerate() {
                let center = index * last / (ANCHORS - 1);
                let mut sum = 0u32;
                for row in 0..4 {
                    let sample_depth = if near { row * depth / 330 }
                        else { (depth / 40 + row * depth / 50).min(depth - 1) };
                    let across = if side == 0 { sample_depth } else { depth - 1 - sample_depth };
                    for delta in -3..=3 {
                        let along = (center as isize + delta * (length / 95).max(1) as isize)
                            .clamp(0, last as isize) as usize;
                        let (x, y) = if vertical { (across, along) } else { (along, across) };
                        sum += u32::from(*src.add(y * src_pitch + x));
                    }
                }
                let latest = sum as f32 / 28.0;
                let difference = latest - *color;
                *color = if initialized == 0 {
                    latest
                } else if difference.abs() >= 36.0 {
                    *color + difference * (options.cut_smoothing.min(100) as f32 / 100.0).min(0.65)
                } else {
                    *color + difference * smoothing
                };
            }
        };
        sample(edge, false);
        if feather != 0 && brightness > 0.0 { sample(seam, true); }
        let diffuse = |colors: &[f32; ANCHORS]| -> [f32; ANCHORS] {
            let mean = colors.iter().sum::<f32>() / ANCHORS as f32;
            core::array::from_fn(|i| {
                let local = (colors[i.saturating_sub(1)] + 2.0 * colors[i]
                    + colors[(i + 1).min(ANCHORS - 1)]) / 4.0;
                // Keep a shared glow across the bar even where the scene edge is dark.
                0.05 * local + 0.95 * mean
            })
        };
        let edge = diffuse(edge);
        let seam = diffuse(seam);

        let strength = |distance: usize| {
            let p = (distance as f32 + 0.5) / pad as f32;
            let fade = falloff(p);
            let effective_brightness = if options.plane == 0 && brightness > 0.0 {
                (brightness + 0.10).min(1.0)
            } else { brightness };
            (256.0 * effective_brightness * (spread + (1.0 - spread) * fade)) as i32
        };
        let pixel = |color: i32, level: i32| {
            let neutral = i32::from(neutral);
            let color = if options.plane == 0 { color } else {
                let warmth = options.warmth.clamp(-100, 100);
                let shift = if options.plane == 1 { -warmth / 5 } else { warmth / 5 };
                neutral + (color - neutral) * options.saturation.min(200) as i32 / 100 + shift
            };
            (neutral + (color - neutral) * level / 256).clamp(0, 255) as u8
        };

        let mut grid = [[0u8; 64]; 16];
        if options.blur != 0 {
            for (row, cells) in grid.iter_mut().enumerate() {
                let center = row * depth / 16 / 3;
                for (column, cell) in cells.iter_mut().enumerate() {
                    let along = column * last / 63;
                    let mut sum = 0u32;
                    for depth_delta in 0..4 {
                        let sample_depth = (center + depth_delta * depth / 40).min(depth - 1);
                        let across = if side == 0 { sample_depth } else { depth - 1 - sample_depth };
                        for offset in -3..=3 {
                            let point = (along as isize + offset * (length / 100).max(1) as isize)
                                .clamp(0, last as isize) as usize;
                            let (x, y) = if vertical { (across, point) } else { (point, across) };
                            sum += u32::from(*src.add(y * src_pitch + x));
                        }
                    }
                    *cell = pixel((sum / 28) as i32, (brightness * 256.0) as i32);
                }
            }
        }
        let blurred = |along: usize, distance: usize, base: u8| {
            if options.blur == 0 { return base; }
            let x = along * 63 * 256 / last.max(1);
            let y = distance * 15 * 256 / pad.saturating_sub(1).max(1);
            let (column, row) = ((x / 256).min(62), (y / 256).min(14));
            let (fx, fy) = (x - column * 256, y - row * 256);
            let top = u32::from(grid[row][column]) * (256 - fx) as u32
                + u32::from(grid[row][column + 1]) * fx as u32;
            let bottom = u32::from(grid[row + 1][column]) * (256 - fx) as u32
                + u32::from(grid[row + 1][column + 1]) * fx as u32;
            let color = (top * (256 - fy) as u32 + bottom * fy as u32) / 65536;
            ((3 * u32::from(base) + color) / 4) as u8
        };
        if vertical {
            for y in 0..height {
                let color = gradient(&edge, y, last);
                let start = if side == 0 { 0 } else { pad + width };
                for x in 0..pad {
                    let distance = if side == 0 { pad - 1 - x } else { x };
                    let base = pixel(color, strength(distance));
                    *dst.add(y * dst_pitch + start + x) = blurred(y, distance, base);
                }
            }
        } else {
            for y in 0..pad {
                let distance = if side == 0 { pad - 1 - y } else { y };
                let row = if side == 0 { y } else { pad + height + y };
                let level = strength(distance);
                for x in 0..width {
                    let base = pixel(gradient(&edge, x, last), level);
                    *dst.add(row * dst_pitch + x) = blurred(x, distance, base);
                }
            }
        }
        if feather == 0 || brightness == 0.0 { continue; }

        let span = (4 * feather).min(pad);
        for distance in 0..span {
            let progress = distance as f32 / span as f32;
            let weight = (256.0 * falloff(progress)) as i32;
            let across = if side == 0 { pad - 1 - distance } else { pad + depth + distance };
            for along in 0..length {
                let offset = if vertical { along * dst_pitch + across }
                    else { across * dst_pitch + along };
                let color = i32::from(pixel(gradient(&seam, along, last), 220));
                let destination = &mut *dst.add(offset);
                let base = i32::from(*destination);
                *destination = (base + (color - base) * weight / 256) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(vertical: bool, brightness: u32, spread: u32) -> Vec<u8> {
        let src = [200u8; 16]; let mut out = vec![77;32]; let mut p = [[[0.;8];2];2];
        unsafe { cinema_glow_plane(src.as_ptr(),4,out.as_mut_ptr(),if vertical {8}else{4},4,4,2,vertical as i32,16,&mut p,0,brightness,spread,82,0); }
        assert!(p.iter().all(|side| side[0] == [200.; 8]));
        out
    }
    #[test] fn horizontal_padding_preserves_center() {
        let out = run(false,60,22);
        assert!(out[..4].iter().all(|&x| x < out[4]));
        assert!(out[8..24].iter().all(|&x| x==200));
        assert_eq!(&out[..4], &out[28..]);
    }
    #[test] fn vertical_padding_preserves_center() {
        let out = run(true,60,22);
        for row in out.chunks(8) { assert_eq!(&row[2..6], &[200;4]); assert_eq!(row[0],row[7]); assert!(row[1]>row[0]); }
    }
    #[test] fn zero_brightness_is_neutral() { assert!(run(false,0,22)[..8].iter().all(|&v| v==16)); }
    #[test] fn full_spread_is_uniform() { let out=run(false,60,100); assert_eq!(out[0],out[4]); }
    #[test] fn scene_cut_resets_palette() {
        let src=[220u8;16]; let mut out=[0u8;32]; let mut p=[[[20.;8];2];2];
        unsafe { cinema_glow_plane(src.as_ptr(),4,out.as_mut_ptr(),4,4,4,2,0,16,&mut p,1,60,22,0,1); }
        assert_eq!(p,[[[220.;8];2];2]);
    }

    #[test]
    fn feather_reduces_seam_contrast_and_preserves_pixels_outside_its_span() {
        for vertical in [false, true] {
            let src = [90, 220, 220, 220].repeat(16);
            let pitch = if vertical { 20 } else { 4 };
            let render = |feather| {
                let mut out = vec![77; if vertical { 20 * 16 } else { 4 * 32 }];
                let mut palette = [[[0.; 8]; 2]; 2];
                unsafe {
                    cinema_glow_plane(src.as_ptr(), 4, out.as_mut_ptr(), pitch, 4, 16, 8,
                        vertical as i32, 16, &mut palette, 0, 60, 22, 82, feather);
                }
                out
            };
            let baseline = render(0);
            let feathered = render(2);
            let (along, across, depth) = if vertical { (pitch, 1, 4) } else { (1, pitch, 16) };
            for edge in [8, 8 + depth] {
                let index = along + (edge - 1) * across;
                assert!(feathered[index].abs_diff(feathered[index + across])
                    < baseline[index].abs_diff(baseline[index + across]));
            }
            for (index, (before, after)) in baseline.iter().zip(&feathered).enumerate() {
                let position = if vertical { index % pitch } else { index / pitch };
                if !(4..10).contains(&position) && !(6 + depth..12 + depth).contains(&position) {
                    assert_eq!(before, after);
                }
            }
        }
    }
}
