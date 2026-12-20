//! Kerosene 8t seasonal banner decorations.
//!
//! The source sprites are bundled under assets/holiday (MIT, see its NOTICE.md).
//! Call `draw_behind` before the base banner/logo and `draw_above` after it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const SPRITES: &[u8] = include_bytes!("../../assets/holiday/sprites.rgba");
const FRAME_MS: u64 = 50;

#[derive(Clone, Copy, Debug)]
struct Sprite {
    width: usize,
    height: usize,
    pixels_at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Art {
    BokehGold,
    BokehGreen,
    BokehRed,
    BulbBlue,
    BulbGold,
    BulbGreen,
    BulbRed,
    BulbWhite,
    Dot,
    Flake0,
    Flake1,
    Flake2,
    Flake3,
    GlowBlue,
    GlowGold,
    GlowGreen,
    GlowRed,
    GlowWhite,
    HollyLeft,
    HollyRight,
    Snowcap,
    Star,
    Stripe,
}

static INDEX: OnceLock<Option<Vec<Sprite>>> = OnceLock::new();
static ANIMATED: AtomicBool = AtomicBool::new(false);

pub fn animated() -> bool {
    ANIMATED.load(Ordering::Relaxed)
}

pub fn set_animation(enabled: bool) {
    ANIMATED.store(enabled, Ordering::Relaxed);
}

pub fn toggle_animation() -> bool {
    !ANIMATED.fetch_xor(true, Ordering::Relaxed)
}

fn sprite_index() -> Option<&'static [Sprite]> {
    INDEX
        .get_or_init(|| {
            if SPRITES.get(..10)? != b"VVXMAS1\0\x17\0" {
                return None;
            }
            let mut at = 10usize;
            let mut sprites = Vec::with_capacity(23);
            for _ in 0..23 {
                let head = SPRITES.get(at..at + 4)?;
                let width = u16::from_le_bytes([head[0], head[1]]) as usize;
                let height = u16::from_le_bytes([head[2], head[3]]) as usize;
                at += 4;
                let bytes = width.checked_mul(height)?.checked_mul(4)?;
                let end = at.checked_add(bytes)?;
                SPRITES.get(at..end)?;
                sprites.push(Sprite {
                    width,
                    height,
                    pixels_at: at,
                });
                at = end;
            }
            (at == SPRITES.len()).then_some(sprites)
        })
        .as_deref()
}

fn color_at(sprite: Sprite, x: usize, y: usize) -> u32 {
    let i = sprite.pixels_at + (y * sprite.width + x) * 4;
    let p = &SPRITES[i..i + 4];
    u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])
}

fn blend(dst: u32, src: u32, opacity: u8) -> u32 {
    let a = ((src >> 24) * u32::from(opacity) + 127) / 255;
    if a == 0 {
        return dst;
    }
    let mix = |shift: u32| {
        ((((src >> shift) & 255) * a + ((dst >> shift) & 255) * (255 - a) + 127) / 255) << shift
    };
    0xff00_0000 | mix(16) | mix(8) | mix(0)
}

fn plot(px: &mut [u32], w: usize, h: usize, x: i32, y: i32, color: u32, opacity: u8) {
    if x < 0 || y < 0 || x as usize >= w || y as usize >= h || px.len() != w.saturating_mul(h) {
        return;
    }
    let i = y as usize * w + x as usize;
    px[i] = blend(px[i], color, opacity);
}

fn blit(px: &mut [u32], w: usize, h: usize, art: Art, x: i32, y: i32, target_w: i32, opacity: u8) {
    let Some(sprite) = sprite_index()
        .and_then(|all| all.get(art as usize))
        .copied()
    else {
        return;
    };
    if target_w <= 0 || sprite.width == 0 || sprite.height == 0 || px.len() != w.saturating_mul(h) {
        return;
    }
    let target_h = (target_w as i64 * sprite.height as i64 / sprite.width as i64).max(1) as i32;
    for dy in 0..target_h {
        let sy = dy as usize * sprite.height / target_h as usize;
        for dx in 0..target_w {
            let sx = dx as usize * sprite.width / target_w as usize;
            let xx = x + dx;
            let yy = y + dy;
            if xx < 0 || yy < 0 || xx as usize >= w || yy as usize >= h {
                continue;
            }
            let src = color_at(sprite, sx.min(sprite.width - 1), sy.min(sprite.height - 1));
            let i = yy as usize * w + xx as usize;
            px[i] = blend(px[i], src, opacity);
        }
    }
}

fn frame(elapsed_ms: u64, animate: bool) -> u64 {
    if animate { elapsed_ms / FRAME_MS } else { 0 }
}

fn hash(n: u32) -> u32 {
    let mut x = n.wrapping_add(0x9e37_79b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn snow_at(index: u32, step: u64, w: usize, h: usize, near: bool) -> (i32, i32, Art, u8) {
    let seed = hash(index.wrapping_mul(17).wrapping_add(u32::from(near)));
    let speed = if near { 1.0 } else { 0.48 };
    let drift = if near { 0.31 } else { 0.14 };
    let x0 = (seed as usize % w.max(1)) as f64;
    let y0 = ((seed.rotate_left(11) as usize) % h.max(1)) as f64;
    let yy = (y0 + step as f64 * speed) % h.max(1) as f64;
    let xx = (x0 + step as f64 * drift + (yy * 0.12).sin() * if near { 2.3 } else { 1.2 })
        .rem_euclid(w.max(1) as f64);
    let art = match (seed >> 4) & 3 {
        0 => Art::Flake0,
        1 => Art::Flake1,
        2 => Art::Flake2,
        _ => Art::Flake3,
    };
    (xx as i32, yy as i32, art, if near { 220 } else { 112 })
}

/// Paints bokeh, stars and the distant crystal-snow layer behind the logo.
pub fn draw_behind(px: &mut [u32], width: usize, height: usize, elapsed_ms: u64, snow: bool) {
    if width == 0 || height == 0 || px.len() != width.saturating_mul(height) {
        return;
    }
    let scale = width as f32 / 440.0;
    let frame = frame(elapsed_ms, snow);
    for (i, (art, x, y)) in [
        (Art::BokehGold, 82, 35),
        (Art::BokehGreen, 135, 20),
        (Art::BokehRed, 325, 27),
        (Art::BokehGold, 371, 52),
    ]
    .into_iter()
    .enumerate()
    {
        let pulse = if snow {
            ((frame as f32 * 0.11 + i as f32).sin() * 24.0) as i16
        } else {
            0
        };
        blit(
            px,
            width,
            height,
            art,
            (x as f32 * scale) as i32,
            (y as f32 * scale) as i32,
            (25.0 * scale).round() as i32,
            (90 + pulse).clamp(40, 150) as u8,
        );
    }
    for i in 0..6u32 {
        let x = (58 + (i as usize * 61 + hash(i) as usize % 23) % 324) as i32;
        let y = (14 + hash(i + 71) as usize % 47) as i32;
        if (x - 220).abs() < 86 {
            continue;
        }
        let pulse = if snow {
            ((frame as f32 * 0.13 + i as f32 * 1.7).sin() * 50.0) as i16
        } else {
            0
        };
        blit(
            px,
            width,
            height,
            Art::Star,
            (x as f32 * scale) as i32,
            (y as f32 * scale) as i32,
            (8.0 * scale).max(2.0) as i32,
            (110 + pulse).clamp(35, 180) as u8,
        );
    }
    if snow {
        for i in 0..10 {
            let (x, y, art, alpha) = snow_at(i, frame, width, height, false);
            let size = if i % 3 == 0 { 5.0 } else { 3.5 };
            blit(
                px,
                width,
                height,
                art,
                x,
                y,
                (size * scale).max(2.0) as i32,
                alpha,
            );
        }
    } else {
        for i in 0..10 {
            let (x, y, art, alpha) = snow_at(i, 0, width, height, false);
            blit(
                px,
                width,
                height,
                art,
                x,
                y,
                (3.0 * scale).max(2.0) as i32,
                alpha,
            );
        }
    }
}

/// Paints the foreground garlands, near snow, icicles, holly and candy-cane edge.
pub fn draw_above(px: &mut [u32], width: usize, height: usize, elapsed_ms: u64, snow: bool) {
    if width == 0 || height == 0 || px.len() != width.saturating_mul(height) {
        return;
    }
    let scale = width as f32 / 440.0;
    let frame = frame(elapsed_ms, snow);
    let colors = [
        Art::BulbRed,
        Art::BulbGreen,
        Art::BulbGold,
        Art::BulbBlue,
        Art::BulbWhite,
    ];
    let glows = [
        Art::GlowRed,
        Art::GlowGreen,
        Art::GlowGold,
        Art::GlowBlue,
        Art::GlowWhite,
    ];
    // Two soft swags; bulbs chase clockwise while each color breathes independently.
    for swag in 0..2 {
        let left = (32.0 + swag as f32 * 206.0) * scale;
        let right = left + 174.0 * scale;
        for i in 0..15 {
            let t = i as f32 / 14.0;
            let x = left + (right - left) * t;
            let y = (4.0 + 9.0 * (1.0 - (t * 2.0 - 1.0).powi(2)) + swag as f32 * 2.0) * scale;
            plot(px, width, height, x as i32, y as i32, 0xff397b45, 255);
            if i % 4 == 0 {
                blit(
                    px,
                    width,
                    height,
                    Art::Dot,
                    x as i32 - 1,
                    y as i32 - 2,
                    (4.0 * scale).max(2.0) as i32,
                    210,
                );
            }
            if i % 2 != 0 {
                continue;
            }
            let phase = (i / 2 + swag * 4) % colors.len();
            let chase = ((frame as usize / 3 + i / 2 + swag * 3) % colors.len()) == phase;
            let breathe = if snow {
                (frame as f32 * 0.075 + phase as f32).sin() * 0.25 + 0.75
            } else {
                0.82
            };
            let alpha = (breathe * if chase { 255.0 } else { 145.0 }) as u8;
            let bulb_w = (8.0 * scale).max(3.0) as i32;
            blit(
                px,
                width,
                height,
                glows[phase],
                x as i32 - bulb_w,
                y as i32,
                bulb_w * 3,
                alpha / 2,
            );
            blit(
                px,
                width,
                height,
                colors[phase],
                x as i32 - bulb_w / 2,
                y as i32 + (3.0 * scale) as i32,
                bulb_w,
                alpha,
            );
        }
    }
    if snow {
        for i in 0..12 {
            let (x, y, art, alpha) = snow_at(i + 32, frame, width, height, true);
            let size = (5.0 * scale).max(2.0) as i32;
            blit(px, width, height, art, x, y, size, alpha);
        }
    } else {
        for i in 0..12 {
            let (x, y, art, alpha) = snow_at(i + 32, 0, width, height, true);
            blit(
                px,
                width,
                height,
                art,
                x,
                y,
                (3.0 * scale).max(2.0) as i32,
                alpha / 2,
            );
        }
    }
    let cap_w = width.min((width as f32 * 0.54) as usize);
    blit(
        px,
        width,
        height,
        Art::Snowcap,
        ((width - cap_w) / 2) as i32,
        0,
        cap_w as i32,
        250,
    );
    blit(
        px,
        width,
        height,
        Art::HollyLeft,
        0,
        (height as f32 * 0.07) as i32,
        (43.0 * scale) as i32,
        245,
    );
    blit(
        px,
        width,
        height,
        Art::HollyRight,
        (width as f32 - 43.0 * scale) as i32,
        (height as f32 * 0.07) as i32,
        (43.0 * scale) as i32,
        245,
    );
    // Candy-cane stripe sprites on the two narrow edges, kept outside the title safe zone.
    let edge = (5.0 * scale).max(2.0) as i32;
    for y in (height as i32 / 3..height as i32).step_by((edge as usize * 2).max(1)) {
        blit(px, width, height, Art::Stripe, 0, y, edge, 220);
        blit(
            px,
            width,
            height,
            Art::Stripe,
            width as i32 - edge,
            y,
            edge,
            220,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_sprite_atlas_has_all_twenty_three_images() {
        let sprites = sprite_index().expect("checked in atlas");
        assert_eq!(sprites.len(), 23);
        assert!(sprites.iter().all(|s| s.width > 0 && s.height > 0));
    }

    #[test]
    fn animation_clock_is_bounded_to_twenty_hertz_and_freezes_without_snow() {
        assert_eq!(frame(49, true), 0);
        assert_eq!(frame(50, true), 1);
        assert_eq!(frame(99, true), 1);
        assert_eq!(frame(100, true), 2);
        assert_eq!(frame(9999, false), 0);
    }

    #[test]
    fn snow_layer_positions_are_stable_and_inside_the_banner() {
        let a = snow_at(7, 80, 440, 96, true);
        let b = snow_at(7, 80, 440, 96, true);
        assert_eq!(a, b);
        assert!((0..440).contains(&a.0));
        assert!((0..96).contains(&a.1));
    }

    #[test]
    fn both_passes_are_safe_for_small_or_mismatched_buffers() {
        let mut tiny = vec![0xff00_0000; 4];
        draw_behind(&mut tiny, 2, 2, 1000, true);
        draw_above(&mut tiny, 2, 2, 1000, true);
        assert!(tiny.iter().all(|p| p >> 24 == 0xff));
        let mut mismatch = vec![0; 3];
        draw_behind(&mut mismatch, 2, 2, 0, false);
        draw_above(&mut mismatch, 2, 2, 0, false);
        assert_eq!(mismatch, vec![0; 3]);
    }

    #[test]
    fn disabled_snow_is_static_and_enabled_layers_animate() {
        let mut still_a = vec![0xff11_2233; 440 * 96];
        let mut still_b = still_a.clone();
        draw_behind(&mut still_a, 440, 96, 0, false);
        draw_above(&mut still_a, 440, 96, 0, false);
        draw_behind(&mut still_b, 440, 96, 4000, false);
        draw_above(&mut still_b, 440, 96, 4000, false);
        assert_eq!(still_a, still_b);

        let mut moving_a = vec![0xff11_2233; 440 * 96];
        let mut moving_b = moving_a.clone();
        draw_behind(&mut moving_a, 440, 96, 0, true);
        draw_above(&mut moving_a, 440, 96, 0, true);
        draw_behind(&mut moving_b, 440, 96, 4000, true);
        draw_above(&mut moving_b, 440, 96, 4000, true);
        assert_ne!(moving_a, moving_b);
    }
}
