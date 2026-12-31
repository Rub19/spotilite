//! The sound studio: a mixing desk for the instruments, ready-made moods, and
//! the fine controls, each on its own page.

use egui::{
    Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, pos2, vec2,
};

use super::widgets::{self, SliderEvent};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::sound::{self, MIXES, MOODS, PARTS, Sound};
use crate::theme::{self, Icon, Palette};

/// The instruments in the order of [`sound::VOICE`] and the rest: their name,
/// their icon and the colour of their channel.
const CHANNELS: [(&str, Icon, Color32); PARTS] = [
    ("Voice", Icon::Mic, Color32::from_rgb(0xff, 0x6b, 0x8b)),
    ("Bass", Icon::Guitar, Color32::from_rgb(0x90, 0x80, 0xff)),
    ("Drums", Icon::Drum, Color32::from_rgb(0xff, 0xb0, 0x45)),
    ("Other instruments", Icon::Music, Color32::from_rgb(0x36, 0xc6, 0xde)),
];

/// What goes with each of [`MOODS`] on its card.
const MOOD_CARDS: [(Icon, Color32, &str); MOODS.len()] = [
    (Icon::Music, Color32::from_rgb(0xa9, 0xb1, 0xbc), "The song as it was made"),
    (Icon::Clock, Color32::from_rgb(0x90, 0x80, 0xff), "Slower, deeper, with echo"),
    (Icon::Zap, Color32::from_rgb(0xff, 0x7a, 0xc8), "Faster and higher"),
    (Icon::Users, Color32::from_rgb(0xff, 0xb0, 0x45), "As if you were in the hall"),
    (Icon::Moon, Color32::from_rgb(0x6f, 0x9c, 0xff), "Quiet and loud parts closer together"),
    (Icon::Radio, Color32::from_rgb(0xe0, 0x9a, 0x6c), "Soft and warm, like an old tape"),
    (Icon::Refresh, Color32::from_rgb(0x36, 0xc6, 0xde), "The music goes around your head"),
    (Icon::Headphones, Color32::from_rgb(0x4c, 0xd9, 0x9a), "Easier on the ears for long listening"),
    (Icon::Speaker, Color32::from_rgb(0xff, 0x6b, 0x6b), "Much deeper and stronger"),
];

/// The studio's pages.
const PAGES: [(&str, Icon); 3] = [
    ("Instruments", Icon::AudioLines),
    ("Moods", Icon::Sparkles),
    ("Fine tuning", Icon::Settings),
];

/// How often the meters move.
const METERS_FPS: u32 = 20;
/// The height of a page where the window has room for it.
const PAGE_HEIGHT: f32 = 430.0;
const GAP: f32 = 12.0;

pub fn show(app: &mut App, ctx: &egui::Context) {
    let palette = app.palette;
    let locale = app.locale;
    let mut open = true;
    let mut close = false;
    let before = app.settings.sound;
    let mut now = before;
    let screen = ctx.content_rect();
    let height = (screen.height() * 0.9 - 260.0).clamp(120.0, PAGE_HEIGHT);
    let response = fastframe_ui::Dialog::new("sound-studio")
        .width((screen.width() - 32.0).min(840.0))
        .padding(24.0)
        .close_button(false)
        .centered()
        .entrance(fastframe_ui::DialogEntrance::Fade)
        .show(ctx, &mut open, |ui| {
            let title = gettext(locale, "Sound studio");
            ui.horizontal(|ui| {
                theme::text(ui, title.clone(), theme::bold(22.0), palette.text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::switch(ui, &palette, &title, &mut now.on);
                });
            });
            let note = if !app.studio_available() {
                "The sound studio works with the built-in player only."
            } else if app.now_playing().is_some_and(|now| !now.local) {
                "The music is playing on another device, whose sound stays as it is."
            } else {
                [
                    "Raise or lower each instrument. A little of each stays in the others.",
                    "Pick a mood: it changes the sound in one click.",
                    "Adjust each detail. Double-click a name to put it back.",
                ][app.studio_page.min(2)]
            };
            theme::subtle(ui, &palette, &gettext(locale, note));
            ui.add_space(14.0);
            let speed = app.settings.playback_speed;
            let plain = Sound::default();
            let mixed = now.levels != plain.levels
                || now.muted != plain.muted
                || now.solo != plain.solo;
            let tuned = !MOODS[0].is(&now, speed);
            // A mood changes the fine controls too: only one page is marked.
            let mood = tuned && MOODS.iter().any(|mood| mood.is(&now, speed));
            pages(app, ui, &palette, [mixed, mood, tuned && !mood]);
            ui.add_space(14.0);
            egui::ScrollArea::vertical()
                .id_salt(("sound-page", app.studio_page))
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !app.studio_available() || !now.on {
                        ui.multiply_opacity(0.5);
                    }
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    match app.studio_page {
                        0 => instruments(app, ui, &palette, &mut now, height),
                        1 => moods(app, ui, &palette, &now, height),
                        _ => tuning(app, ui, &palette, &mut now, height),
                    }
                });
            ui.add_space(12.0);
            // As tall as its buttons: centred, it would take all that is left.
            let row = vec2(ui.available_width(), 34.0);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                    close = true;
                }
                let usual = speed == 1.0 && now == Sound::default();
                if ui
                    .add_enabled_ui(!usual, |ui| {
                        theme::pill_button(ui, &palette, &gettext(locale, "Reset"), false)
                    })
                    .inner
                    .clicked()
                {
                    now = Sound::default();
                    app.actions.push(Action::SetPlaybackSpeed(1.0));
                }
            });
        });
    if let Some(surface) = &response.response {
        app.dialog_rect = Some(surface.rect);
    }
    if now != before {
        // Touching a control is asking to hear it.
        if now.on == before.on {
            now.on = true;
        }
        app.actions.push(Action::SetSound(now));
    }
    if response.closed || !open || close {
        app.actions.push(Action::CloseDialog);
    }
}

/// The ground the studio's cards and tracks stand on: a little sunk into the
/// dialog.
fn sunk(palette: &Palette) -> Color32 {
    if palette.dark {
        Color32::from_black_alpha(64)
    } else {
        Color32::from_black_alpha(12)
    }
}

/// Text on one line that never leaves `width`, placed by its left or centre.
fn line(ui: &egui::Ui, at: egui::Pos2, align: Align2, width: f32, text: &str, font: egui::FontId, color: Color32) {
    let galley = crate::bidi::layout(ui.painter(), text, font, color, width, 1, Some('…'));
    let rect = align.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley, color);
}

/// The switch between the pages; a dot marks one that changes the sound.
fn pages(app: &mut App, ui: &mut egui::Ui, palette: &Palette, changed: [bool; 3]) {
    let locale = app.locale;
    let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 42.0));
    ui.painter().rect_filled(bar, 12.0, sunk(palette));
    let inner = bar.shrink(4.0);
    let width = inner.width() / PAGES.len() as f32;
    for (page, (name, icon)) in PAGES.into_iter().enumerate() {
        let name = gettext(locale, name);
        let rect = Rect::from_min_size(
            pos2(inner.left() + width * page as f32, inner.top()),
            vec2(width, inner.height()),
        );
        let response = ui
            .interact(rect, ui.scope_id().with(("sound-tab", page)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let chosen = app.studio_page == page;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), chosen, name.as_ref())
        });
        if chosen {
            ui.painter().rect_filled(rect, 9.0, palette.surface_active);
        }
        focus_ring(ui, palette, &response, rect, 9.0);
        let color = if chosen || response.hovered() { palette.text } else { palette.secondary };
        let galley = crate::bidi::layout(
            ui.painter(), &name, theme::semibold(13.5), color, (rect.width() - 52.0).max(30.0), 1, Some('…'),
        );
        let left = rect.center().x - (galley.size().x + 24.0) / 2.0;
        theme::paint_icon(
            ui,
            icon,
            Rect::from_center_size(pos2(left + 8.0, rect.center().y), vec2(16.0, 16.0)),
            16.0,
            if chosen { palette.accent } else { color },
        );
        let end = left + 24.0 + galley.size().x;
        ui.painter().galley(pos2(left + 24.0, rect.center().y - galley.size().y / 2.0), galley, color);
        if changed[page] {
            ui.painter().circle_filled(pos2(end + 8.0, rect.center().y - 5.0), 2.5, palette.accent);
        }
        if response.clicked() {
            app.studio_page = page;
        }
    }
}

fn focus_ring(ui: &egui::Ui, palette: &Palette, response: &egui::Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.5, palette.text), StrokeKind::Inside);
    }
}

/// An icon on a disc of its colour.
fn badge(ui: &egui::Ui, center: egui::Pos2, radius: f32, icon: Icon, color: Color32, lit: bool) {
    let strength = if lit { 0.22 } else { 0.08 };
    ui.painter().circle_filled(center, radius, color.gamma_multiply(strength));
    theme::paint_icon(
        ui,
        icon,
        Rect::from_center_size(center, vec2(radius, radius)),
        radius,
        if lit { color } else { color.gamma_multiply(0.5) },
    );
}

fn instruments(app: &mut App, ui: &mut egui::Ui, palette: &Palette, now: &mut Sound, height: f32) {
    let locale = app.locale;
    let top = ui.cursor().top();
    let names: Vec<(usize, _)> =
        MIXES.iter().enumerate().map(|(index, mix)| (index, gettext(locale, mix.name))).collect();
    let chips: Vec<(usize, &str)> =
        names.iter().map(|(index, name)| (*index, name.as_ref())).collect();
    let current = MIXES.iter().position(|mix| now.is_mix(mix)).unwrap_or(usize::MAX);
    if let Some(picked) = widgets::wrapped_chips(ui, palette, &chips, current) {
        now.mix(&MIXES[picked]);
    }
    ui.add_space(6.0);
    let playing = app.now_playing().is_some_and(|now| now.playing && now.local);
    let metered = playing && app.sound().mixes();
    if metered && !crate::motion::reduced(ui.ctx()) {
        crate::motion::looping(ui.ctx(), METERS_FPS);
    }
    let meters = if metered { app.audio_prefs.meters.read() } else { [0.0; PARTS] };
    let heard = now.heard();
    let tall = (height - (ui.cursor().top() - top) - 2.0).clamp(230.0, 390.0);
    let (_, desk) = ui.allocate_space(vec2(ui.available_width(), tall));
    let width = (desk.width() - GAP * (PARTS - 1) as f32) / PARTS as f32;
    for part in 0..PARTS {
        let strip = Rect::from_min_size(
            pos2(desk.left() + (width + GAP) * part as f32, desk.top()),
            vec2(width, tall),
        );
        channel(app, ui, palette, now, part, strip, meters[part], heard[part] > 0.0);
    }
}

/// One instrument's strip: what it is, its fader beside how loud it is, and
/// the buttons that cut it or leave it alone.
#[allow(clippy::too_many_arguments)]
fn channel(
    app: &App,
    ui: &mut egui::Ui,
    palette: &Palette,
    now: &mut Sound,
    part: usize,
    strip: Rect,
    meter: f32,
    audible: bool,
) {
    let locale = app.locale;
    let (name, icon, color) = CHANNELS[part];
    let name = gettext(locale, name);
    ui.painter().rect_filled(strip, 14.0, sunk(palette));
    // The channel's colour, along its rounded top.
    let edge = Rect::from_min_size(strip.min, vec2(strip.width(), 3.0));
    ui.painter().with_clip_rect(edge.intersect(ui.clip_rect())).rect_filled(
        strip,
        14.0,
        color.gamma_multiply(if audible { 1.0 } else { 0.3 }),
    );
    let middle = strip.center().x;
    badge(ui, pos2(middle, strip.top() + 34.0), 18.0, icon, color, audible);
    line(
        ui,
        pos2(middle, strip.top() + 68.0),
        Align2::CENTER_CENTER,
        strip.width() - 12.0,
        &name,
        theme::semibold(13.5),
        if audible { palette.text } else { palette.secondary },
    );

    let track = Rect::from_min_max(
        pos2(middle - 3.0, strip.top() + 94.0),
        pos2(middle + 3.0, strip.bottom() - 84.0),
    );
    let at = now.levels[part] / sound::MOST_LEVEL;
    let id = ui.scope_id().with(("sound-fader", part));
    if let Some(at) = fader(ui, palette, id, &name, at, track, color, audible) {
        let level = (at * sound::MOST_LEVEL * 100.0).round() / 100.0;
        // It settles on the usual level when brought close to it.
        now.levels[part] = if (level - 1.0).abs() < 0.03 { 1.0 } else { level };
        now.muted[part] = false;
    }
    // How loud it is now, as a column of lights.
    let lights = ((track.height() + 3.0) / 8.0).floor().max(1.0);
    let step = (track.height() + 3.0) / lights;
    for light in 0..lights as usize {
        let share = (light as f32 + 0.5) / lights;
        let lit = audible && share < meter;
        let shade = if share > 0.88 { palette.danger } else { color };
        let bottom = track.bottom() - step * light as f32;
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(middle + 26.0, bottom - step + 3.0), pos2(middle + 32.0, bottom)),
            1.5,
            if lit { shade } else { palette.secondary.gamma_multiply(0.16) },
        );
    }

    line(
        ui,
        pos2(middle, strip.bottom() - 60.0),
        Align2::CENTER_CENTER,
        strip.width() - 8.0,
        &format!("{:.0} %", now.levels[part] * 100.0),
        theme::bold(17.0),
        if audible { palette.text } else { palette.dim },
    );
    let row = Rect::from_min_max(
        pos2(strip.left() + 10.0, strip.bottom() - 40.0),
        pos2(strip.right() - 10.0, strip.bottom() - 10.0),
    );
    let half = (row.width() - 6.0) / 2.0;
    // Translators: {name} is an instrument, such as the voice.
    let tip = gettext(locale, "Mute: {name}").replace("{name}", &name);
    let left = Rect::from_min_size(row.min, vec2(half, row.height()));
    let muted = now.muted[part];
    // Translators: a short button that silences one instrument.
    let label = gettext(locale, "Cut");
    if key(ui, palette, id.with("mute"), left, Icon::VolumeX, &label, &tip, muted, palette.danger) {
        now.muted[part] = !muted;
        if muted && now.levels[part] == 0.0 {
            now.levels[part] = 1.0;
        }
    }
    // Translators: {name} is an instrument, such as the voice.
    let tip = gettext(locale, "Hear only: {name}").replace("{name}", &name);
    let right = Rect::from_min_size(pos2(row.right() - half, row.top()), vec2(half, row.height()));
    // Translators: a short button that leaves one instrument playing alone.
    let label = gettext(locale, "Solo");
    if key(ui, palette, id.with("solo"), right, Icon::Headphones, &label, &tip, now.solo[part], color) {
        now.solo[part] = !now.solo[part];
        now.muted[part] = false;
    }
}

/// A small lit key, with its word where it fits. Returns whether it was
/// pressed.
#[allow(clippy::too_many_arguments)]
fn key(
    ui: &egui::Ui,
    palette: &Palette,
    id: egui::Id,
    rect: Rect,
    icon: Icon,
    label: &str,
    tip: &str,
    lit: bool,
    color: Color32,
) -> bool {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), lit, tip)
    });
    let ground = if lit {
        color
    } else if response.hovered() {
        palette.surface_active
    } else {
        palette.surface_hover
    };
    ui.painter().rect_filled(rect, 8.0, ground);
    focus_ring(ui, palette, &response, rect, 8.0);
    let ink = if lit {
        Color32::from_rgb(0x14, 0x12, 0x18)
    } else if response.hovered() {
        palette.text
    } else {
        palette.secondary
    };
    let galley = crate::bidi::layout_line(ui.painter(), label, theme::semibold(12.0), ink);
    let whole = galley.size().x + 19.0;
    if whole <= rect.width() - 10.0 {
        let left = rect.center().x - whole / 2.0;
        theme::paint_icon(
            ui, icon, Rect::from_center_size(pos2(left + 7.0, rect.center().y), vec2(14.0, 14.0)), 14.0, ink,
        );
        ui.painter().galley(pos2(left + 19.0, rect.center().y - galley.size().y / 2.0), galley, ink);
    } else {
        theme::paint_icon(ui, icon, rect, 14.0, ink);
    }
    response.clicked()
}

/// An upright fader, like a mixing desk's. Returns where it was moved to, 0
/// to 1; a double click puts it back at its usual level.
#[allow(clippy::too_many_arguments)]
fn fader(
    ui: &egui::Ui,
    palette: &Palette,
    id: egui::Id,
    name: &str,
    at: f32,
    track: Rect,
    color: Color32,
    audible: bool,
) -> Option<f32> {
    let usual = 1.0 / sound::MOST_LEVEL;
    let response = ui
        .interact(track.expand2(vec2(19.0, 10.0)), id, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let mut moved = None;
    if response.is_pointer_button_down_on() || response.dragged() || response.clicked() {
        moved = response
            .interact_pointer_pos()
            .map(|pointer| ((track.bottom() - pointer.y) / track.height()).clamp(0.0, 1.0));
    }
    if response.double_clicked() {
        moved = Some(usual);
    }
    let notches = widgets::wheel_notches(ui, &response);
    let mut steps = notches as f32;
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                egui::EventFilter { vertical_arrows: true, ..Default::default() },
            )
        });
        steps += ui.input(|input| {
            input.num_presses(egui::Key::ArrowUp) as f32 - input.num_presses(egui::Key::ArrowDown) as f32
        });
    }
    if steps != 0.0 {
        // A step is 5 % of the usual level.
        moved = Some((at + steps * 0.05 * usual).clamp(0.0, 1.0));
    }
    let at = moved.unwrap_or(at);
    response.widget_info(|| {
        egui::WidgetInfo::slider(ui.is_enabled(), f64::from(at * sound::MOST_LEVEL * 100.0), name)
    });

    let painter = ui.painter();
    let height = |at: f32| track.bottom() - at * track.height();
    // The usual level is the longer mark.
    for mark in [0.0, 0.5, 1.0, 1.5] {
        if mark > sound::MOST_LEVEL {
            continue;
        }
        let long = mark == 1.0;
        let y = height(mark / sound::MOST_LEVEL);
        painter.line_segment(
            [pos2(track.left() - if long { 28.0 } else { 23.0 }, y), pos2(track.left() - 17.0, y)],
            Stroke::new(
                if long { 1.5 } else { 1.0 },
                palette.secondary.gamma_multiply(if long { 0.8 } else { 0.35 }),
            ),
        );
    }
    painter.rect_filled(track, 3.0, palette.secondary.gamma_multiply(0.22));
    let knob = pos2(track.center().x, height(at));
    painter.rect_filled(
        Rect::from_min_max(pos2(track.left(), knob.y), track.max),
        3.0,
        color.gamma_multiply(if audible { 1.0 } else { 0.35 }),
    );
    let cap = Rect::from_center_size(knob, vec2(30.0, 16.0));
    painter.rect_filled(cap.translate(vec2(0.0, 2.0)), 5.0, Color32::from_black_alpha(90));
    let held = response.hovered() || response.dragged();
    painter.rect_filled(cap, 5.0, if held { Color32::WHITE } else { Color32::from_gray(226) });
    painter.line_segment(
        [pos2(cap.left() + 6.0, knob.y), pos2(cap.right() - 6.0, knob.y)],
        Stroke::new(2.0, if audible { color } else { Color32::from_gray(150) }),
    );
    if response.has_focus() {
        painter.rect_stroke(cap.expand(2.0), 6.0, Stroke::new(1.5, palette.text), StrokeKind::Outside);
    }
    moved
}

/// The moods as cards that say what they do.
fn moods(app: &mut App, ui: &mut egui::Ui, palette: &Palette, now: &Sound, height: f32) {
    let locale = app.locale;
    let speed = app.settings.playback_speed;
    let current = MOODS.iter().position(|mood| mood.is(now, speed));
    let columns = ((ui.available_width() + GAP) / 212.0).floor().clamp(1.0, 3.0) as usize;
    let rows = MOODS.len().div_ceil(columns);
    let width = (ui.available_width() - GAP * (columns - 1) as f32) / columns as f32;
    let tall = ((height - 2.0 - GAP * 2.0) / 3.0).clamp(92.0, 136.0);
    let (_, area) = ui.allocate_space(vec2(
        ui.available_width(),
        tall * rows as f32 + GAP * (rows - 1) as f32,
    ));
    for (index, mood) in MOODS.iter().enumerate() {
        let (icon, color, about) = MOOD_CARDS[index];
        let name = gettext(locale, mood.name);
        let card = Rect::from_min_size(
            area.min
                + vec2(
                    (width + GAP) * (index % columns) as f32,
                    (tall + GAP) * (index / columns) as f32,
                ),
            vec2(width, tall),
        );
        let response = ui
            .interact(card, ui.scope_id().with(("sound-mood", index)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let chosen = current == Some(index);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), chosen, name.as_ref())
        });
        ui.painter().rect_filled(card, 14.0, sunk(palette));
        if chosen || response.hovered() {
            ui.painter().rect_filled(card, 14.0, color.gamma_multiply(if chosen { 0.16 } else { 0.07 }));
        }
        if chosen {
            ui.painter().rect_stroke(card, 14.0, Stroke::new(1.5, color), StrokeKind::Inside);
            let tick = Rect::from_center_size(card.right_top() + vec2(-20.0, 20.0), vec2(16.0, 16.0));
            theme::paint_icon(ui, Icon::CircleCheck, tick, 16.0, color);
        }
        focus_ring(ui, palette, &response, card, 14.0);
        let left = card.left() + 16.0;
        badge(ui, pos2(left + 18.0, card.center().y), 18.0, icon, color, true);
        let text = left + 48.0;
        let room = card.right() - 14.0 - text;
        let about = crate::bidi::layout(
            ui.painter(), &gettext(locale, about), theme::regular(12.5), palette.secondary, room, 2, Some('…'),
        );
        let top = card.center().y - (22.0 + about.size().y) / 2.0;
        line(ui, pos2(text, top), Align2::LEFT_TOP, room - 14.0, &name, theme::semibold(14.5), palette.text);
        ui.painter().galley(pos2(text, top + 22.0), about, palette.secondary);
        if response.clicked() {
            app.actions.push(Action::ApplyMood(index));
        }
    }
}

/// A control with what it does and its value, its slider below. Returns the
/// new place, 0 to 1; double-clicking its name gives back `usual`.
#[allow(clippy::too_many_arguments)]
fn control(
    ui: &mut egui::Ui,
    palette: &Palette,
    name: &str,
    about: &str,
    at: f32,
    usual: f32,
    shown: &str,
) -> Option<f32> {
    let mut chosen = None;
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 66.0));
    let changed = (at - usual).abs() >= 0.005;
    let id = ui.scope_id().with(("sound-slider", name));
    let head = Rect::from_min_size(row.min, vec2(row.width(), 38.0));
    if ui.interact(head, id.with("name"), Sense::click()).double_clicked() {
        chosen = Some(usual);
    }
    let value = crate::bidi::layout_line(
        ui.painter(),
        shown,
        theme::semibold(12.5),
        if changed { palette.accent } else { palette.dim },
    );
    let room = row.width() - value.size().x - 10.0;
    ui.painter().galley(pos2(row.right() - value.size().x, row.top() + 1.0), value, palette.text);
    line(ui, row.min, Align2::LEFT_TOP, room, name, theme::medium(13.5), palette.text);
    line(
        ui, row.min + vec2(0.0, 19.0), Align2::LEFT_TOP, row.width(), about, theme::regular(12.0), palette.dim,
    );
    let track = Rect::from_min_max(pos2(row.left(), row.top() + 39.0), pos2(row.right(), row.top() + 55.0));
    match widgets::thin_slider_at(ui, palette, id, name, at, track, Some(0.05)) {
        SliderEvent::Dragging(value) | SliderEvent::Committed(value) => {
            // It settles on the usual value when brought close to it.
            chosen = Some(if (value - usual).abs() < 0.015 { usual } else { value });
        }
        SliderEvent::None => {}
    }
    chosen
}

/// Every control, by what it changes.
fn tuning(app: &mut App, ui: &mut egui::Ui, palette: &Palette, now: &mut Sound, height: f32) {
    let locale = app.locale;
    let speed = app.settings.playback_speed;
    let mut new_speed = None;
    let columns = if ui.available_width() >= 640.0 { 3 } else { 1 };
    let width = (ui.available_width() - GAP * (columns - 1) as f32) / columns as f32;
    let decibels = |value: f32| if value < 0.5 { "0 dB".to_owned() } else { format!("+{value:.0} dB") };
    let percent = |value: f32| format!("{:.0} %", value * 100.0);
    let group = |ui: &mut egui::Ui, icon: Icon, color: Color32, name: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
        let ground = ui.painter().add(egui::Shape::Noop);
        let min = ui.cursor().min;
        // The columns end together, as tall as four controls.
        let tall = if columns == 3 { (height - 2.0).max(348.0) } else { 0.0 };
        let inner = ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(
                min + vec2(16.0, 14.0),
                vec2(width - 32.0, 1000.0),
            )).layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_width(width - 32.0);
                ui.spacing_mut().item_spacing.y = 5.0;
                let (_, head) = ui.allocate_space(vec2(ui.available_width(), 30.0));
                badge(ui, pos2(head.left() + 13.0, head.center().y), 13.0, icon, color, true);
                line(
                    ui,
                    pos2(head.left() + 34.0, head.center().y),
                    Align2::LEFT_CENTER,
                    head.width() - 34.0,
                    name,
                    theme::semibold(14.5),
                    palette.text,
                );
                ui.add_space(6.0);
                add(ui);
            },
        );
        let card = Rect::from_min_size(min, vec2(width, (inner.response.rect.height() + 22.0).max(tall)));
        ui.painter().set(ground, egui::Shape::rect_filled(card, 14.0, sunk(palette)));
        ui.advance_cursor_after_rect(card);
    };
    let row = |ui: &mut egui::Ui, name: &'static str, about: &'static str, value: &mut f32, most: f32, usual: f32, shown: String| {
        let (name, about) = (gettext(locale, name), gettext(locale, about));
        if let Some(at) = control(ui, palette, &name, &about, *value / most, usual / most, &shown) {
            *value = (at * most * 100.0).round() / 100.0;
        }
    };
    let mut all = |ui: &mut egui::Ui| {
        let name = gettext(locale, "Tone");
        group(ui, Icon::AudioLines, CHANNELS[2].2, &name, &mut |ui| {
            let shown = decibels(now.bass_db);
            row(ui, "Bass boost", "More weight in the lows", &mut now.bass_db, sound::MOST_DB, 0.0, shown);
            let shown = decibels(now.clarity_db);
            row(ui, "Clarity", "Brighter voices and cymbals", &mut now.clarity_db, sound::MOST_DB, 0.0, shown);
            let shown = percent(now.warmth);
            row(ui, "Warmth", "A rounder, older sound", &mut now.warmth, 1.0, 0.0, shown);
            let shown = percent(now.muffle);
            row(ui, "Muffled", "As if from the next room", &mut now.muffle, 1.0, 0.0, shown);
        });
        let name = gettext(locale, "Surroundings");
        group(ui, Icon::Globe, CHANNELS[3].2, &name, &mut |ui| {
            let shown = percent(now.width);
            row(ui, "Stereo width", "Narrower or wider around you", &mut now.width, 2.0, 1.0, shown);
            let shown = percent(now.room);
            row(ui, "Reverb", "The echo of a large room", &mut now.room, 1.0, 0.0, shown);
            let shown = percent(now.spin);
            row(ui, "Turning sound (8D)", "Goes around you, with headphones", &mut now.spin, 1.0, 0.0, shown);
            let shown = percent(now.crossfeed);
            row(ui, "Speakers in headphones", "Less tiring for the ears", &mut now.crossfeed, 1.0, 0.0, shown);
        });
        let name = gettext(locale, "Music");
        group(ui, Icon::Music, CHANNELS[0].2, &name, &mut |ui| {
            let reach = f32::from(sound::MOST_SEMITONES);
            let (name, about) = (gettext(locale, "Pitch"), gettext(locale, "Lower or higher, same speed"));
            let at = (f32::from(now.semitones) + reach) / (2.0 * reach);
            let shown = if now.semitones == 0 { "0".to_owned() } else { format!("{:+}", now.semitones) };
            if let Some(at) = control(ui, palette, &name, &about, at, 0.5, &shown) {
                now.semitones = (at * 2.0 * reach - reach).round() as i8;
            }
            let (name, about) =
                (gettext(locale, "Playback speed"), gettext(locale, "Slower or faster, same pitch"));
            let shown = super::player_bar::format_speed(speed);
            if let Some(at) = control(ui, palette, &name, &about, (speed - 0.5) / 1.5, 1.0 / 3.0, &shown) {
                new_speed = Some(((0.5 + at * 1.5) * 20.0).round() / 20.0);
            }
            let shown = percent(now.night);
            row(ui, "Night mode", "No loud surprises, quiet parts heard", &mut now.night, 1.0, 0.0, shown);
        });
    };
    if columns == 3 {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            all(ui);
        });
    } else {
        ui.spacing_mut().item_spacing.y = GAP;
        all(ui);
    }
    if let Some(speed) = new_speed {
        app.actions.push(Action::SetPlaybackSpeed(speed));
    }
}
