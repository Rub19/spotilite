//! Draws a few lines of a song's lyrics as an image to share, offline.

use skrifa::FontRef;
use tiny_skia::{
    Color, GradientStop, LinearGradient, Paint, Pixmap, Point, Rect, SpreadMode, Transform,
};

use crate::wrapped_poster::{blit_rounded_rgba, draw_text, text_width};

/// A 4:5 portrait, which chats and stories show whole.
pub const WIDTH: u32 = 1080;
pub const HEIGHT: u32 = 1350;

const MARGIN: f32 = 88.0;
const COVER: f32 = 168.0;
const LYRICS_TOP: f32 = 330.0;
const LYRICS_BOTTOM: f32 = 1190.0;
const LARGEST: f32 = 84.0;
const SMALLEST: f32 = 24.0;
const WEIGHT: f32 = 750.0;

#[derive(Clone, Debug)]
pub struct LyricsPoster {
    pub title: String,
    pub artist: String,
    pub lines: Vec<String>,
    /// The cover's dark tint, which white text is readable on.
    pub tint: egui::Color32,
    /// From `cover_at`, for the scale the card is drawn at.
    pub cover: Option<image::RgbaImage>,
}

/// The cover at the size `draw` shows it at `scale`. Resized once, not each
/// time the card is drawn.
pub fn cover_at(cover: &image::DynamicImage, scale: f32) -> image::RgbaImage {
    let side = (COVER * scale).round() as u32;
    cover
        .resize_to_fill(side, side, image::imageops::FilterType::Triangle)
        .to_rgba8()
}

/// Draws the card at `scale` times its full size.
pub fn draw(poster: &LyricsPoster, scale: f32) -> Result<Pixmap, String> {
    let (width, height) = (WIDTH as f32 * scale, HEIGHT as f32 * scale);
    let mut pixmap = Pixmap::new(width.round() as u32, height.round() as u32)
        .ok_or("failed to allocate the lyrics card")?;
    let shade = |by: f32| {
        let [r, g, b, _] = poster.tint.to_array();
        let channel = |value: u8| (f32::from(value) * by).round().clamp(0.0, 255.0) as u8;
        Color::from_rgba8(channel(r), channel(g), channel(b), 255)
    };
    let mut paint = Paint::default();
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(width * 0.35, height),
        vec![
            GradientStop::new(0.0, shade(1.55)),
            GradientStop::new(1.0, shade(0.6)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .ok_or("failed to draw the lyrics card")?;
    let page = Rect::from_xywh(0.0, 0.0, width, height).ok_or("an empty lyrics card")?;
    pixmap.fill_rect(page, &paint, Transform::identity(), None);

    let font = FontRef::new(fastframe_fonts::INTER).map_err(|error| error.to_string())?;
    let white = |alpha: u8| Color::from_rgba8(255, 255, 255, alpha);
    let mut text = |x: f32, y: f32, size: f32, weight: f32, alpha: u8, words: &str| {
        draw_text(
            &mut pixmap,
            &font,
            x * scale,
            y * scale,
            size * scale,
            weight,
            white(alpha),
            words,
            (WIDTH as f32 - MARGIN - x) * scale,
        );
    };

    let beside = if poster.cover.is_some() {
        MARGIN + COVER + 32.0
    } else {
        MARGIN
    };
    text(beside, 176.0, 44.0, 700.0, 255, &poster.title);
    text(beside, 226.0, 32.0, 500.0, 205, &poster.artist);
    text(MARGIN, 1268.0, 27.0, 600.0, 170, "Spotilite");

    let (size, rows) = fitted(&font, &poster.lines);
    let block = block_height(size, &rows);
    let mut top = LYRICS_TOP + (LYRICS_BOTTOM - LYRICS_TOP - block).max(0.0) / 2.0;
    for (index, line) in rows.iter().enumerate() {
        if index > 0 {
            top += size * LINE_GAP;
        }
        for row in line {
            text(MARGIN, top + size, size, WEIGHT, 255, row);
            top += size * ROW_HEIGHT;
        }
    }

    if let Some(cover) = &poster.cover {
        blit_rounded_rgba(
            &mut pixmap,
            cover,
            (MARGIN * scale) as i32,
            (96.0 * scale) as i32,
            18.0 * scale,
        );
    }
    Ok(pixmap)
}

pub fn render_png(poster: &LyricsPoster) -> Result<Vec<u8>, String> {
    crate::wrapped_poster::encode_png(draw(poster, 1.0)?)
}

const ROW_HEIGHT: f32 = 1.2;
const LINE_GAP: f32 = 0.42;
const SIZE_STEP: f32 = 3.0;

fn block_height(size: f32, rows: &[Vec<String>]) -> f32 {
    let count: usize = rows.iter().map(Vec::len).sum();
    size * (count as f32 * ROW_HEIGHT + rows.len().saturating_sub(1) as f32 * LINE_GAP)
}

/// The largest text that holds every line, and the lines wrapped at it.
fn fitted(font: &FontRef<'_>, lines: &[String]) -> (f32, Vec<Vec<String>>) {
    let wrapped = |size: f32| -> Vec<Vec<String>> {
        lines.iter().map(|line| wrap(font, line, size)).collect()
    };
    let mut sizes = Vec::new();
    let mut size = LARGEST;
    while size > SMALLEST {
        sizes.push(size);
        size -= SIZE_STEP;
    }
    // Smaller text never takes more rows, so a few sizes tell.
    let first = sizes.partition_point(|&size| {
        block_height(size, &wrapped(size)) > LYRICS_BOTTOM - LYRICS_TOP
    });
    let size = sizes.get(first).copied().unwrap_or(SMALLEST);
    (size, wrapped(size))
}

/// Breaks at spaces, and inside a word only when it is wider than the card,
/// as in the scripts written without spaces.
fn wrap(font: &FontRef<'_>, line: &str, size: f32) -> Vec<String> {
    let room = WIDTH as f32 - MARGIN * 2.0;
    // Text is drawn without kerning, so widths add up.
    let measure = |text: &str| text_width(font, text, size, WEIGHT);
    let space = measure(" ");
    let mut rows = vec![String::new()];
    // The width of the last row.
    let mut used = 0.0;
    for word in line.split_whitespace() {
        let row = rows.last_mut().expect("starts with a row");
        let gap = if row.is_empty() { 0.0 } else { space };
        let width = measure(word);
        if used + gap + width <= room {
            if !row.is_empty() {
                row.push(' ');
            }
            row.push_str(word);
            used += gap + width;
            continue;
        }
        if !row.is_empty() {
            rows.push(String::new());
        }
        used = 0.0;
        for ch in word.chars() {
            let width = measure(ch.encode_utf8(&mut [0; 4]));
            let row = rows.last_mut().expect("starts with a row");
            if used + width > room && !row.is_empty() {
                rows.push(ch.to_string());
                used = width;
            } else {
                row.push(ch);
                used += width;
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poster(lines: &[&str]) -> LyricsPoster {
        LyricsPoster {
            title: "Rosewood".into(),
            artist: "Bonobo".into(),
            lines: lines.iter().map(|line| line.to_string()).collect(),
            tint: crate::theme::Palette::dark().tint_from_art([40, 90, 200]),
            cover: Some(image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 60, 90, 255]))),
        }
    }

    #[test]
    fn the_card_is_a_png_of_its_full_size() {
        let png = render_png(&poster(&["One line", "and another"])).unwrap();
        let image = image::load_from_memory(&png).unwrap();
        assert_eq!((image.width(), image.height()), (WIDTH, HEIGHT));
    }

    #[test]
    fn every_word_is_kept_and_fits_the_card() {
        let font = FontRef::new(fastframe_fonts::INTER).unwrap();
        let long = "a rather long line that goes on and on until it cannot fit one row";
        let unbroken = "w".repeat(90);
        for line in [long, &unbroken] {
            let lines = vec![line.to_string(); 8];
            let (size, rows) = fitted(&font, &lines);
            assert!(block_height(size, &rows) <= LYRICS_BOTTOM - LYRICS_TOP, "{size}");
            // No larger size fits.
            let mut larger = size + SIZE_STEP;
            while larger <= LARGEST {
                let rows: Vec<_> = lines.iter().map(|line| wrap(&font, line, larger)).collect();
                assert!(block_height(larger, &rows) > LYRICS_BOTTOM - LYRICS_TOP, "{larger}");
                larger += SIZE_STEP;
            }
            let kept: String = rows[0].concat().replace(' ', "");
            assert_eq!(kept, line.replace(' ', ""));
            for row in rows.iter().flatten() {
                assert!(text_width(&font, row, size, WEIGHT) <= WIDTH as f32 - MARGIN * 2.0);
            }
        }
    }
}
