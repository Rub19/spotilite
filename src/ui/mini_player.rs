//! Sober, compact floating mini-player mode.

use egui::{Align, Frame, Layout, Margin, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::theme::{self, Icon};
use crate::util;

use super::widgets::{SliderEvent, thin_slider_at};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let now = app.now_playing();

    Frame::new()
        .fill(palette.window)
        .stroke(egui::Stroke::new(1.0, palette.outline))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.expand_to_include_rect(ui.max_rect());
            let content = ui.max_rect();

            // Header row: draggable strip on the left, compact controls on the right.
            let header_h = 24.0;
            let header_rect =
                Rect::from_min_size(content.min, vec2(content.width(), header_h));
            let mut drag_rect = header_rect;
            drag_rect.set_right((header_rect.right() - 96.0).max(header_rect.left()));
            let drag = ui.interact(
                drag_rect,
                egui::Id::unique("mini-player-drag"),
                Sense::click_and_drag(),
            );
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                app.actions.push(Action::ToggleMiniPlayer);
            }

            let mut header_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(header_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            theme::text(
                &mut header_ui,
                "Spotilite",
                theme::semibold(11.5),
                palette.dim,
            );
            header_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if theme::icon_button(
                    ui,
                    Icon::X,
                    15.0,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Close"),
                )
                .clicked()
                {
                    app.actions.push(Action::CloseWindow);
                }
                if theme::icon_button(
                    ui,
                    Icon::Expand,
                    15.0,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Full window"),
                )
                .clicked()
                {
                    app.actions.push(Action::ToggleMiniPlayer);
                }
                if app.window_level_supported {
                    let on_top = app.settings.mini_player_on_top;
                    let (icon, color, tip) = if on_top {
                        (
                            Icon::Pin,
                            palette.accent,
                            gettext(locale, "Always on top: On"),
                        )
                    } else {
                        (
                            Icon::PinOff,
                            palette.secondary,
                            gettext(locale, "Always on top: Off"),
                        )
                    };
                    if theme::icon_button(ui, icon, 15.0, color, palette.text, &tip).clicked() {
                        app.actions.push(Action::ToggleMiniPlayerOnTop);
                    }
                }
            });

            // Track info row: cover art + title/artist + active synced lyric line.
            let cover_size = 54.0;
            let row_rect = Rect::from_min_size(
                pos2(content.left(), content.top() + header_h + 6.0),
                vec2(content.width(), cover_size),
            );
            let cover_rect = Rect::from_min_size(row_rect.min, Vec2::splat(cover_size));

            if let Some(now) = &now {
                super::widgets::playing_cover(
                    ui,
                    &palette,
                    app.backend.art(),
                    "mini-player",
                    app.small_art(now, cover_size),
                    cover_rect,
                    6.0,
                );
            } else {
                super::widgets::paint_cover(
                    ui,
                    &palette,
                    None,
                    cover_rect,
                    6.0,
                    Icon::Music,
                    None,
                );
            }

            let text_left = cover_rect.right() + 10.0;
            let text_rect = Rect::from_min_max(
                pos2(text_left, row_rect.top()),
                pos2(row_rect.right(), row_rect.bottom()),
            );
            let mut text_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            text_ui.spacing_mut().item_spacing.y = 2.0;

            if let Some(now) = &now {
                theme::text(
                    &mut text_ui,
                    &now.title,
                    theme::semibold(13.5),
                    palette.text,
                );
                theme::text(
                    &mut text_ui,
                    &now.subtitle,
                    theme::regular(12.0),
                    palette.secondary,
                );
                if let Some(lyric) = current_lyric_line(app, &now.uri, now.position_ms) {
                    theme::text(
                        &mut text_ui,
                        lyric,
                        theme::regular(11.5),
                        palette.accent,
                    );
                }
            } else {
                theme::text(
                    &mut text_ui,
                    gettext(locale, "Nothing playing"),
                    theme::medium(13.5),
                    palette.secondary,
                );
                theme::text(
                    &mut text_ui,
                    gettext(locale, "Pick a song, album, or playlist"),
                    theme::regular(11.5),
                    palette.dim,
                );
            }

            // Bottom transport + slim progress slider.
            let bottom_y = (content.bottom() - 44.0).max(row_rect.bottom() + 6.0);
            let transport_rect = Rect::from_min_size(
                pos2(content.left(), bottom_y),
                vec2(content.width(), 28.0),
            );
            let playing = now.as_ref().is_some_and(|n| n.playing);
            let can_control = now.is_some();

            let mut tr_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(transport_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            tr_ui.spacing_mut().item_spacing.x = 6.0;

            let volume = now
                .as_ref()
                .map(|n| n.volume_percent)
                .unwrap_or_else(|| crate::app::volume_to_percent(app.local.volume));
            if theme::icon_button(
                &mut tr_ui,
                if volume == 0 {
                    Icon::VolumeX
                } else {
                    Icon::Volume2
                },
                16.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Mute"),
            )
            .clicked()
            {
                app.actions.push(Action::ToggleMute);
            }

            tr_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if let Some(n) = &now
                    && !n.is_episode
                {
                    let saved = app.is_saved(&n.uri).unwrap_or(false);
                    if theme::icon_button(
                        ui,
                        if saved {
                            Icon::HeartFilled
                        } else {
                            Icon::Heart
                        },
                        16.0,
                        if saved {
                            palette.accent
                        } else {
                            palette.secondary
                        },
                        palette.text,
                        &if saved {
                            gettext(locale, "Remove from Liked Songs")
                        } else {
                            gettext(locale, "Save to Liked Songs")
                        },
                    )
                    .clicked()
                    {
                        app.actions.push(Action::ToggleSaved(n.uri.clone()));
                    }
                }

                ui.add_enabled_ui(can_control, |ui| {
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
                    if theme::circle_button(
                        ui,
                        if playing {
                            Icon::PauseFilled
                        } else {
                            Icon::PlayFilled
                        },
                        28.0,
                        palette.text,
                        palette.text,
                        palette.window,
                        &if playing {
                            gettext(locale, "Pause")
                        } else {
                            gettext(locale, "Play")
                        },
                    )
                    .clicked()
                    {
                        app.actions.push(Action::TogglePlay);
                    }
                    if theme::icon_button(
                        ui,
                        Icon::SkipBackFilled,
                        17.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Previous"),
                    )
                    .clicked()
                    {
                        app.actions.push(Action::Previous);
                    }
                });
            });

            // Slim progress bar at the bottom edge of the card.
            let slider_y = content.bottom() - 10.0;
            let time_w = 34.0;
            let slider_rect = Rect::from_min_max(
                pos2(content.left() + time_w + 6.0, slider_y - 6.0),
                pos2(content.right() - time_w - 6.0, slider_y + 6.0),
            );
            let (pos_ms, dur_ms) = now
                .as_ref()
                .map(|n| (n.position_ms, n.duration_ms.max(1)))
                .unwrap_or((0, 1));
            let fraction = if now.is_some() {
                (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pos_label = if now.is_some() {
                util::format_duration_ms(pos_ms)
            } else {
                "—".to_string()
            };
            let dur_label = if now.is_some() {
                util::format_duration_ms(dur_ms)
            } else {
                "—".to_string()
            };

            let mut left_t = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        pos2(content.left(), slider_y - 7.0),
                        vec2(time_w, 14.0),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            theme::text(&mut left_t, &pos_label, theme::regular(10.5), palette.dim);

            let mut right_t = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        pos2(content.right() - time_w, slider_y - 7.0),
                        vec2(time_w, 14.0),
                    ))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            theme::text(&mut right_t, &dur_label, theme::regular(10.5), palette.dim);

            if slider_rect.width() > 20.0 && now.is_some() {
                let seek_label = gettext(locale, "Position");
                if let SliderEvent::Committed(new_frac) = thin_slider_at(
                    ui,
                    &palette,
                    egui::Id::unique("mini-player-seek"),
                    &seek_label,
                    fraction,
                    slider_rect,
                    None,
                ) {
                    let target = (new_frac * dur_ms as f32).round() as u32;
                    app.actions.push(Action::Seek(target));
                }
            }
        });
}

fn current_lyric_line<'a>(app: &'a App, uri: &str, position_ms: u32) -> Option<&'a str> {
    let crate::model::Loadable::Loaded(Some(lyrics)) = &app.lyrics else {
        return None;
    };
    if !lyrics.synced || lyrics.instrumental || lyrics.lines.is_empty() {
        return None;
    }
    let offset = app.settings.lyrics_offsets.get(uri).copied().unwrap_or(0);
    let shifted = (i64::from(position_ms) + i64::from(offset))
        .clamp(0, i64::from(u32::MAX)) as u32;
    let idx = lyrics.active_line(shifted)?;
    lyrics
        .lines
        .get(idx)
        .map(|line| line.text.trim())
        .filter(|text| !text.is_empty())
}
