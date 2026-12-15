//! A paper curl for the software renderer. Copy the visible day once, then bend
//! the free edge over the sheet. The calendar and both toolbars stay stationary.
use crate::{Bar, Theme};
use slint::{Color, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

pub fn begin(bar: &Bar) {
    let scale = bar.window().scale_factor();
    let top = (bar.get_turn_top() * scale).round();
    let height = (bar.get_day_page_height() * scale).round() as u32;
    let width = (bar.get_form_space() * scale).round() as u32;
    if top < 0.0 || width == 0 || height == 0 { return; }
    let Ok(buffer) = bar.window().take_snapshot() else { return };
    let top = top as u32;
    if top + height > buffer.height() || width > buffer.width() { return; }
    let mut sheet = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    let lines = buffer.as_slice().chunks_exact(buffer.width() as usize).skip(top as usize);
    for (row, source) in sheet.make_mut_slice().chunks_exact_mut(width as usize).zip(lines) {
        row.copy_from_slice(&source[..width as usize]);
    }
    bar.invoke_begin_turn(Image::from_rgba8(sheet));
}

fn pixel(color: Color) -> Rgba8Pixel {
    Rgba8Pixel::new(color.red(), color.green(), color.blue(), color.alpha())
}

fn blend(a: Rgba8Pixel, b: Rgba8Pixel, weight: f32) -> Rgba8Pixel {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * weight) as u8;
    Rgba8Pixel::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), 255)
}

pub fn frame(sheet: &Image, time: f32, forward: bool, theme: &Theme) -> Image {
    if time <= 0.0 { return sheet.clone(); }
    let Some(source) = sheet.to_rgba8() else { return Image::default() };
    let (width, height) = (source.width(), source.height());
    let mut output = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    let paper = pixel(theme.get_day_fold());
    let light = pixel(theme.get_day_fold_light());
    let shadow = pixel(theme.get_day_fold_shadow());
    let w = width as usize;
    let progress = time * time * (3.0 - 2.0 * time);
    let lift = (std::f32::consts::PI * progress).sin().max(0.0);
    let index = |x: usize| if forward { x } else { w - 1 - x };

    for (y, row) in output.make_mut_slice().chunks_exact_mut(w).enumerate() {
        let original = &source.as_slice()[y * w..(y + 1) * w];
        let v = y as f32 / height as f32;
        // The lower corner leads. As the page lifts, the outer edge bows
        // and the back of the sheet becomes visible between the two shadows.
        let edge = (1.0 - progress + lift * (0.06 - 0.15 * v * v)) * width as f32;
        let curl = lift * (0.10 + 0.17 * v) * width as f32;
        let lip = edge - curl;
        let cast = lift * 0.115 * width as f32;
        let start = (lip - cast * 0.5).max(0.0) as usize;
        let end = ((edge + cast).ceil() as usize).min(w);
        let flat = if forward { 0..start } else { w - start..w };
        row[flat.clone()].copy_from_slice(&original[flat]);
        for x in start..end {
            let u = x as f32 + 0.5;
            let position = index(x);
            row[position] = if u < lip {
                let t = (1.0 - (lip - u) / (cast * 0.5)).max(0.0);
                blend(original[position], shadow, t * t * lift * 0.38)
            } else if u < edge {
                let t = (u - lip) / curl;
                // Reflected ink fades into the curved paper towards the ridge.
                let reflected = (edge + (1.0 - t) * curl).min(width as f32 - 1.0) as usize;
                let ink = original[index(reflected)];
                let ridge = 1.0 - ((t - 0.68) * 1.55).abs().min(1.0);
                let back = blend(paper, light, ridge * ridge);
                let shaded = blend(back, shadow, 0.38 * t.powi(6));
                let curled = blend(shaded, ink, 0.18 * (1.0 - t));
                // Subpixel coverage at the two curved edges keeps them smooth in motion.
                let mut color = blend(original[position], curled, (u - lip + 0.5).min(1.0));
                if edge - u < 0.5 {
                    color.a = (255.0 * (edge - u + 0.5)) as u8;
                }
                color
            } else {
                let fade = (1.0 - (u - edge) / cast).max(0.0);
                Rgba8Pixel { a: (shadow.a as f32 * lift * fade * fade) as u8, ..shadow }
            };
        }
    }
    Image::from_rgba8(output)
}
