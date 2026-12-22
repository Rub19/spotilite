//! Renders a shareable Spotilite Wrapped PNG poster card offline using tiny-skia, skrifa, and Inter.

use std::io::Cursor;

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider as _};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, Rect,
    SpreadMode, Transform,
};

use crate::stats::Summary;
use crate::theme::Palette;

pub const CARD_WIDTH: u32 = 900;
pub const CARD_HEIGHT: u32 = 1180;

#[derive(Clone, Debug)]
pub struct WrappedExport {
    pub period_title: String,
    pub listener_name: String,
    pub summary: Summary,
    pub palette: Palette,
    pub labels: WrappedLabels,
    pub cover_path: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug)]
pub struct WrappedLabels {
    pub brand: String,
    pub minutes_label: String,
    pub plays_label: String,
    pub artists_label: String,
    pub days_label: String,
    pub top_artists_heading: String,
    pub top_songs_heading: String,
    /// The plays of a row, with `{count}` for the number.
    pub row_plays: String,
}

impl Default for WrappedLabels {
    fn default() -> Self {
        Self {
            brand: "SPOTILITE WRAPPED".to_string(),
            minutes_label: "MINUTES".to_string(),
            plays_label: "PLAYS".to_string(),
            artists_label: "ARTISTS".to_string(),
            days_label: "ACTIVE DAYS".to_string(),
            top_artists_heading: "TOP ARTISTS".to_string(),
            top_songs_heading: "TOP SONGS".to_string(),
            row_plays: "{count} plays".to_string(),
        }
    }
}

pub fn render_png(data: &WrappedExport) -> Result<Vec<u8>, String> {
    let mut pixmap =
        Pixmap::new(CARD_WIDTH, CARD_HEIGHT).ok_or("failed to allocate wrapped canvas")?;

    let bg_top = skia_color(data.palette.window, 255);
    let bg_bottom = skia_color(mix(data.palette.window, data.palette.accent, 0.14), 255);
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(CARD_WIDTH as f32, CARD_HEIGHT as f32),
        vec![
            GradientStop::new(0.0, bg_top),
            GradientStop::new(1.0, bg_bottom),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let mut paint = Paint::default();
        paint.shader = shader;
        pixmap.fill_rect(
            Rect::from_xywh(0.0, 0.0, CARD_WIDTH as f32, CARD_HEIGHT as f32).unwrap(),
            &paint,
            Transform::identity(),
            None,
        );
    }

    let font = FontRef::new(fastframe_fonts::INTER).map_err(|e| e.to_string())?;
    let accent = skia_color(data.palette.accent, 255);
    let text = skia_color(data.palette.text, 255);
    let secondary = skia_color(data.palette.secondary, 255);
    let card_fill = skia_color(data.palette.surface, 230);
    let stroke = skia_color(data.palette.outline, 255);

    draw_text(
        &mut pixmap,
        &font,
        48.0,
        82.0,
        16.0,
        700.0,
        accent,
        &data.labels.brand,
        800.0,
    );
    draw_text(
        &mut pixmap,
        &font,
        48.0,
        134.0,
        44.0,
        700.0,
        text,
        &data.period_title,
        800.0,
    );
    if !data.listener_name.trim().is_empty() {
        draw_text(
            &mut pixmap,
            &font,
            48.0,
            168.0,
            19.0,
            500.0,
            secondary,
            &data.listener_name,
            800.0,
        );
    }

    // Optional top cover art thumbnail on top-right.
    if let Some(path) = &data.cover_path
        && let Ok(bytes) = std::fs::read(path)
        && let Ok(img) = image::load_from_memory(&bytes)
    {
        let thumb = img
            .resize_to_fill(128, 128, image::imageops::FilterType::Triangle)
            .to_rgba8();
        blit_rounded_rgba(&mut pixmap, &thumb, CARD_WIDTH as i32 - 48 - 128, 52, 14.0);
    }

    // 4 KPI cards row.
    let total_minutes = data.summary.listened_ms / 60_000;
    let kpis = [
        (format!("{total_minutes}"), data.labels.minutes_label.as_str()),
        (format!("{}", data.summary.plays), data.labels.plays_label.as_str()),
        (
            format!("{}", data.summary.artist_count),
            data.labels.artists_label.as_str(),
        ),
        (
            format!("{}", data.summary.active_days),
            data.labels.days_label.as_str(),
        ),
    ];
    let gap = 16.0;
    let card_w = (CARD_WIDTH as f32 - 96.0 - gap * 3.0) / 4.0;
    for (idx, (val, lbl)) in kpis.iter().enumerate() {
        let x = 48.0 + idx as f32 * (card_w + gap);
        let y = 212.0;
        fill_rounded_rect(&mut pixmap, x, y, card_w, 108.0, 14.0, card_fill);
        stroke_rounded_rect(&mut pixmap, x, y, card_w, 108.0, 14.0, stroke);
        draw_text(&mut pixmap, &font, x + 18.0, y + 54.0, 32.0, 700.0, text, val, card_w - 32.0);
        draw_text(
            &mut pixmap,
            &font,
            x + 18.0,
            y + 84.0,
            12.5,
            600.0,
            secondary,
            lbl,
            card_w - 32.0,
        );
    }

    // Two ranking cards: Top Artists & Top Songs.
    let col_w = (CARD_WIDTH as f32 - 96.0 - 20.0) / 2.0;
    let list_y = 352.0;
    let list_h = 720.0;
    for (col_idx, (heading, items)) in [
        (&data.labels.top_artists_heading, &data.summary.artists),
        (&data.labels.top_songs_heading, &data.summary.songs),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 48.0 + col_idx as f32 * (col_w + 20.0);
        fill_rounded_rect(&mut pixmap, x, list_y, col_w, list_h, 16.0, card_fill);
        stroke_rounded_rect(&mut pixmap, x, list_y, col_w, list_h, 16.0, stroke);
        draw_text(
            &mut pixmap,
            &font,
            x + 24.0,
            list_y + 44.0,
            15.0,
            700.0,
            accent,
            heading,
            col_w - 48.0,
        );

        let max_plays = items.first().map(|r| r.plays.max(1)).unwrap_or(1) as f32;
        for (rank, item) in items.iter().take(8).enumerate() {
            let row_y = list_y + 78.0 + rank as f32 * 78.0;
            let num = format!("#{}", rank + 1);
            draw_text(
                &mut pixmap,
                &font,
                x + 24.0,
                row_y + 24.0,
                18.0,
                700.0,
                if rank == 0 { accent } else { secondary },
                &num,
                40.0,
            );
            draw_text(
                &mut pixmap,
                &font,
                x + 70.0,
                row_y + 24.0,
                18.0,
                600.0,
                text,
                &item.name,
                col_w - 94.0,
            );
            let plays = data.labels.row_plays.replace("{count}", &item.plays.to_string());
            let sub = if item.by.is_empty() {
                plays
            } else {
                format!("{plays} \u{2022} {}", item.by)
            };
            draw_text(
                &mut pixmap,
                &font,
                x + 70.0,
                row_y + 46.0,
                13.5,
                400.0,
                secondary,
                &sub,
                col_w - 94.0,
            );
            let bar_w = ((col_w - 94.0) * (item.plays as f32 / max_plays)).max(6.0);
            fill_rounded_rect(
                &mut pixmap,
                x + 70.0,
                row_y + 56.0,
                bar_w,
                4.0,
                2.0,
                if rank == 0 {
                    accent
                } else {
                    skia_color(data.palette.accent, 140)
                },
            );
        }
    }

    draw_text(
        &mut pixmap,
        &font,
        48.0,
        CARD_HEIGHT as f32 - 42.0,
        14.0,
        500.0,
        secondary,
        "Spotilite",
        800.0,
    );

    encode_png(pixmap)
}

pub(crate) fn encode_png(pixmap: Pixmap) -> Result<Vec<u8>, String> {
    let (width, height) = (pixmap.width(), pixmap.height());
    // Unpremultiply tiny-skia RGBA for PNG encoding.
    let mut rgba = pixmap.take();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = f32::from(a) / 255.0;
            px[0] = (f32::from(px[0]) / af).min(255.0) as u8;
            px[1] = (f32::from(px[1]) / af).min(255.0) as u8;
            px[2] = (f32::from(px[2]) / af).min(255.0) as u8;
        }
    }
    let mut out = Vec::new();
    let encoder = PngEncoder::new(Cursor::new(&mut out));
    encoder
        .write_image(&rgba, width, height, ColorType::Rgba8.into())
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn skia_color(c: egui::Color32, alpha: u8) -> Color {
    let [r, g, b, _] = c.to_array();
    Color::from_rgba8(r, g, b, alpha)
}

fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    a.lerp_to_gamma(b, t)
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

fn stroke_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke {
        width: 1.0,
        ..Default::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

pub(crate) fn blit_rounded_rgba(pixmap: &mut Pixmap, src: &image::RgbaImage, ox: i32, oy: i32, radius: f32) {
    let w = src.width() as i32;
    let h = src.height() as i32;
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();
    for py in 0..h {
        let dy = oy + py;
        if dy < 0 || dy >= ph {
            continue;
        }
        for px in 0..w {
            let dx = ox + px;
            if dx < 0 || dx >= pw {
                continue;
            }
            let cover =
                rounded_coverage(px as f32 + 0.5, py as f32 + 0.5, w as f32, h as f32, radius);
            let sp = src.get_pixel(px as u32, py as u32).0;
            let a = f32::from(sp[3]) / 255.0 * cover;
            if a <= 0.0 {
                continue;
            }
            let idx = ((dy * pw + dx) * 4) as usize;
            // tiny-skia's pixels are premultiplied.
            for (channel, value) in [sp[0], sp[1], sp[2], 255].into_iter().enumerate() {
                let under = f32::from(data[idx + channel]);
                data[idx + channel] = (f32::from(value) * a + under * (1.0 - a)).round() as u8;
            }
        }
    }
}

/// How much of the pixel around a point lies inside the rounded corners.
fn rounded_coverage(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = if x < r {
        r - x
    } else if x > w - r {
        x - (w - r)
    } else {
        0.0
    };
    let cy = if y < r {
        r - y
    } else if y > h - r {
        y - (h - r)
    } else {
        0.0
    };
    (r - (cx * cx + cy * cy).sqrt() + 0.5).clamp(0.0, 1.0)
}

struct SkiaPen {
    pb: PathBuilder,
    ox: f32,
    oy: f32,
}

impl OutlinePen for SkiaPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.ox + x, self.oy - y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.ox + x, self.oy - y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.pb
            .quad_to(self.ox + cx0, self.oy - cy0, self.ox + x, self.oy - y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.ox + cx0,
            self.oy - cy0,
            self.ox + cx1,
            self.oy - cy1,
            self.ox + x,
            self.oy - y,
        );
    }

    fn close(&mut self) {
        self.pb.close();
    }
}

/// The face that draws `ch`, Inter or else an installed font, and its glyph.
fn glyph_for<'a>(font: &FontRef<'a>, ch: char) -> Option<(FontRef<'a>, skrifa::GlyphId)> {
    if let Some(id) = font.charmap().map(ch) {
        return Some((font.clone(), id));
    }
    fastframe_fonts::system::fallbacks().iter().find_map(|face| {
        let font = FontRef::from_index(face.bytes, face.index).ok()?;
        let id = font.charmap().map(ch)?;
        Some((font, id))
    })
}

fn char_width(font: &FontRef<'_>, ch: char, size_px: f32, weight: f32) -> f32 {
    glyph_for(font, ch)
        .and_then(|(face, id)| {
            let loc = face.axes().location(&[("wght", weight)]);
            face.glyph_metrics(Size::new(size_px), &loc).advance_width(id)
        })
        .unwrap_or(size_px * 0.45)
}

pub(crate) fn text_width(font: &FontRef<'_>, text: &str, size_px: f32, weight: f32) -> f32 {
    text.chars()
        .map(|ch| char_width(font, ch, size_px, weight))
        .sum()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_text(
    pixmap: &mut Pixmap,
    font: &FontRef<'_>,
    x: f32,
    baseline_y: f32,
    size_px: f32,
    weight: f32,
    color: Color,
    text: &str,
    max_width: f32,
) {
    let mut chars: Vec<(char, f32)> = text
        .chars()
        .map(|ch| (ch, char_width(font, ch, size_px, weight)))
        .collect();
    if chars.iter().map(|(_, width)| width).sum::<f32>() > max_width {
        let ellipsis = char_width(font, '…', size_px, weight);
        let mut used = ellipsis;
        let keep = chars
            .iter()
            .take_while(|(_, width)| {
                used += width;
                used <= max_width
            })
            .count();
        chars.truncate(keep);
        chars.push(('…', ellipsis));
    }

    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let mut cursor_x = x;
    for (ch, width) in chars {
        if let Some((face, id)) = glyph_for(font, ch)
            && let Some(glyph) = face.outline_glyphs().get(id)
        {
            let loc = face.axes().location(&[("wght", weight)]);
            let loc_ref: LocationRef<'_> = (&loc).into();
            let mut pen = SkiaPen {
                pb: PathBuilder::new(),
                ox: cursor_x,
                oy: baseline_y,
            };
            let settings = DrawSettings::unhinted(Size::new(size_px), loc_ref);
            if glyph.draw(settings, &mut pen).is_ok()
                && let Some(path) = pen.pb.finish()
            {
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
        cursor_x += width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Ranked;

    #[test]
    fn renders_valid_png_poster() {
        let ranked = |name: &str, by: &str| {
            (0..8)
                .map(|rank| Ranked {
                    name: name.into(),
                    by: by.into(),
                    plays: 31 - rank * 3,
                    ..Default::default()
                })
                .collect::<Vec<_>>()
        };
        let export = WrappedExport {
            period_title: "December 2026".into(),
            listener_name: "Rub19".into(),
            summary: Summary {
                plays: 142,
                listened_ms: 28_500_000,
                artist_count: 34,
                active_days: 19,
                unique_tracks: 87,
                artists: ranked("Daft Punk", ""),
                songs: ranked("Veridis Quo", "Daft Punk"),
                ..Default::default()
            },
            palette: Palette::dark(),
            labels: WrappedLabels::default(),
            cover_path: std::env::var_os("POPUP_COVER").map(Into::into),
        };
        let png = render_png(&export).unwrap();
        // For a look at it.
        if let Some(path) = std::env::var_os("POSTER_OUT") {
            std::fs::write(path, &png).unwrap();
        }
        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!(decoded.width(), CARD_WIDTH);
        assert_eq!(decoded.height(), CARD_HEIGHT);
    }
}
