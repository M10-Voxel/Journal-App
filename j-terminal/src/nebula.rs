//! The original foil is printed in two complementary colours. The red and cyan channels of
//! tag.png encode their coverage, including the frosted band. Greys (the stub and its punch)
//! have equal channels and keep their original colour.
use std::{cell::RefCell, collections::VecDeque, sync::LazyLock};

static PLATE: LazyLock<image::RgbaImage> = LazyLock::new(|| {
    image::load_from_memory(include_bytes!("../assets/nebula/tag.png")).expect("bundled ticket plate").to_rgba8()
});

pub fn foil(hex: &str) -> Option<slint::Image> {
    let rgb = crate::calendar::parse_color(hex)?;
    thread_local! {
        static CACHE: RefCell<VecDeque<([u8; 3], slint::Image)>> = RefCell::default();
    }
    Some(CACHE.with_borrow_mut(|cache| {
        if let Some((_, image)) = cache.iter().find(|(color, _)| color == &rgb) { return image.clone(); }
        let low = *rgb.iter().min().unwrap() as f32;
        let range = *rgb.iter().max().unwrap() as f32 - low;
        // A neutral tag takes red as its hue, as the desk's HSL conversion does.
        let hue = if range == 0.0 { [1.0, 0.0, 0.0] } else { rgb.map(|channel| (channel as f32 - low) / range) };
        let mut pixels = PLATE.clone();
        for pixel in pixels.pixels_mut() {
            let [red, cyan, _, alpha] = pixel.0;
            let channels = hue.map(|weight| (cyan as f32 + weight * (red as f32 - cyan as f32)).round() as u8);
            pixel.0 = [channels[0], channels[1], channels[2], alpha];
        }
        let image = crate::note_images::to_slint(&pixels);
        if cache.len() == 6 { cache.pop_front(); }
        cache.push_back((rgb, image.clone()));
        image
    }))
}
