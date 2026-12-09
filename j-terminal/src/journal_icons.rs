//! The Journal app's own symbols (the kinds of entries, their states, the controls; `assets/journal/*.svg`, 16 × 16).
//! Slint would take these SVGs as fixed 16-pixel pictures and stretch them on screens scaled above 100 %, so they blur.
//! They are drawn here instead, as the Lucide icons are (icons.rs): at the size they are shown, in physical pixels,
//! eight times finer and then averaged, with the strokes, fills, circles and rounded boxes their SVG has.
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

const SVGS: &[(&str, &str)] = &[
    ("journal-bell", include_str!("../assets/journal/bell.svg")),
    ("journal-calendar", include_str!("../assets/journal/calendar.svg")),
    ("journal-cancel", include_str!("../assets/journal/cancel.svg")),
    ("journal-clock", include_str!("../assets/journal/clock.svg")),
    ("journal-details", include_str!("../assets/journal/details.svg")),
    ("journal-done", include_str!("../assets/journal/done.svg")),
    ("journal-down", include_str!("../assets/journal/down.svg")),
    ("journal-event", include_str!("../assets/journal/event.svg")),
    ("journal-icon", include_str!("../assets/journal/icon.svg")),
    ("journal-journal", include_str!("../assets/journal/journal.svg")),
    ("journal-jump", include_str!("../assets/journal/jump.svg")),
    ("journal-left", include_str!("../assets/journal/left.svg")),
    ("journal-migrated", include_str!("../assets/journal/migrated.svg")),
    ("journal-migrated-event", include_str!("../assets/journal/migrated-event.svg")),
    ("journal-note", include_str!("../assets/journal/note.svg")),
    ("journal-pause", include_str!("../assets/journal/pause.svg")),
    ("journal-pencil", include_str!("../assets/journal/pencil.svg")),
    ("journal-plan-days", include_str!("../assets/journal/plan-days.svg")),
    ("journal-plan-tomorrow", include_str!("../assets/journal/plan-tomorrow.svg")),
    ("journal-play", include_str!("../assets/journal/play.svg")),
    ("journal-priority", include_str!("../assets/journal/priority.svg")),
    ("journal-priority-event", include_str!("../assets/journal/priority-event.svg")),
    ("journal-priority-note", include_str!("../assets/journal/priority-note.svg")),
    ("journal-repeat", include_str!("../assets/journal/repeat.svg")),
    ("journal-right", include_str!("../assets/journal/right.svg")),
    ("journal-scheduled", include_str!("../assets/journal/scheduled.svg")),
    ("journal-scheduled-event", include_str!("../assets/journal/scheduled-event.svg")),
    ("journal-scheduled-multi", include_str!("../assets/journal/scheduled-multi.svg")),
    ("journal-scheduled-multi-event", include_str!("../assets/journal/scheduled-multi-event.svg")),
    ("journal-search", include_str!("../assets/journal/search.svg")),
    ("journal-stop", include_str!("../assets/journal/stop.svg")),
    ("journal-tag", include_str!("../assets/journal/tag.svg")),
    ("journal-task", include_str!("../assets/journal/task.svg")),
    ("journal-tomorrow", include_str!("../assets/journal/tomorrow.svg")),
    ("journal-trash", include_str!("../assets/journal/trash.svg")),
    ("journal-undo", include_str!("../assets/journal/undo.svg")),
];

/// One shape of a symbol: its path data, whether it is filled, and its stroke (none: not stroked).
#[derive(Clone, Debug, PartialEq)]
pub struct Shape { pub path: String, pub fill: bool, pub stroke: Option<f32> }

/// The value of `name="…"` in a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

fn number(tag: &str, name: &str) -> f32 { attribute(tag, name).and_then(|value| value.parse().ok()).unwrap_or(0.0) }

/// The shapes of an SVG (only what these symbols use: paths, circles and rectangles, with the root's stroke as default).
pub fn shapes(svg: &str) -> Vec<Shape> {
    let root = svg.split('>').next().unwrap_or_default();
    let width = attribute(root, "stroke-width").and_then(|value| value.parse().ok()).unwrap_or(1.0);
    let mut out = Vec::new();
    for part in svg.split('<').skip(1) {
        let tag = part.split('>').next().unwrap_or_default();
        let kind = tag.split_whitespace().next().unwrap_or_default();
        let path = match kind {
            "path" => attribute(tag, "d").unwrap_or_default().to_string(),
            "circle" => {
                let (cx, cy, r) = (number(tag, "cx"), number(tag, "cy"), number(tag, "r"));
                format!("M{} {}A{r} {r} 0 1 0 {} {}A{r} {r} 0 1 0 {} {}Z", cx - r, cy, cx + r, cy, cx - r, cy)
            }
            "rect" => {
                let (x, y, w, h) = (number(tag, "x"), number(tag, "y"), number(tag, "width"), number(tag, "height"));
                let r = number(tag, "rx").min(w / 2.0).min(h / 2.0);
                if r <= 0.0 { format!("M{x} {y}H{}V{}H{x}Z", x + w, y + h) } else {
                    format!("M{} {y}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}H{}A{r} {r} 0 0 1 {x} {}V{}A{r} {r} 0 0 1 {} {y}Z",
                        x + r, x + w - r, x + w, y + r, y + h - r, x + w - r, y + h, x + r, y + h - r, y + r, x + r)
                }
            }
            _ => continue,
        };
        let filled = attribute(tag, "fill").is_some_and(|fill| fill != "none");
        let stroke = match attribute(tag, "stroke") {
            Some("none") => None,
            _ => Some(attribute(tag, "stroke-width").and_then(|value| value.parse().ok()).unwrap_or(width)),
        };
        out.push(Shape { path, fill: filled, stroke });
    }
    out
}

/// The symbol `name` as a coverage mask `size` × `size` (as `icons::draw`).
pub fn draw(name: &str, size: u32) -> Option<crate::icons::Drawn> {
    let (_, svg) = SVGS.iter().find(|(known, _)| *known == name)?;
    const SAMPLES: u32 = 8;
    let size = size.max(1);
    let raster = size.checked_mul(SAMPLES)?;
    let scale = raster as f32 / 16.0;
    let mut alpha = vec![0u8; (raster * raster) as usize];
    for shape in shapes(svg) {
        let mut add = |mask: Vec<u8>| for (into, value) in alpha.iter_mut().zip(mask) { *into = into.saturating_add(value); };
        let transform = Some(Transform::scale(scale, scale));
        if shape.fill { add(Mask::new(shape.path.as_str()).style(Fill::NonZero).transform(transform).size(raster, raster).render().0); }
        if let Some(width) = shape.stroke {
            add(Mask::new(shape.path.as_str()).style(Stroke::new(width).cap(Cap::Round).join(Join::Round)).transform(transform).size(raster, raster).render().0);
        }
    }
    let mut square = vec![0u8; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut coverage = 0u32;
            for sy in 0..SAMPLES {
                let row = ((y * SAMPLES + sy) * raster + x * SAMPLES) as usize;
                coverage += alpha[row..row + SAMPLES as usize].iter().map(|value| *value as u32).sum::<u32>();
            }
            square[(y * size + x) as usize] = ((coverage + SAMPLES * SAMPLES / 2) / (SAMPLES * SAMPLES)) as u8;
        }
    }
    Some(crate::icons::Drawn { size, alpha: square })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_is_read_and_drawn_with_ink() {
        for (name, svg) in SVGS {
            assert!(!shapes(svg).is_empty(), "{name} has shapes");
            for size in [16, 24, 27] {
                let drawn = draw(name, size).unwrap();
                assert_eq!(drawn.alpha.len(), (size * size) as usize);
                // A thin line between two pixels covers neither fully (as the SVG itself would).
                assert!(drawn.alpha.iter().any(|a| *a > 140), "{name} at {size} px has ink");
            }
        }
    }

    #[test]
    fn circles_fills_and_boxes_become_paths() {
        let task = shapes(r#"<svg stroke-width="1.4"><circle cx="8" cy="8" r="2" fill="white" stroke="none" /></svg>"#);
        assert_eq!(task, vec![Shape { path: "M6 8A2 2 0 1 0 10 8A2 2 0 1 0 6 8Z".into(), fill: true, stroke: None }]);
        let boxed = shapes(r#"<svg stroke-width="1.4"><rect x="2.5" y="3.5" width="11" height="10" rx="1.5" /><path d="M5 2v3" stroke-width="2" /></svg>"#);
        assert!(boxed[0].path.starts_with("M4 3.5H12A1.5 1.5") && boxed[0].stroke == Some(1.4) && !boxed[0].fill);
        assert_eq!(boxed[1].stroke, Some(2.0));
        // The middle of the task's dot is fully covered; its corner is empty: no blur from stretching.
        let drawn = draw("journal-task", 32).unwrap();
        assert_eq!(drawn.alpha[(16 * 32 + 16) as usize], 255);
        assert_eq!(drawn.alpha[0], 0);
    }
}
