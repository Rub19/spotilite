//! The dialog that makes a few lines of the lyrics into an image to share.

use std::time::Duration;

use egui::{Align, Layout, Sense, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::lyrics_poster::{HEIGHT, LyricsPoster, WIDTH, cover_at, draw, render_png};
use crate::model::{Action, Dialog, Loadable};
use crate::theme::{self, Icon};

/// More lines than this would be too small to read in a chat.
const MOST_LINES: usize = 8;

/// The scale of the card shown in the dialog.
const PREVIEW: f32 = 0.6;

/// The song the card was opened for, which may end while it is open.
pub struct Draft {
    title: String,
    artist: String,
    lines: Vec<String>,
    picked: Vec<bool>,
    tint: egui::Color32,
    cover_url: Option<String>,
    /// The cover for the preview, and for the full card.
    cover: Option<[image::RgbaImage; 2]>,
    /// The drawn card, until the choice changes.
    preview: Option<egui::TextureHandle>,
    /// The first chosen line is brought into view once.
    shown: bool,
}

impl Draft {
    /// The card, with the cover for the preview or for the full size.
    fn poster(&self, scale: f32) -> LyricsPoster {
        LyricsPoster {
            title: self.title.clone(),
            artist: self.artist.clone(),
            lines: self
                .lines
                .iter()
                .zip(&self.picked)
                .filter(|(_, picked)| **picked)
                .map(|(line, _)| line.clone())
                .collect(),
            tint: self.tint,
            cover: self
                .cover
                .as_ref()
                .map(|[small, full]| if scale < 1.0 { small } else { full }.clone()),
        }
    }

    fn count(&self) -> usize {
        self.picked.iter().filter(|picked| **picked).count()
    }

    /// Adds or removes a line; the last one stays, and no more than fit.
    fn toggle(&mut self, index: usize) {
        let count = self.count();
        let allowed = if self.picked[index] {
            count > 1
        } else {
            count < MOST_LINES
        };
        if allowed {
            self.picked[index] = !self.picked[index];
            self.preview = None;
        }
    }
}

/// The loaded lyrics' lines with words, and the one being sung.
fn words(app: &App) -> Option<(Vec<String>, usize)> {
    let now = app.now_playing()?;
    if app.lyrics_uri.as_ref() != Some(&now.uri) {
        return None;
    }
    let Loadable::Loaded(Some(lyrics)) = &app.lyrics else {
        return None;
    };
    if lyrics.instrumental {
        return None;
    }
    let sung = lyrics.active_line(now.position_ms).unwrap_or(0);
    let mut lines = Vec::new();
    let mut current = 0;
    for (index, line) in lyrics.lines.iter().enumerate() {
        let text = line.text.trim();
        if !text.chars().any(char::is_alphanumeric) {
            continue;
        }
        if index <= sung {
            current = lines.len();
        }
        lines.push(text.to_string());
    }
    // ponytail: the image draws letters one by one, left to right, which
    // Arabic and Hebrew cannot be read in. Shape them to offer the card there.
    let readable = !lines.iter().any(|line| crate::bidi::is_rtl(line));
    (readable && !lines.is_empty()).then_some((lines, current))
}

pub fn offered(app: &App) -> bool {
    words(app).is_some()
}

/// Opens the card on the line being sung and the two after it.
pub fn open(app: &mut App) {
    let (Some(now), Some((lines, current))) = (app.now_playing(), words(app)) else {
        return;
    };
    let first = current.min(lines.len().saturating_sub(3));
    let tint = app
        .now_playing_palette()
        .and_then(|palette| palette.first().copied())
        .unwrap_or_else(|| {
            let [r, g, b, _] = app.palette.accent.to_array();
            [r, g, b]
        });
    app.lyrics_card = Some(Draft {
        title: now.title.clone(),
        artist: now.subtitle.clone(),
        picked: (0..lines.len())
            .map(|index| (first..first + 3).contains(&index))
            .collect(),
        lines,
        tint: theme::Palette::dark().tint_from_art(tint),
        cover_url: now.art_url.or(now.art_small),
        cover: None,
        preview: None,
        shown: false,
    });
    app.actions.push(Action::ShowDialog(Dialog::LyricsCard));
}

/// Reads the cover once it is on this computer.
fn load_cover(app: &App, ctx: &egui::Context, draft: &mut Draft) {
    let Some(url) = draft.cover_url.clone().filter(|_| draft.cover.is_none()) else {
        return;
    };
    let art = app.backend.art();
    let Some(path) = art.cached_file(&url) else {
        art.prefetch(ctx, &url);
        ctx.request_repaint_after(Duration::from_millis(250));
        return;
    };
    draft.cover = std::fs::read(path)
        .ok()
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .map(|image| [PREVIEW, 1.0].map(|scale| cover_at(&image, scale)));
    // One that cannot be read is not tried again.
    draft.cover_url = None;
    draft.preview = None;
}

fn picture(draft: &Draft, scale: f32) -> Option<egui::ColorImage> {
    let pixmap = draw(&draft.poster(scale), scale).ok()?;
    let size = [pixmap.width() as usize, pixmap.height() as usize];
    Some(egui::ColorImage::from_rgba_premultiplied(size, pixmap.data()))
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut draft) = app.lyrics_card.take() else {
        app.actions.push(Action::CloseDialog);
        return;
    };
    load_cover(app, ctx, &mut draft);
    let palette = app.palette;
    let locale = app.locale;
    if draft.preview.is_none()
        && let Some(image) = picture(&draft, PREVIEW)
    {
        draft.preview = Some(ctx.load_texture("lyrics-card", image, egui::TextureOptions::LINEAR));
    }
    let mut open = true;
    let (mut copy, mut save, mut close) = (false, false, false);
    let response = fastframe_ui::Dialog::new("lyrics-card")
        .width(760.0)
        .padding(24.0)
        .close_button(false)
        .centered()
        .entrance(fastframe_ui::DialogEntrance::Fade)
        .show(ctx, &mut open, |ui| {
            theme::text(
                ui,
                gettext(locale, "Lyrics card"),
                theme::bold(20.0),
                palette.text,
            );
            theme::text(
                ui,
                // Translators: {count} is the most lines the card can hold.
                gettext(locale, "Choose up to {count} lines.")
                    .replace("{count}", &MOST_LINES.to_string()),
                theme::regular(13.0),
                palette.secondary,
            );
            ui.add_space(14.0);
            let room = ui.available_width();
            let height = (ctx.content_rect().height() - 230.0).clamp(200.0, 400.0);
            let shape = WIDTH as f32 / HEIGHT as f32;
            let card = vec2(height * shape, height);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.allocate_ui_with_layout(
                    vec2((room - card.x - 24.0).max(160.0), height),
                    Layout::top_down(Align::Min),
                    |ui| lines(ui, &palette, &mut draft, height),
                );
                let (rect, _) = ui.allocate_exact_size(card, Sense::hover());
                if let Some(preview) = &draft.preview {
                    egui::Image::new(preview).corner_radius(12).paint_at(ui, rect);
                }
            });
            ui.add_space(18.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ui.spacing().interact_size.y),
                Layout::right_to_left(Align::Center),
                |ui| {
                    copy = theme::pill_button(ui, &palette, &gettext(locale, "Copy the image"), true)
                        .clicked();
                    save = theme::pill_button(
                        ui,
                        &palette,
                        &gettext(locale, "Save as an image…"),
                        false,
                    )
                    .clicked();
                    close =
                        theme::pill_button(ui, &palette, &gettext(locale, "Close"), false).clicked();
                },
            );
        });
    if let Some(surface) = &response.response {
        app.dialog_rect = Some(surface.rect);
    }
    if copy && let Some(image) = picture(&draft, 1.0) {
        ctx.copy_image(image);
        app.toast(gettext(locale, "Image copied"));
    }
    if save {
        let poster = draft.poster(1.0);
        let name = crate::playlist_tools::sanitize_export_filename(&draft.title);
        app.backend.export_png(
            &gettext(locale, "Save the lyrics card"),
            &format!("{name}.png"),
            Box::new(move || render_png(&poster)),
        );
    }
    app.lyrics_card = Some(draft);
    if response.closed || !open || close {
        app.actions.push(Action::CloseDialog);
    }
}

fn lines(ui: &mut egui::Ui, palette: &theme::Palette, draft: &mut Draft, height: f32) {
    let first = draft.picked.iter().position(|picked| *picked);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (index, line) in draft.lines.iter().enumerate() {
                let picked = draft.picked[index];
                let color = if picked { palette.text } else { palette.secondary };
                let galley = ui.painter().layout(
                    line.clone(),
                    theme::medium(14.0),
                    color,
                    ui.available_width() - 52.0,
                );
                let size = vec2(ui.available_width() - 10.0, galley.size().y + 14.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, picked, line)
                });
                if picked || response.hovered() || response.has_focus() {
                    let strength = if picked { 0.1 } else { 0.05 };
                    ui.painter()
                        .rect_filled(rect, 8.0, palette.text.gamma_multiply(strength));
                }
                if picked {
                    let mark = egui::Rect::from_center_size(
                        egui::pos2(rect.right() - 18.0, rect.center().y),
                        egui::Vec2::splat(16.0),
                    );
                    theme::paint_icon(ui, Icon::Check, mark, 16.0, palette.accent);
                }
                ui.painter()
                    .galley(rect.min + vec2(12.0, 7.0), galley, color);
                if !draft.shown && first == Some(index) {
                    response.scroll_to_me(Some(Align::Center));
                }
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    clicked = Some(index);
                }
            }
        });
    draft.shown = true;
    if let Some(index) = clicked {
        draft.toggle(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_keeps_between_one_line_and_the_most_that_fit() {
        let mut draft = Draft {
            title: String::new(),
            artist: String::new(),
            lines: vec!["la".into(); 12],
            picked: vec![false; 12],
            tint: egui::Color32::BLACK,
            cover_url: None,
            cover: None,
            preview: None,
            shown: false,
        };
        for index in 0..12 {
            draft.toggle(index);
        }
        assert_eq!(draft.poster(1.0).lines.len(), MOST_LINES);
        for index in 0..12 {
            draft.toggle(index);
        }
        assert!(draft.count() >= 1);
    }
}
