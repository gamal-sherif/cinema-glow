#![cfg_attr(not(test), no_std)]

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

/// Samples one YUV plane and writes the two unused bands around it.
///
/// # Safety
/// The caller provides valid 8-bit plane buffers, matching pitches and dimensions,
/// and a writable palette containing two arrays of eight floats.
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
    palette: &mut [[f32; ANCHORS]; 2],
    initialized: i32,
    brightness: u32,
    spread: u32,
    smoothing: u32,
) {
    if width == 0 || height == 0 || pad == 0 { return; }
    let brightness = brightness.min(100) as f32 / 100.0;
    let spread = spread.min(100) as f32 / 100.0;
    let smoothing = smoothing.min(100) as f32 / 100.0;
    let vertical = vertical != 0;
    let (length, depth) = if vertical { (height, width) } else { (width, height) };
    let last = length.saturating_sub(1);
    for (side, edge) in palette.iter_mut().enumerate() {
        for (index, color) in edge.iter_mut().enumerate() {
            let center = index * last / (ANCHORS - 1);
            let mut sum = 0u32;
            for row in 0..4 {
                let sample_depth = (depth / 40 + row * depth / 50).min(depth - 1);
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
            *color = if initialized == 0 || difference.abs() >= 36.0 {
                latest
            } else {
                *color + difference * smoothing
            };
        }

        let gradient = |position: usize| {
            let coordinate = position * ((ANCHORS - 1) * 256) / last.max(1);
            let slot = (coordinate / 256).min(ANCHORS - 2);
            let mix = (coordinate - slot * 256) as i32;
            let first = edge[slot] as i32;
            first + ((edge[slot + 1] as i32 - first) * mix + 128) / 256
        };
        let strength = |distance: usize| {
            let p = (distance as f32 + 0.5) / pad as f32;
            let fade = 1.0 - p * p * (3.0 - 2.0 * p);
            (256.0 * brightness * (spread + (1.0 - spread) * fade)) as i32
        };
        let pixel = |color: i32, level: i32| {
            let neutral = i32::from(neutral);
            (neutral + (color - neutral) * level / 256).clamp(0, 255) as u8
        };

        if vertical {
            for y in 0..height {
                let color = gradient(y);
                let start = if side == 0 { 0 } else { pad + width };
                for x in 0..pad {
                    let distance = if side == 0 { pad - 1 - x } else { x };
                    *dst.add(y * dst_pitch + start + x) = pixel(color, strength(distance));
                }
            }
        } else {
            for y in 0..pad {
                let distance = if side == 0 { pad - 1 - y } else { y };
                let row = if side == 0 { y } else { pad + height + y };
                let level = strength(distance);
                for x in 0..width {
                    *dst.add(row * dst_pitch + x) = pixel(gradient(x), level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(vertical: bool, brightness: u32, spread: u32) -> Vec<u8> {
        let src = [200u8; 16]; let mut out = vec![77;32]; let mut p = [[0.;8];2];
        unsafe { cinema_glow_plane(src.as_ptr(),4,out.as_mut_ptr(),if vertical {8}else{4},4,4,2,vertical as i32,16,&mut p,0,brightness,spread,82); }
        assert_eq!(p, [[200.;8];2]);
        out
    }
    #[test] fn horizontal_padding_preserves_center() {
        let out = run(false,60,22);
        assert!(out[..4].iter().all(|&x| x < out[4]));
        assert!(out[8..24].iter().all(|&x| x==77));
        assert_eq!(&out[..4], &out[28..]);
    }
    #[test] fn vertical_padding_preserves_center() {
        let out = run(true,60,22);
        for row in out.chunks(8) { assert_eq!(&row[2..6], &[77;4]); assert_eq!(row[0],row[7]); assert!(row[1]>row[0]); }
    }
    #[test] fn zero_brightness_is_neutral() { assert!(run(false,0,22)[..8].iter().all(|&v| v==16)); }
    #[test] fn full_spread_is_uniform() { let out=run(false,60,100); assert_eq!(out[0],out[4]); }
    #[test] fn scene_cut_resets_palette() {
        let src=[220u8;16]; let mut out=[0u8;32]; let mut p=[[20.;8];2];
        unsafe { cinema_glow_plane(src.as_ptr(),4,out.as_mut_ptr(),4,4,4,2,0,16,&mut p,1,60,22,0); }
        assert_eq!(p,[[220.;8];2]);
    }
}
