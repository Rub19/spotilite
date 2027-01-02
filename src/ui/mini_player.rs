//! Sober, compact floating mini-player mode.

use egui::{Align, Frame, Layout, Margin, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::theme::{self, Icon};
use crate::util;

use super::widgets::{SliderEvent, thin_slider_at};

/// How strongly the cover's colour shows at the top of the window.
const TINT_STRENGTH: f32 = 0.38;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let now = app.now_playing();

    app.ask_playing_tint();
    // The cover's colour comes from the top and settles into the window's.
    let glow = app
        .now_playing_tint()
        .map_or(palette.window, |tint| super::blend(palette.window, tint, TINT_STRENGTH));
    let glow = super::player_bar::eased(ui.ctx(), "mini-player-tint", glow);
    let whole = ui.max_rect();
    ui.painter().rect_filled(whole, 0.0, palette.window);
    if glow != palette.window {
        super::widgets::paint_vertical_gradient(ui, whole, glow, palette.window);
    }
    Frame::new()
        .stroke(egui::Stroke::new(1.0, palette.outline))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.expand_to_include_rect(ui.max_rect());
            let content = ui.max_rect();

            // The window moves from anywhere that is not a control.
            let drag = ui.interact(
                content,
                egui::Id::unique("mini-player-drag"),
                Sense::click_and_drag(),
            );
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                app.actions.push(Action::ToggleMiniPlayer);
            }
            // The wheel changes the volume, for which there is no slider here.
            if now.as_ref().is_some_and(|now| now.can_set_volume) {
                let notches = super::widgets::wheel_notches(ui, &drag);
                if notches != 0 {
                    app.actions
                        .push(Action::VolumeBy((notches * 5).clamp(-100, 100) as i8));
                }
            }

            // The cover fills the height; everything else sits beside it.
            let side = content.height().min(content.width() * 0.4);
            let cover_rect = Rect::from_min_size(content.min, Vec2::splat(side));
            if let Some(now) = &now {
                super::widgets::playing_cover(
                    ui,
                    &palette,
                    app.backend.art(),
                    "mini-player",
                    app.small_art(now, side),
                    cover_rect,
                    6.0,
                );
            } else {
                super::widgets::paint_cover(ui, &palette, None, cover_rect, 6.0, Icon::Music, None);
            }
            let column = Rect::from_min_max(
                pos2(cover_rect.right() + 14.0, content.top()),
                content.max,
            );
            let row = |ui: &mut egui::Ui, top: f32, height: f32, layout: Layout| {
                ui.new_child(
                    UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            pos2(column.left(), top),
                            vec2(column.width(), height),
                        ))
                        .layout(layout),
                )
            };

            // Title with the window's controls, then the artist and, when
            // the song has them, the line being sung.
            let mut head = row(ui, column.top(), 22.0, Layout::right_to_left(Align::Center));
            head.spacing_mut().item_spacing.x = 0.0;
            window_controls(app, &mut head);
            let (title, subtitle) = match &now {
                Some(now) => (now.title.clone(), now.subtitle.clone()),
                None => (
                    gettext(locale, "Nothing playing").into_owned(),
                    gettext(locale, "Pick a song, album, or playlist").into_owned(),
                ),
            };
            head.with_layout(Layout::left_to_right(Align::Center), |ui| {
                theme::text(ui, title, theme::semibold(14.0), palette.text);
            });
            let mut lines = row(ui, column.top() + 23.0, 36.0, Layout::top_down(Align::Min));
            lines.spacing_mut().item_spacing.y = 2.0;
            theme::text(&mut lines, subtitle, theme::regular(12.0), palette.secondary);
            if let Some(now) = &now
                && let Some(lyrics) = timed_lyrics(app, &now.uri)
            {
                let mut heard = now.clone();
                heard.position_ms = app.lyrics_position(now);
                if let Some(index) = current_lyric_line(lyrics, heard.position_ms) {
                    super::lyrics::sung_line(app, &mut lines, lyrics, index, &heard, &palette);
                }
                super::lyrics::wake_for_next_line(app, ui, &heard, lyrics);
            }

            let mut transport = row(
                ui,
                column.bottom() - 58.0,
                34.0,
                Layout::left_to_right(Align::Center),
            );
            transport.add_enabled_ui(now.is_some(), |ui| controls(app, ui, now.as_ref()));

            // The song's progress, as in the player bar, along the bottom.
            if let Some(now) = &now {
                let duration = now.duration_ms.max(1);
                let y = column.bottom() - 8.0;
                let time_w = 34.0;
                let time = |x: f32, align, text: String| {
                    ui.painter()
                        .text(pos2(x, y), align, text, theme::regular(11.0), palette.secondary)
                };
                time(
                    column.left(),
                    egui::Align2::LEFT_CENTER,
                    util::format_duration_ms(now.position_ms),
                );
                let end = time(
                    column.right(),
                    egui::Align2::RIGHT_CENTER,
                    super::player_bar::end_time(app, now.position_ms, duration),
                );
                super::player_bar::end_time_click(app, ui, end);
                let slider = Rect::from_min_max(
                    pos2(column.left() + time_w, y - 6.0),
                    pos2(column.right() - time_w, y + 6.0),
                );
                if let SliderEvent::Committed(fraction) = thin_slider_at(
                    ui,
                    &palette,
                    egui::Id::unique("mini-player-seek"),
                    &gettext(locale, "Playback position (%)"),
                    (now.position_ms as f32 / duration as f32).clamp(0.0, 1.0),
                    slider,
                    None,
                ) {
                    app.actions
                        .push(Action::Seek((fraction * duration as f32).round() as u32));
                }
            }
        });
}

/// Close, back to the full window and always on top, from the right.
fn window_controls(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let mut button = |ui: &mut egui::Ui, icon, color, tip: &str, action| {
        if theme::icon_button(ui, icon, 14.0, color, palette.text, tip).clicked() {
            app.actions.push(action);
        }
    };
    button(ui, Icon::X, palette.secondary, &gettext(locale, "Close"), Action::CloseWindow);
    button(
        ui,
        Icon::Expand,
        palette.secondary,
        &gettext(locale, "Full window"),
        Action::ToggleMiniPlayer,
    );
    if app.window_level_supported {
        let (icon, color, tip) = if app.settings.mini_player_on_top {
            (Icon::Pin, palette.accent, gettext(locale, "Always on top: On"))
        } else {
            (Icon::PinOff, palette.secondary, gettext(locale, "Always on top: Off"))
        };
        button(ui, icon, color, &tip, Action::ToggleMiniPlayerOnTop);
    }
}

/// Mute, the three playback buttons and the heart, spread over the width.
fn controls(app: &mut App, ui: &mut egui::Ui, now: Option<&crate::app::NowPlaying>) {
    let palette = app.palette;
    let locale = app.locale;
    let playing = now.is_some_and(|now| now.playing);
    let volume = now.map_or_else(
        || crate::app::volume_to_percent(app.local.volume),
        |now| now.volume_percent,
    );
    let side = theme::icon_button_side(ui.ctx(), 17.0);
    const PLAY: f32 = 32.0;
    ui.spacing_mut().item_spacing.x = ((ui.available_width() - side * 4.0 - PLAY) / 4.0).max(0.0);
    let mut icon = |ui: &mut egui::Ui, icon, color, tip: &str, action| {
        if theme::icon_button(ui, icon, 17.0, color, palette.text, tip).clicked() {
            app.actions.push(action);
        }
    };
    let (glyph, tip) = if volume == 0 {
        (Icon::VolumeX, gettext(locale, "Unmute"))
    } else {
        (Icon::Volume2, gettext(locale, "Mute"))
    };
    let tip = format!("{tip} \u{2022} {volume} %");
    icon(ui, glyph, palette.secondary, &tip, Action::ToggleMute);
    icon(
        ui,
        Icon::SkipBackFilled,
        palette.secondary,
        &gettext(locale, "Previous"),
        Action::Previous,
    );
    let (glyph, tip) = if playing {
        (Icon::PauseFilled, gettext(locale, "Pause"))
    } else {
        (Icon::PlayFilled, gettext(locale, "Play"))
    };
    if theme::circle_button(ui, glyph, PLAY, palette.text, palette.text, palette.window, &tip)
        .clicked()
    {
        app.actions.push(Action::TogglePlay);
    }
    if theme::icon_button(
        ui,
        Icon::SkipForwardFilled,
        17.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "Next"),
    )
    .clicked()
    {
        app.actions.push(Action::Next);
    }
    if let Some(now) = now.filter(|now| !now.is_episode) {
        let (glyph, color, tip) = if app.is_saved(&now.uri).unwrap_or(false) {
            (Icon::HeartFilled, palette.accent, gettext(locale, "Remove from Liked Songs"))
        } else {
            (Icon::Heart, palette.secondary, gettext(locale, "Save to Liked Songs"))
        };
        if theme::icon_button(ui, glyph, 17.0, color, palette.text, &tip).clicked() {
            app.actions.push(Action::ToggleSaved(now.uri.clone()));
        }
    }
}

/// The timed lyrics of the song `uri`, never those of the one before it.
fn timed_lyrics<'a>(app: &'a App, uri: &str) -> Option<&'a crate::lyrics::Lyrics> {
    let crate::model::Loadable::Loaded(Some(lyrics)) = &app.lyrics else {
        return None;
    };
    (lyrics.synced && !lyrics.instrumental && app.lyrics_uri.as_deref() == Some(uri))
        .then_some(lyrics.as_ref())
}

/// The line being sung, `None` between lines.
fn current_lyric_line(lyrics: &crate::lyrics::Lyrics, position: u32) -> Option<usize> {
    let index = lyrics.active_line(position)?;
    (!lyrics.lines.get(index)?.text.trim().is_empty()).then_some(index)
}
