//! The words of the playing track, in a side panel that follows the song.

use std::sync::Arc;

use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, Loadable};
use crate::theme::{self, Icon};

use super::widgets;

const LINE_SIZE: f32 = 24.0;
const LINE_GAP: f32 = 18.0;
/// The least gap between lines in full screen, wider than the panel's.
const FULLSCREEN_LINE_GAP: f32 = 27.0;
/// Where the line being sung sits, as a fraction of the visible lyrics from
/// the top: high up, so the lines to come fill most of the view.
const SUNG_LINE_AT: f32 = 0.2;

/// How much bigger the line being sung is in full screen.
const SUNG_LINE_GROWTH: f32 = 1.15;

/// How far the top of a `line_height` row sits from the top of the view when
/// it is scrolled to where a sung line sits. A row too tall to rise that far
/// sits at the top instead.
fn above_sung_line(viewport: f32, line_height: f32) -> f32 {
    (viewport * SUNG_LINE_AT - line_height / 2.0).max(0.0)
}

/// Scrolls so the middle of `line` sits `SUNG_LINE_AT` of the way down the
/// visible lyrics.
fn show_sung_line(ui: &egui::Ui, line: Rect, animation: Option<egui::style::ScrollAnimation>) {
    let above = above_sung_line(ui.clip_rect().height(), line.height());
    let target = Rect::from_min_max(pos2(line.left(), line.top() - above), line.max);
    match animation {
        Some(animation) => ui.scroll_to_rect_animation(target, Some(Align::Min), animation),
        None => ui.scroll_to_rect(target, Some(Align::Min)),
    }
}

/// The empty room to leave past the last line so the line being sung can
/// rise to where a sung line sits. `content_below` runs from that line's
/// centre to the last line's bottom plus the gap after it: once it already
/// reaches that far, no room is needed, and none is needed when no line is
/// being sung. A row too tall to rise to that position uses the same clamped
/// target as `show_sung_line`.
fn room_after_sung_line(viewport: f32, line_height: f32, content_below: Option<f32>) -> f32 {
    content_below.map_or(0.0, |below| {
        (viewport - above_sung_line(viewport, line_height) - line_height / 2.0 - below).max(0.0)
    })
}

/// The room from the sung line's centre to the last line's bottom, plus the
/// gap the drawing loop leaves after the last line.
fn content_below_sung_line(
    sung_center: Option<f32>,
    last_bottom: f32,
    trailing_gap: f32,
) -> Option<f32> {
    sung_center.map(|center| (last_bottom - center).max(0.0) + trailing_gap)
}

/// The room to leave past the last lyric line. Timed words leave only what
/// the sung line still needs to rise; words without timing have no line to
/// raise, so they keep just this small floor.
const UNSYNCED_END_ROOM: f32 = 60.0;

fn end_room(viewport: f32, synced: bool, line_height: f32, content_below: Option<f32>) -> f32 {
    if synced {
        room_after_sung_line(viewport, line_height, content_below)
    } else {
        UNSYNCED_END_ROOM
    }
}

/// How long a line takes to light up or fade.
const LIGHT_UP_SECONDS: f32 = 0.22;

fn blend(from: egui::Color32, to: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    egui::Color32::from(egui::Rgba::from(from) * (1.0 - t) + egui::Rgba::from(to) * t)
}

/// The dots of a line without words count the singers in over its last
/// seconds, one a second.
const COUNT_IN_MS: u32 = 3_000;

/// The dots of the band playing on.
const DOTS: &str = "\u{2022}  \u{2022}  \u{2022}";

/// How far line `index` is sung, 1 while nothing in it moves, and how many
/// characters of what is drawn for it are lit.
fn sung(lyrics: &crate::lyrics::Lyrics, index: usize, now: &crate::app::NowPlaying) -> (f32, f32) {
    let words = |index: usize| lyrics.lines.get(index).is_some_and(|line| !line.text.is_empty());
    if words(index) {
        return lyrics.sung(index, now.position_ms, now.duration_ms);
    }
    let next = lyrics.lines.get(index + 1).filter(|_| words(index + 1)).and_then(|line| line.at_ms);
    match next.map(|next| next.saturating_sub(now.position_ms)) {
        Some(left) if left <= COUNT_IN_MS => {
            let come = 1.0 - left as f32 / COUNT_IN_MS as f32;
            (come.min(0.999), come * DOTS.chars().count() as f32)
        }
        _ => (1.0, 0.0),
    }
}

/// Whether the sung line drawn at `rect` still changes: neither filled to its
/// end, which leaves a pause before the next line, nor scrolled out of view.
fn still_filling(ui: &egui::Ui, rect: Rect, progress: f32) -> bool {
    progress < 1.0 && ui.is_rect_visible(rect)
}

/// Asks for the frame in which the sung line `index` next fills a little
/// more. While a held syllable keeps it still, that is when the next begins.
fn next_fill_frame(
    app: &App,
    ui: &egui::Ui,
    lyrics: &crate::lyrics::Lyrics,
    index: usize,
    now: &crate::app::NowPlaying,
) {
    let Some(frame) = app.sung_line_wait() else {
        return;
    };
    let wait = if lyrics.lines[index].text.is_empty() {
        frame
    } else {
        let step = (frame.as_millis() as f32 * app.song_speed(now)).max(1.0) as u32;
        let still = lyrics.still_ms(index, now.position_ms, now.duration_ms, step);
        app.song_time(now, still).max(frame)
    };
    let pass = ui.ctx().cumulative_frame_nr();
    ui.ctx()
        .data_mut(|data| data.insert_temp(fill_wait_id(), (pass, wait)));
    ui.ctx().request_repaint_after(wait);
}

fn fill_wait_id() -> egui::Id {
    egui::Id::unique("lyrics-fill-wait")
}

/// Keeps the full-screen backdrop flowing. The frames a filling line asks
/// for move it along as well; frames of its own beside those would only be
/// more of them.
fn keep_flowing(ctx: &egui::Context) {
    let pass = ctx.cumulative_frame_nr();
    let filling = ctx
        .data(|data| data.get_temp::<(u64, std::time::Duration)>(fill_wait_id()))
        .filter(|(frame, _)| *frame == pass);
    if filling.is_none_or(|(_, wait)| wait.as_secs_f32() > 1.0 / BACKDROP_FPS as f32) {
        crate::motion::looping(ctx, BACKDROP_FPS);
    }
}

/// Asks for a frame when the next line starts.
pub fn wake_for_next_line(
    app: &App,
    ui: &egui::Ui,
    now: &crate::app::NowPlaying,
    lyrics: &crate::lyrics::Lyrics,
) {
    // The dots of a silence start counting before the line that ends it.
    let count_in = lyrics.lines.windows(2).filter_map(|pair| {
        let at = pair[1].at_ms?.saturating_sub(COUNT_IN_MS);
        (pair[0].text.is_empty() && at > now.position_ms).then_some(at)
    });
    if now.playing
        && lyrics.synced
        && let Some(next) = lyrics
            .lines
            .iter()
            .filter_map(|line| line.at_ms)
            .filter(|at| *at > now.position_ms)
            .chain(count_in)
            .min()
    {
        ui.ctx()
            .request_repaint_after(app.song_time(now, next - now.position_ms));
    }
}

/// `galley` with its first `lit` characters in `sung` and the others in
/// `quiet`, with a soft edge where the singing is. The colours go into the
/// letters themselves, so the line stays one shape to draw however it fills.
// ponytail: a line in a right-to-left script fills whole rows from the
// right; a word in another script within it fills that way too.
fn filled(
    galley: &Arc<egui::Galley>,
    lit: f32,
    sung: Color32,
    quiet: Color32,
) -> Arc<egui::Galley> {
    /// How wide the soft edge is, as a part of the row's height.
    const EDGE: f32 = 0.45;
    let rtl = crate::bidi::is_rtl(galley.text());
    let mut galley = galley.clone();
    let mut left = lit;
    for placed in &mut Arc::make_mut(&mut galley).rows {
        let row = Arc::make_mut(&mut placed.row);
        let count = row.glyphs.len();
        if count == 0 {
            continue;
        }
        // It grows with the first letter, so a line does not begin half lit.
        let soft = row.size.y * EDGE * lit.min(1.0);
        let full = left >= count as f32;
        let edge = (!full && left > 0.0).then(|| {
            // Reordering moves the letters of a right-to-left line and leaves
            // their list in reading order.
            let glyph = &row.glyphs[left as usize];
            let through = left.fract();
            let through = if rtl { 1.0 - through } else { through };
            glyph.pos.x + glyph.advance_width * through
        });
        left = (left - count as f32).max(0.0);
        for vertex in &mut row.visuals.mesh.vertices[row.visuals.glyph_vertex_range.clone()] {
            vertex.color = match edge {
                None if full => sung,
                None => quiet,
                Some(edge) => {
                    let past = if rtl { edge - vertex.pos.x } else { vertex.pos.x - edge };
                    let light = 1.0 - (past / soft.max(0.01)).clamp(0.0, 1.0);
                    quiet.lerp_to_gamma(sung, light)
                }
            };
        }
    }
    galley
}

/// How long the mini player's new line takes to appear.
const SMALL_LINE_SECONDS: f32 = 0.2;

/// How wide the end of a line too long for its row fades, in points.
const SMALL_LINE_FADE: f32 = 18.0;

/// The line being sung on one row of its own, as the mini player shows it:
/// it fills with the singing, and a line too long for the row slides along
/// with it instead of being cut.
pub(super) fn sung_line(
    app: &App,
    ui: &mut egui::Ui,
    lyrics: &crate::lyrics::Lyrics,
    index: usize,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
) {
    let text = &lyrics.lines[index].text;
    let font = theme::medium(12.5);
    if crate::bidi::is_rtl(text) {
        theme::text(ui, text.as_str(), font, palette.text);
        return;
    }
    let galley = crate::bidi::layout_line(ui.painter(), text.as_str(), font, palette.text);
    let room = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(vec2(room, galley.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let (progress, lit) = sung(lyrics, index, now);
    let come = crate::motion::change(
        ui.ctx(),
        egui::Id::unique("mini-sung-line"),
        &format!("{index} {}", now.uri),
        SMALL_LINE_SECONDS,
    );
    let bright = palette.text.gamma_multiply(come);
    let quiet = palette.text.gamma_multiply(0.5 * come);
    let along = slid(&galley, lit, room);
    let mut words = filled(&galley, lit, bright, quiet);
    // Where the line runs on past the row, it fades out at that end.
    let seen = along..=along + room;
    for placed in &mut Arc::make_mut(&mut words).rows {
        for vertex in &mut Arc::make_mut(&mut placed.row).visuals.mesh.vertices {
            let before = if along > 0.0 { vertex.pos.x - seen.start() } else { f32::MAX };
            let after = if along + room < galley.size().x {
                seen.end() - vertex.pos.x
            } else {
                f32::MAX
            };
            let shown = before.min(after) / SMALL_LINE_FADE;
            if shown < 1.0 {
                vertex.color = vertex.color.gamma_multiply(shown.max(0.0));
            }
        }
    }
    ui.painter()
        .with_clip_rect(rect.expand2(vec2(0.0, 2.0)).intersect(ui.clip_rect()))
        .galley(rect.min - vec2(along, 0.0), words, quiet);
    if now.playing && still_filling(ui, rect, progress) {
        next_fill_frame(app, ui, lyrics, index, now);
    }
}

/// How far a one-row `galley` has slid left in a `room` too narrow for it,
/// with its first `lit` characters sung: the singing stays past the middle
/// until the end of the line shows.
fn slid(galley: &egui::Galley, lit: f32, room: f32) -> f32 {
    let over = galley.size().x - room;
    let Some(row) = galley.rows.first().filter(|_| over > 0.0) else {
        return 0.0;
    };
    let edge = match row.row.glyphs.get(lit as usize) {
        Some(glyph) => glyph.pos.x + glyph.advance_width * lit.fract(),
        None => galley.size().x,
    };
    (edge - room * 0.55).clamp(0.0, over)
}

/// A faint halo around the `lit` characters of the sung line, `strength` of
/// its full light: the same letters around their place, so faint that they
/// blur into one another.
fn glow(
    painter: &egui::Painter,
    pos: egui::Pos2,
    galley: &Arc<egui::Galley>,
    lit: f32,
    size: f32,
    strength: f32,
) {
    /// Each ring's distance, as a part of the letters' size, and its light:
    /// weaker further out, so the halo has no edge of its own.
    const RINGS: [(f32, f32); 2] = [(0.035, 0.068), (0.085, 0.036)];
    const AROUND: u32 = 5;
    for (ring, (reach, light)) in RINGS.into_iter().enumerate() {
        let color = Color32::WHITE.gamma_multiply(light * strength);
        if color.a() == 0 || lit <= 0.0 {
            continue;
        }
        let halo = filled(galley, lit, color, Color32::TRANSPARENT);
        for step in 0..AROUND {
            let turn = (step as f32 + ring as f32 * 0.5) / AROUND as f32;
            let away = egui::Vec2::angled(std::f32::consts::TAU * turn) * size * reach;
            painter.galley(pos + away, halo.clone(), Color32::TRANSPARENT);
        }
    }
}

/// A rectangle shaded from `top` to `bottom`.
fn vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// What a line `grown` times its quiet size is drawn from: the size its
/// letters are laid out at, as a multiple of the quiet size, and how far
/// that picture is then scaled. Letters are only ever drawn at the quiet
/// and the sung size. The font atlas keeps every letter at every size it
/// was asked for until it is full, so a line growing through a size of its
/// own each frame fills it with letters used once, up to a gigabyte (#954).
fn drawn_from(grown: f32) -> (f32, f32) {
    if grown < (1.0 + SUNG_LINE_GROWTH) / 2.0 {
        (1.0, grown)
    } else {
        (SUNG_LINE_GROWTH, grown / SUNG_LINE_GROWTH)
    }
}

/// `galley` drawn `scale` times as large, from the letters it already has
/// in the font atlas.
fn scaled(galley: Arc<egui::Galley>, scale: f32) -> Arc<egui::Galley> {
    if scale == 1.0 {
        return galley;
    }
    let mut shape = egui::epaint::TextShape::new(pos2(0.0, 0.0), galley, Color32::TRANSPARENT);
    shape.transform(egui::emath::TSTransform::from_scaling(scale));
    // That scales the rows and their letters, and leaves each glyph where
    // and as large as it was laid out. The emoji plugin paints its pictures
    // from the glyphs, so they go along.
    for placed in &mut Arc::make_mut(&mut shape.galley).rows {
        for glyph in &mut Arc::make_mut(&mut placed.row).glyphs {
            glyph.pos *= scale;
            glyph.advance_width *= scale;
            glyph.line_height *= scale;
            glyph.font_ascent *= scale;
            glyph.font_height *= scale;
            glyph.font_face_ascent *= scale;
            glyph.font_face_height *= scale;
            glyph.uv_rect.offset *= scale;
            glyph.uv_rect.size *= scale;
        }
    }
    shape.galley
}

/// `galley`'s rows where they belong in a column `width` wide: in the middle
/// when `centred`, and along the right edge for a right-to-left script.
fn aligned(galley: Arc<egui::Galley>, width: f32, centred: bool) -> Arc<egui::Galley> {
    let share = match (centred, galley.job.halign) {
        (true, _) => 0.5,
        (false, Align::RIGHT) => 1.0,
        _ => return galley,
    };
    let mut galley = galley;
    let laid = Arc::make_mut(&mut galley);
    laid.mesh_bounds = Rect::NOTHING;
    for placed in &mut laid.rows {
        placed.pos.x = (width - placed.row.size.x).max(0.0) * share;
        laid.mesh_bounds |= placed.row.visuals.mesh_bounds.translate(placed.pos.to_vec2());
    }
    laid.rect = Rect::from_min_size(pos2(0.0, laid.rect.top()), vec2(width, laid.rect.height()));
    galley
}

/// What a right click on line `index` offers.
fn line_menu(
    app: &mut App,
    ui: &egui::Ui,
    palette: &theme::Palette,
    response: &egui::Response,
    lyrics: &crate::lyrics::Lyrics,
    index: usize,
) {
    let line = &lyrics.lines[index];
    if line.text.is_empty() || !ui.is_rect_visible(response.rect) {
        return;
    }
    let locale = app.locale;
    fastframe_ui::Menu::new()
        .id(response.id.with("menu"))
        .show_context(response, |menu| {
            if lyrics.synced {
                let label = if app.repeats_lyrics_line(lyrics, index) {
                    gettext(locale, "Stop repeating this line")
                } else {
                    gettext(locale, "Repeat this line")
                };
                if widgets::menu_item(menu, palette, Some(Icon::Repeat1), &label) {
                    app.actions.push(Action::RepeatLyricsLine(index));
                }
                let label = gettext(locale, "This line starts now");
                if widgets::menu_item(menu, palette, Some(Icon::Clock), &label) {
                    app.actions.push(Action::SyncLyricsLine(Some(index)));
                }
            }
            if widgets::menu_item(menu, palette, Some(Icon::Copy), &gettext(locale, "Copy this line")) {
                app.actions.push(Action::CopyText(line.text.clone()));
            }
        });
}

/// `line` in the listener's language beneath it, in smaller letters. Returns
/// where it ends, `None` without one.
fn translation(app: &App, ui: &mut egui::Ui, line: &str, size: f32, color: Color32) -> Option<f32> {
    let words = app.translated(line)?;
    let font = theme::medium((size * 0.52).max(12.0));
    let wrap = ui.available_width() / SUNG_LINE_GROWTH;
    let galley = crate::bidi::layout(ui.painter(), words, font, color, wrap, usize::MAX, None);
    let galley = aligned(galley, ui.available_width(), app.settings.lyrics_centered);
    ui.add_space(size * 0.08);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.painter().galley_with_override_text_color(rect.min, galley, color);
    Some(rect.bottom())
}

/// `position` moved by `offset` milliseconds, never before the start.
fn shifted(position: u32, offset: i32) -> u32 {
    position.saturating_add_signed(offset)
}

/// The song's lyrics menu: copy them, read them freely, or shift them when
/// they come too soon or too late.
fn options_menu(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette) {
    const STEP_MS: i32 = 250;
    let text = match &app.lyrics {
        Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental => lyrics
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return,
    };
    let synced = matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if lyrics.synced);
    let Some(uri) = app.lyrics_uri.clone() else {
        return;
    };
    let locale = app.locale;
    let button = theme::icon_button(
        ui,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "Lyrics options"),
    );
    fastframe_ui::Menu::new().show(&button, |menu| {
        if widgets::menu_item(menu, palette, Some(Icon::Copy), &gettext(locale, "Copy lyrics")) {
            app.actions.push(Action::CopyText(text.trim().to_string()));
        }
        if super::lyrics_card::offered(app)
            && widgets::menu_item(
                menu,
                palette,
                Some(Icon::Sparkles),
                &gettext(locale, "Create a lyrics card"),
            )
        {
            super::lyrics_card::open(app);
        }
        let mut translate = app.settings.lyrics_translate;
        if menu
            .checkbox(gettext(locale, "Translate the lyrics"), &mut translate)
            .clicked()
        {
            app.actions.push(Action::ToggleTranslation);
        }
        widgets::menu_submenu(
            menu,
            palette,
            Some(Icon::Globe),
            &gettext(locale, "Translate into"),
            |menu| {
                let to = crate::translation::target(
                    &app.settings.lyrics_translate_to,
                    locale.tag(),
                );
                for (code, name) in crate::translation::LANGUAGES {
                    let chosen = (*code == to).then_some(Icon::Check);
                    if widgets::menu_item(menu, palette, chosen, name) {
                        app.actions.push(Action::SetTranslationLanguage((*code).to_string()));
                    }
                }
            },
        );
        let mut centred = app.settings.lyrics_centered;
        if menu
            .checkbox(gettext(locale, "Centre the lyrics"), &mut centred)
            .clicked()
        {
            app.settings.lyrics_centered = !app.settings.lyrics_centered;
            app.actions.push(Action::SettingsChanged);
        }
        if !synced {
            return;
        }
        let mut free = app.settings.lyrics_free;
        if menu.checkbox(gettext(locale, "Read freely"), &mut free).clicked() {
            app.settings.lyrics_free = !app.settings.lyrics_free;
            app.lyrics_following = true;
            app.lyrics_line_shown = None;
            app.actions.push(Action::SettingsChanged);
        }
        widgets::menu_separator(menu, palette);
        let offset = app.settings.lyrics_offsets.get(&uri).copied().unwrap_or(0);
        menu.label(
            // Translators: {seconds} is how far the lyrics are shifted, such as +0.5.
            gettext(locale, "Shift: {seconds} s")
                .replace("{seconds}", &format!("{:+.2}", offset as f32 / 1000.0)),
        );
        for (label, step) in [
            (gettext(locale, "Show the lyrics sooner"), STEP_MS),
            (gettext(locale, "Show the lyrics later"), -STEP_MS),
            (gettext(locale, "Reset the shift"), -offset),
        ] {
            let item = fastframe_ui::MenuItem::new(label).disabled(step == 0).keep_open();
            if menu.add(item).clicked() && step != 0 {
                let moved = (offset + step).clamp(-10_000, 10_000);
                if moved == 0 {
                    app.settings.lyrics_offsets.remove(&uri);
                } else {
                    app.settings.lyrics_offsets.insert(uri.clone(), moved);
                }
                app.actions.push(Action::SettingsChanged);
            }
        }
        widgets::menu_separator(menu, palette);
        let delay = app.settings.lyrics_delay_ms;
        menu.label(
            // Translators: {seconds} is how far every song's lyrics are shifted, such as +0.5.
            gettext(locale, "All songs: {seconds} s")
                .replace("{seconds}", &format!("{:+.2}", delay as f32 / 1000.0)),
        );
        for (label, step) in [
            (gettext(locale, "All lyrics sooner"), STEP_MS / 5),
            (gettext(locale, "All lyrics later"), -STEP_MS / 5),
            (gettext(locale, "Reset for all songs"), -delay),
        ] {
            let item = fastframe_ui::MenuItem::new(label).disabled(step == 0).keep_open();
            if menu.add(item).clicked() && step != 0 {
                app.settings.lyrics_delay_ms = (delay + step).clamp(-3_000, 3_000);
                app.actions.push(Action::SettingsChanged);
            }
        }
    });
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fit = super::yielding_panel(
        ui,
        "lyrics-panel",
        theme::SIDE_PANEL_MIN_WIDTH..=640.0,
        app.settings.lyrics_width,
        ui.available_width() - super::topbar::least_width(ui.ctx()),
    );
    let panel = egui::Panel::right("lyrics-panel")
        .resizable(true)
        .default_size(app.settings.lyrics_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 12)),
        );
    let response = panel.show(ui, |ui| {
        // The panel takes the colour of the cover: strongest at the top,
        // settling into the app's own ground at the bottom.
        let ground = ui.max_rect().expand(12.0);
        // Without a cover colour, the app's green, muted the same way.
        let colour = app.now_playing_tint().unwrap_or_else(|| {
            palette.tint_from_art([palette.accent.r(), palette.accent.g(), palette.accent.b()])
        });
        // egui's scroll fade is in the panel's plain colour, a band over
        // the gradient; the lines fade at the edges themselves.
        ui.spacing_mut().scroll.fade.strength = 0.0;
        vertical_gradient(
            ui.painter(),
            ground,
            blend(palette.panel, colour, 0.55),
            blend(palette.panel, colour, 0.12),
        );
        let window_controls = super::window_controls_reservation(
            ui.ctx(),
            app.show_queue_panel,
            app.show_lyrics_panel,
            ui.available_width(),
        );
        ui.add_space(window_controls.lyrics_top);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            theme::text(
                ui,
                gettext(app.locale, "Lyrics"),
                theme::bold(18.0),
                palette.text,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::icon_button(
                    ui,
                    Icon::X,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Close"),
                )
                .clicked()
                {
                    app.actions.push(Action::ToggleLyricsPanel);
                }
                if theme::icon_button(
                    ui,
                    Icon::Expand,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Full screen lyrics"),
                )
                .clicked()
                {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
                // The size buttons give way in a narrow panel, so the title and
                // Follow keep their row.
                let sizes = if ui.available_width() > 190.0 { 2 } else { 0 };
                for (icon, step, tip) in [
                    (Icon::Plus, 0.1, gettext(app.locale, "Larger lyrics")),
                    (Icon::Minus, -0.1, gettext(app.locale, "Smaller lyrics")),
                ]
                .into_iter()
                .take(sizes)
                {
                    if theme::icon_button(ui, icon, 16.0, palette.secondary, palette.text, &tip)
                        .clicked()
                    {
                        app.settings.lyrics_scale = (app.settings.lyrics_scale + step).clamp(0.7, 1.6);
                        app.actions.push(Action::SettingsChanged);
                    }
                }
                options_menu(app, ui, &palette);
                let loaded = !app.settings.lyrics_free && matches!(&app.lyrics, Loadable::Loaded(Some(_)));
                if loaded
                    && !app.lyrics_following
                    && theme::pill_button(
                        ui,
                        &palette,
                        &pgettext(app.locale, "lyrics", "Follow"),
                        false,
                    )
                    .clicked()
                {
                    app.lyrics_following = true;
                    app.lyrics_line_shown = None;
                }
            });
        });
        ui.add_space(8.0);
        contents(app, ui);
    });
    let current_width = response.response.rect.width();
    if (app.settings.lyrics_width - current_width).abs() > 1.0
        && super::panel_width_chosen(ui, "lyrics-panel", &fit)
    {
        app.settings.lyrics_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let Some(now) = app.now_playing() else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            if !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Spotilite will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                widgets::loading_row(ui, &palette, app.locale);
            }
            return;
        }
        Loadable::Failed(error) => {
            if !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Spotilite will reconnect automatically when your connection returns.",
                    ),
                );
                return;
            }
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.request_lyrics();
            }
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };
    app.request_translation();
    let mut now = now;
    let ahead = app.lyrics_position(&now);
    // Where a click on a line goes, against where the line shows.
    let offset = app.lyrics_shift(&now.uri);
    now.position_ms = ahead;
    let free = app.settings.lyrics_free && lyrics.synced;
    let synced = lyrics.synced && !free;
    let active = lyrics.active_line(now.position_ms).filter(|_| synced);
    let follow = app.lyrics_following && app.lyrics_line_shown != Some(active);
    // A line takes 220 ms to light up or fade.
    let scroll = crate::autoscroll::show(
        ui,
        "lyrics-scroll",
        egui::ScrollArea::vertical().auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                );
            }
            ui.add_space(12.0);
            // Where the line being sung and the last line end, for the room
            // the last line needs below it.
            let mut sung_center = None;
            let mut sung_height = 0.0;
            let mut last_bottom = 0.0;
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("lyric-line").with(index),
                    is_active,
                    crate::motion::seconds(ui.ctx(), LIGHT_UP_SECONDS),
                );
                // Every line bold. The sung one is full brightness, a little
                // larger, and fills from left to right as it is sung, like
                // karaoke. Lines dim with their distance from it, sung lines
                // more than those to come, and fade at the panel's edges.
                let distance = active.map(|at| index as i32 - at as i32);
                let rest = match distance {
                    _ if !synced => 1.0,
                    None => 0.55,
                    Some(d) if d < 0 => 0.3,
                    Some(d) => (0.6 - 0.06 * (d - 1) as f32).max(0.28),
                };
                let grown = if synced {
                    1.0 + (SUNG_LINE_GROWTH - 1.0) * lit
                } else {
                    1.0
                };
                let (drawn, scale) = drawn_from(grown);
                let wrap = ui.available_width() / SUNG_LINE_GROWTH * drawn;
                let font = theme::bold(LINE_SIZE * app.settings.lyrics_scale * drawn);
                // A timed line with no words is the band playing on: dots
                // that fill while it is, a note otherwise.
                let text = match (line.text.is_empty() && synced, is_active) {
                    (true, true) => DOTS,
                    (true, false) => "\u{266a}",
                    _ => line.text.as_str(),
                };
                let sense = if synced {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let galley = crate::bidi::layout(
                    ui.painter(),
                    text,
                    font,
                    palette.text,
                    wrap,
                    usize::MAX,
                    None,
                );
                let galley = aligned(
                    scaled(galley, scale),
                    ui.available_width(),
                    app.settings.lyrics_centered,
                );
                let viewport = ui.clip_rect();
                let center = ui.cursor().top() + galley.size().y * 0.5;
                let edge = ((center - viewport.top()).min(viewport.bottom() - center)
                    / (LINE_SIZE * app.settings.lyrics_scale * 3.0))
                    .clamp(0.0, 1.0);
                let fade = edge * edge * (3.0 - 2.0 * edge);
                let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, text)
                });
                let hover = if response.hovered() && synced && !is_active {
                    0.25
                } else {
                    0.0
                };
                let rest = (rest + hover).min(1.0);
                let painter = ui.painter();
                let shade = |alpha: f32| palette.text.gamma_multiply(alpha * fade);
                if is_active {
                    let (progress, lit_chars) = sung(&lyrics, index, &now);
                    // A soft shadow lifts the sung line off the coloured ground.
                    painter.galley_with_override_text_color(
                        rect.min + vec2(0.0, 2.0),
                        galley.clone(),
                        Color32::from_black_alpha((90.0 * lit * fade) as u8),
                    );
                    let quiet = shade(rest + (0.5 - rest) * lit);
                    let bright = quiet.blend(shade(rest + (1.0 - rest) * lit));
                    let words = filled(&galley, lit_chars, bright, quiet);
                    painter.galley(rect.min, words, quiet);
                    if now.playing && still_filling(ui, rect, progress) {
                        // Smooth enough for the fill, light on the processor.
                        next_fill_frame(app, ui, &lyrics, index, &now);
                    }
                } else if ui.is_rect_visible(rect) {
                    painter.galley_with_override_text_color(
                        rect.min,
                        galley.clone(),
                        shade(rest + (1.0 - rest) * lit),
                    );
                }
                crate::autoscroll::row(ui, &response);
                line_menu(app, ui, &palette, &response, &lyrics, index);
                let below = translation(app, ui, &line.text, LINE_SIZE * app.settings.lyrics_scale, shade(0.75 * rest.max(0.5 * lit)));
                if is_active {
                    sung_center = Some(rect.center().y);
                    sung_height = rect.height();
                }
                last_bottom = below.unwrap_or(rect.bottom());
                if synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    app.actions.push(Action::Seek(shifted(at_ms, -offset)));
                    app.lyrics_following = true;
                }
                if is_active && follow {
                    show_sung_line(ui, rect, None);
                }
                ui.add_space(LINE_GAP);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if app.lyrics_following && !free && !synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                );
            }
            // Room for the last line to rise to where a sung line sits, only
            // as far as the line being sung still has to rise.
            ui.add_space(end_room(
                ui.clip_rect().height(),
                synced,
                sung_height,
                content_below_sung_line(sung_center, last_bottom, LINE_GAP),
            ));
        },
    );
    crate::autoscroll::lyrics(ui, scroll.id);
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if ui.rect_contains_pointer(scroll.inner_rect)
        && ui.input(|input| input.smooth_scroll_delta.y != 0.0)
    {
        app.lyrics_following = false;
    }
    if synced {
        wake_for_next_line(app, ui, &now, &lyrics);
    }
    app.lyrics_line_shown = Some(active);
}

/// How long nobody touches anything before the controls and the pointer leave
/// the words alone, as a television across the room wants it.
const CONTROLS_REST_SECONDS: f64 = 4.0;

/// How long the controls take to fade.
const CONTROLS_FADE_SECONDS: f32 = 0.35;

/// How often the screen is told that somebody is watching.
const SCREEN_AWAKE_SECONDS: f64 = 30.0;

fn controls_id() -> egui::Id {
    egui::Id::unique("fullscreen-lyrics-controls")
}

/// How much of the full-screen controls shows, from 0 to 1.
fn controls_shown(ctx: &egui::Context) -> f32 {
    ctx.data(|data| data.get_temp(controls_id())).unwrap_or(1.0)
}

/// Whether the controls may rest: `busy` (paused, a menu open, a screen
/// reader) or any input starts the wait again. Asks for the frame in which
/// they leave.
fn controls_resting(ctx: &egui::Context, busy: bool) -> bool {
    let id = egui::Id::unique("fullscreen-lyrics-touched");
    // Asked before the input is read: both take the context's lock.
    let pass = ctx.cumulative_frame_nr();
    let (now, touched) = ctx.input(|input| {
        let touched = input.pointer.any_down()
            || input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::PointerMoved(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Touch { .. }
                        | egui::Event::Key { .. }
                        | egui::Event::Text(_)
                )
            });
        (input.time, touched)
    });
    let since = ctx.data_mut(|data| {
        let (since, last) = data.get_temp_mut_or_insert_with(id, || (now, pass));
        // Frames without this view were spent elsewhere: it starts anew.
        if touched || busy || pass > *last + 1 {
            *since = now;
        }
        *last = pass;
        *since
    });
    let left = CONTROLS_REST_SECONDS - (now - since);
    if left > 0.0 && !busy {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    left <= 0.0
}

/// Keeps the screen on while the words are followed on it. Each call only
/// restarts the wait before it turns off, so nothing has to be undone.
fn keep_screen_on(ctx: &egui::Context) {
    let id = egui::Id::unique("fullscreen-lyrics-awake");
    let now = ctx.input(|input| input.time);
    let last = ctx.data(|data| data.get_temp::<f64>(id));
    if last.is_some_and(|last| now - last < SCREEN_AWAKE_SECONDS) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(id, now));
    #[cfg(windows)]
    // SAFETY: takes flags alone, and without ES_CONTINUOUS keeps no state.
    unsafe {
        use windows_sys::Win32::System::Power::{ES_DISPLAY_REQUIRED, SetThreadExecutionState};
        SetThreadExecutionState(ES_DISPLAY_REQUIRED);
    }
}

/// Whether something opened from the controls, or a field being typed in,
/// still needs them.
fn controls_in_use(app: &App, ctx: &egui::Context) -> bool {
    egui::Popup::is_any_open(ctx)
        || ctx.text_edit_focused()
        || app.show_devices
        || app.dialog.is_some()
        || app.studio.is_some()
        || app.show_update
}

/// Hides the pointer with the controls. Called once everything is drawn, as
/// whatever lies under the pointer asks for one of its own.
pub fn hide_resting_pointer(ctx: &egui::Context) {
    if controls_shown(ctx) <= 0.0 {
        ctx.set_cursor_icon(egui::CursorIcon::None);
    }
}

/// What full screen does before the player bar is drawn: the backdrop, which
/// runs on beneath it, and how much of the controls shows.
pub fn before_player_bar(app: &mut App, ui: &mut egui::Ui) -> f32 {
    app.ask_playing_tint();
    let ctx = ui.ctx().clone();
    let playing = app.now_playing().is_some_and(|now| now.playing);
    let busy = !playing
        || controls_in_use(app, &ctx)
        || fastframe_ui::motion::screen_reader_attached(&ctx);
    let resting = controls_resting(&ctx, busy);
    if playing {
        keep_screen_on(&ctx);
    }
    let shown = ctx.animate_bool_with_time(
        controls_id().with("fade"),
        !resting,
        crate::motion::seconds(&ctx, CONTROLS_FADE_SECONDS),
    );
    ctx.data_mut(|data| data.insert_temp(controls_id(), shown));
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, 0.0, theme::Palette::dark().window);
    background(app, ui, rect);
    let words = has_words(app);
    let moving = super::player_bar::fullscreen_visualizer(app, ui, rect, words, shown);
    ctx.data_mut(|data| data.insert_temp(visualizer_id(), moving));
    if moving {
        theme::visualiser_frame(&ctx, app.visualiser_fps());
    }
    shown
}

/// Whether the full-screen visualizer moved in this frame.
fn visualizer_id() -> egui::Id {
    egui::Id::unique("fullscreen-visualizer-moving")
}

/// How long before a song ends full screen shows the next one.
const NEXT_SONG_MS: u32 = 20_000;

/// Whether a song at `position` ends within [`NEXT_SONG_MS`] and `more`. A
/// short one never does: it would show the next song most of the time.
pub fn near_the_end(position: u32, duration: u32, more: u32) -> bool {
    duration >= 60_000 && duration.saturating_sub(position) <= NEXT_SONG_MS + more
}

/// What takes the player bar's place while it rests: how far the song is, as
/// a thin line along the edge, and near its end the song that follows.
pub fn resting_strip(app: &App, ui: &mut egui::Ui, strip: Rect, shown: f32) {
    let rested = 1.0 - shown;
    let Some(now) = app.now_playing().filter(|_| rested > 0.0) else {
        return;
    };
    let painter = ui.painter().clone();
    if now.duration_ms > 0 {
        let played = (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0);
        let line = Rect::from_min_max(pos2(strip.left(), strip.bottom() - 3.0), strip.max);
        painter.rect_filled(line, 0.0, Color32::WHITE.gamma_multiply(0.1 * rested));
        let sung = Rect::from_min_size(line.min, vec2(line.width() * played, line.height()));
        painter.rect_filled(sung, 0.0, Color32::WHITE.gamma_multiply(0.55 * rested));
    }
    let next = app
        .next_song()
        .filter(|_| near_the_end(now.position_ms, now.duration_ms, 0));
    let come = ui.ctx().animate_bool_with_time(
        egui::Id::unique("fullscreen-next-song"),
        next.is_some(),
        crate::motion::seconds(ui.ctx(), 0.6),
    ) * rested;
    let Some(next) = next.filter(|_| come > 0.0) else {
        return;
    };
    let side = 56.0;
    let width = (strip.width() * 0.32).clamp(260.0, 520.0);
    let text_width = width - side - 14.0;
    // It rises into place as it appears.
    let top = strip.top() + 8.0 + 14.0 * (1.0 - come);
    let locale = app.locale;
    let words = [
        (
            gettext(locale, "Next up").to_string(),
            theme::semibold(12.0),
            0.6,
        ),
        (next.name().to_owned(), theme::semibold(16.0), 1.0),
        (next.subtitle(), theme::regular(13.0), 0.75),
    ]
    .map(|(text, font, light)| {
        let color = Color32::WHITE.gamma_multiply(light * come);
        let galley = crate::bidi::layout(&painter, &text, font, color, text_width, 1, Some('…'));
        (galley, color)
    });
    let widest = words.iter().map(|(galley, _)| galley.size().x).fold(0.0, f32::max);
    let left = strip.right() - 48.0 - widest - 14.0 - side;
    let cover = Rect::from_min_size(pos2(left, top), vec2(side, side));
    let mut art = ui.new_child(UiBuilder::new().max_rect(cover));
    art.multiply_opacity(come);
    widgets::paint_cover(
        &art,
        &theme::Palette::dark(),
        next.image(64),
        cover,
        6.0,
        Icon::Music,
        Some(app.backend.art()),
    );
    let mut y = top - 1.0;
    for (galley, color) in words {
        let height = galley.size().y;
        painter.galley(pos2(cover.right() + 14.0, y), galley, color);
        y += height + 1.0;
    }
}

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    fullscreen_view(app, ui);
    // The visualizer's own frames move the backdrop along.
    let visualizer = ui.ctx().data(|data| data.get_temp(visualizer_id()).unwrap_or(false));
    if !visualizer && app.now_playing().is_some_and(|now| now.playing) {
        keep_flowing(ui.ctx());
    }
}

fn fullscreen_view(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::NONE)
        .show(ui, |ui| {
            let rect = ui.max_rect();
            theme::apply_local(ui, &theme::Palette::dark());
            let top = theme::titlebar_inset(ui.ctx()) + 24.0;
            let wide = rect.width() >= COVER_BESIDE_MIN_WIDTH;
            // The queue needs the room beside the cover, and a song without
            // words has nothing to show big.
            let choice = wide && !app.show_queue_panel && has_words(app);
            let big = choice && (app.settings.lyrics_big || app.karaoke);
            if app.now_playing().is_some() && wide && !big {
                with_cover(app, ui, rect, top, choice);
                return;
            }
            let width = if big {
                big_content_width(rect.width())
            } else {
                fullscreen_content_width(rect.width())
            };
            let region = Rect::from_min_max(
                pos2(rect.center().x - width / 2.0, rect.top() + top),
                pos2(rect.center().x + width / 2.0, rect.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(region));
            fullscreen_header(app, &mut content, choice);
            content.add_space(20.0);
            track_heading(app, &mut content, big);
            content.add_space(16.0);
            fullscreen_contents(app, &mut content, big);
        });
}

/// Whether the playing song has words to read, timed or not.
fn has_words(app: &App) -> bool {
    matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental)
}

/// The widest the words get beside the cover in `room`.
fn beside_width(room: f32) -> f32 {
    LYRICS_BESIDE_WIDTH.max(room * 0.5)
}

/// The width of the words when they have the whole window.
fn big_content_width(viewport_width: f32) -> f32 {
    let available = (viewport_width - 96.0).max(0.0);
    (viewport_width * 0.86).min(available)
}

/// The size of a quiet line in full screen, from the width the words have:
/// large beside the cover, larger still when they have the whole window.
fn fullscreen_line_size(width: f32, big: bool) -> f32 {
    if big {
        (width * 0.048).clamp(40.0, 140.0)
    } else {
        (width * 0.056).clamp(28.0, 96.0)
    }
}

/// How strongly a line `distance` lines after the sung one shows: the next
/// ones step back little by little, and those already sung further.
fn quiet_alpha(distance: Option<i32>) -> f32 {
    match distance {
        None => 0.5,
        Some(d) if d < 0 => 0.26,
        Some(d) => (0.52 - 0.05 * (d - 1).max(0) as f32).max(0.3),
    }
}

/// The widest the lyrics get beside the cover, so lines stay easy to read;
/// on a big screen, half of it.
const LYRICS_BESIDE_WIDTH: f32 = 780.0;

/// The narrowest window that shows the cover beside the lyrics; narrower
/// ones keep a single column with a small cover in the heading.
const COVER_BESIDE_MIN_WIDTH: f32 = 900.0;

/// Full screen with the cover large: beside the lyrics when there are
/// words to follow, and alone in the middle when there are none, a calm
/// view of what is playing.
fn with_cover(app: &mut App, ui: &mut egui::Ui, rect: Rect, top: f32, choice: bool) {
    let outer = Rect::from_min_max(
        pos2(rect.left() + 48.0, rect.top() + top),
        pos2(rect.right() - 48.0, rect.bottom() - 40.0),
    );
    let mut header = ui.new_child(UiBuilder::new().max_rect(outer));
    fullscreen_header(app, &mut header, choice);
    let below = Rect::from_min_max(
        pos2(outer.left(), header.min_rect().bottom() + 24.0),
        outer.max,
    );
    // The cover moves aside only for words to read. While they load it
    // stays in the middle, so a song that turns out to have none never
    // moves at all.
    let words = has_words(app);
    // The queue docks right while its flag is on, in both arrangements.
    // Without it the room below is untouched, preserving the stock layout.
    let gap = 64.0;
    let queue_width = if app.show_queue_panel {
        // Shared with the side panel's persisted width; the column's drag
        // strip below writes the same field.
        app.settings.queue_width.clamp(
            super::queue::FULLSCREEN_COLUMN_MIN,
            super::queue::FULLSCREEN_COLUMN_MAX,
        )
    } else {
        0.0
    };
    let queue_gap = if app.show_queue_panel { gap } else { 0.0 };
    let lyrics_end = below.right() - queue_width - queue_gap;
    if app.show_queue_panel {
        let queue_rect = Rect::from_min_max(
            pos2(below.right() - queue_width, below.top()),
            pos2(below.right(), below.bottom()),
        );
        let mut queue_ui = ui.new_child(UiBuilder::new().max_rect(queue_rect));
        super::queue::fullscreen_column(app, &mut queue_ui);
    }
    if words {
        if app.show_queue_panel {
            // The cover docks left; the lyrics take the middle that remains.
            let room = lyrics_end - below.left();
            let side = (room * 0.42).min(below.height() - 90.0).clamp(160.0, 520.0);
            let column = Rect::from_min_size(
                pos2(below.left(), below.center().y - (side + 90.0) / 2.0),
                vec2(side, side + 90.0),
            );
            big_cover(app, ui, column, Align::Min);
            let lyrics_avail = lyrics_end - column.right() - gap;
            let lyrics_width = lyrics_avail.clamp(80.0, beside_width(below.width()));
            // Centre the block between the cover and the queue when there is
            // room to spare; it hugs the cover on narrow windows.
            let lyrics_x = column.right() + gap + (lyrics_avail - lyrics_width).max(0.0) / 2.0;
            let lyrics = Rect::from_min_max(
                pos2(lyrics_x, below.top()),
                pos2(lyrics_x + lyrics_width, below.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
            fullscreen_contents(app, &mut content, false);
        } else {
            // The cover and the lyrics are one group, centred in the window.
            let side = (below.width() * 0.34)
                .min(below.height() - 90.0)
                .clamp(200.0, 1100.0);
            let lyrics_width = (below.width() - side - gap).min(beside_width(below.width()));
            let left = below.center().x - (side + gap + lyrics_width) / 2.0;
            let column = Rect::from_min_size(
                pos2(left, below.center().y - (side + 90.0) / 2.0),
                vec2(side, side + 90.0),
            );
            big_cover(app, ui, column, Align::Min);
            let lyrics = Rect::from_min_max(
                pos2(column.right() + gap, below.top()),
                pos2(column.right() + gap + lyrics_width, below.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
            fullscreen_contents(app, &mut content, false);
        }
    } else {
        let span = Rect::from_min_max(
            pos2(below.left(), below.top()),
            pos2(lyrics_end, below.bottom()),
        );
        // Without the queue the span is the whole room, matching the stock
        // centred cover exactly.
        let min_side = if app.show_queue_panel { 160.0 } else { 200.0 };
        let side = (span.height() - 140.0)
            .min(span.width() * 0.5)
            .clamp(min_side, 1100.0);
        let column = Rect::from_center_size(span.center(), vec2(side, side + 90.0));
        big_cover(app, ui, column, Align::Center);
        // Why there are no words, quietly, under the song, or that they
        // are still being fetched.
        let (heading, detail) = match &app.lyrics {
            Loadable::Loaded(Some(_)) => (
                gettext(app.locale, "Instrumental"),
                gettext(app.locale, "No timed lyrics for this track."),
            ),
            Loadable::Loaded(None) => (
                gettext(app.locale, "No lyrics"),
                gettext(app.locale, "No lyrics found for this track."),
            ),
            Loadable::Failed(error) => (
                gettext(
                    app.locale,
                    // Translators: Keep {error} unchanged. It is the original failure detail.
                    "Couldn't fetch the lyrics: {error}",
                )
                .replace("{error}", error)
                .into(),
                Default::default(),
            ),
            Loadable::NotLoaded | Loadable::Loading => {
                (gettext(app.locale, "Loading…"), Default::default())
            }
        };
        let heading = ui.painter().text(
            pos2(column.center().x, column.bottom() + 8.0),
            egui::Align2::CENTER_TOP,
            heading,
            theme::semibold(13.0),
            Color32::from_gray(200),
        );
        if matches!(app.lyrics, Loadable::Failed(_)) {
            let retry = Rect::from_center_size(
                pos2(column.center().x, heading.bottom() + 24.0),
                vec2(column.width(), 32.0),
            );
            let mut retry_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(retry)
                    .layout(Layout::top_down(Align::Center)),
            );
            let label = gettext(app.locale, "Try again");
            if theme::pill_button(&mut retry_ui, &theme::Palette::dark(), &label, false).clicked() {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        ui.painter().text(
            pos2(column.center().x, heading.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            detail,
            theme::regular(13.0),
            Color32::from_gray(170),
        );
    }
}

/// The playing song's cover filling the top of `column`, with its title and
/// artists beneath, aligned to its left edge or centred.
fn big_cover(app: &mut App, ui: &mut egui::Ui, column: Rect, align: Align) {
    let Some(now) = app.now_playing() else {
        return;
    };
    let side = column.width();
    let cover = Rect::from_min_size(column.min, vec2(side, side));
    // Read from the sofa on a big screen, and still in the 90 points kept.
    let title = theme::semibold((side * 0.044).clamp(22.0, 32.0));
    let artists = theme::regular((side * 0.028).clamp(14.0, 20.0));
    let radius = 14.0;
    let scale = cover_scale(ui.ctx().animate_bool_with_time(
        egui::Id::unique("fullscreen-cover-playing"),
        now.playing,
        crate::motion::seconds(ui.ctx(), COVER_MOVE_SECONDS),
    ));
    // Scaled after it is painted, so the art keeps the one copy made for its
    // full size while it moves.
    let halo = app.now_playing_tint();
    let moved = egui::emath::TSTransform::new(cover.center().to_vec2() * (1.0 - scale), scale);
    ui.with_visual_transform(moved, |ui| {
        // The cover's own colour spills around it, under its shadow.
        if let Some(halo) = halo {
            ui.painter().add(
                egui::epaint::Shadow {
                    offset: [0, 0],
                    blur: 130,
                    spread: 10,
                    color: halo.gamma_multiply(0.4),
                }
                .as_shape(cover, radius),
            );
        }
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 18],
                blur: 48,
                spread: 0,
                color: Color32::from_black_alpha(140),
            }
            .as_shape(cover, radius),
        );
        widgets::playing_cover(
            ui,
            &theme::Palette::dark(),
            app.backend.art(),
            "fullscreen-lyrics",
            now.art_url.as_deref().or(now.art_small.as_deref()),
            cover,
            radius,
        );
    });
    let words = Rect::from_min_max(pos2(column.left(), cover.bottom() + 18.0), column.max);
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(words)
            .layout(Layout::top_down(align)),
    );
    text.spacing_mut().item_spacing.y = 4.0;
    let slide = widgets::playing_words(
        &mut text,
        "fullscreen-lyrics",
        app.song_way(),
        [
            (&now.title, title.clone(), Color32::WHITE),
            (&now.subtitle, artists.clone(), Color32::from_gray(225)),
        ],
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.title)
                .font(title.clone())
                .color(Color32::WHITE),
        )
        .truncate(),
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.subtitle)
                .font(artists.clone())
                .color(Color32::from_gray(225)),
        )
        .truncate(),
    );
    widgets::words_slid(&text, slide);
}

/// How long the cover takes to step back on pause and to return.
const COVER_MOVE_SECONDS: f32 = 0.45;

/// The cover's size from paused (0) to playing (1). It returns a little past
/// its full size and settles.
fn cover_scale(playing: f32) -> f32 {
    const PAUSED: f32 = 0.88;
    const PAST: f32 = 1.4;
    let t = playing.clamp(0.0, 1.0) - 1.0;
    PAUSED + (1.0 - PAUSED) * (1.0 + (PAST + 1.0) * t * t * t + PAST * t * t)
}

fn fullscreen_content_width(viewport_width: f32) -> f32 {
    let available = (viewport_width - 48.0).max(0.0);
    (viewport_width * 0.72).clamp(400.0, 960.0).min(available)
}

pub(super) fn preferred_backdrop_art(small: Option<String>, large: Option<String>) -> Option<String> {
    small.or(large)
}

fn background(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let art = app
        .now_playing()
        .and_then(|now| preferred_backdrop_art(now.art_small, now.art_url));
    let playing = app.now_playing().is_some_and(|now| now.playing);
    let painter = ui.painter().with_clip_rect(rect);
    let image = app
        .lyrics_backdrop
        .texture(ui.ctx(), app.backend.art(), art.as_deref())
        .map(|texture| (texture.id(), texture.resolution_vec2()));
    // Art that fills its picture is one layer the size of the window, already
    // as dark as it ends up. The art, a veil and a gradient were three, and
    // every frame draws them all again, whatever small thing moved.
    let (tint, veil) = backdrop_layers(image.map(|_| app.lyrics_backdrop.is_opaque()));
    if let (Some((texture, size)), Some(tint)) = (image, tint) {
        let flow = backdrop_flow(ui.ctx(), playing);
        let layer = |texture, size, strength: f32| {
            let uv = cover_uv(rect.size(), size);
            let tint = tint.map(|grey| Color32::from_gray(grey).gamma_multiply(strength));
            match flow {
                Some(time) => flowing_image(texture, rect, uv, tint, time),
                None => shaded_image(texture, rect, uv, tint),
            }
        };
        // For a moment after a change of song, the last one's lies beneath.
        let leaving = app.lyrics_backdrop.leaving(ui.ctx());
        if let Some((last, last_size, _)) = leaving {
            painter.add(layer(last, last_size, 1.0));
        }
        painter.add(layer(texture, size, leaving.map_or(1.0, |(_, _, come)| come)));
    }
    if let Some(veil) = veil {
        let [top, bottom] = veil.map(Color32::from_black_alpha);
        painter.add(widgets::vertical_gradient(rect, top, bottom));
    }
}

/// How much of its light the backdrop keeps at the top of the view and at
/// the bottom. It darkens downwards, so the words and the player bar read
/// over any cover.
const BACKDROP_LIGHT: [f32; 2] = [135.0 / 255.0, 135.0 / 255.0 * 160.0 / 255.0];

/// The tint of the blurred art before anything darkens it.
const BACKDROP_ART: u8 = 180;

/// What the backdrop paints, each as its shade at the top and at the bottom
/// of the view: the tint of the blurred art, and black over the whole view.
///
/// `art` is whether the art fills its whole picture, `None` while there is
/// no art. Art that does is tinted as dark as the black would make it and
/// needs no black: one layer the size of the window instead of two. A cover
/// with see-through parts shows the window through them, which only the
/// black darkens, so it keeps its own tint and the black over it. Without
/// art the black lies over the bare window.
fn backdrop_layers(art: Option<bool>) -> (Option<[u8; 2]>, Option<[u8; 2]>) {
    let black = BACKDROP_LIGHT.map(|light| (255.0 * (1.0 - light)).round() as u8);
    match art {
        Some(true) => {
            let tint = |light: f32| (f32::from(BACKDROP_ART) * light).round() as u8;
            (Some(BACKDROP_LIGHT.map(tint)), None)
        }
        Some(false) => (Some([BACKDROP_ART; 2]), Some(black)),
        None => (None, Some(black)),
    }
}

/// Frames a second the backdrop flows at: it moves slowly, and each frame
/// draws the whole view.
const BACKDROP_FPS: u32 = 20;

/// How long the backdrop has flowed, in seconds: it moves with the music and
/// rests with it. `None` when less motion is asked for.
fn backdrop_flow(ctx: &egui::Context, playing: bool) -> Option<f32> {
    if crate::motion::reduced(ctx) {
        return None;
    }
    let now = ctx.input(|input| input.time);
    let id = egui::Id::unique("lyrics-backdrop-flow");
    Some(ctx.data_mut(|data| {
        let (last, flowed) = data.get_temp_mut_or_insert_with(id, || (now, 0.0_f64));
        if playing {
            // A pause between frames is no reason to leap.
            *flowed += (now - *last).clamp(0.0, 0.25);
        }
        *last = now;
        *flowed as f32
    }))
}

/// Where the flowing backdrop reads its picture for the point `at` of the
/// view, both from 0 to 1: slow waves of different lengths, which bend the
/// blurred colours like liquid and never leave the picture.
fn flowing_point(at: egui::Vec2, time: f32) -> egui::Vec2 {
    const KEPT: f32 = 0.68;
    const WAVE: f32 = 0.08;
    let wave = |along: f32, across: f32, speed: f32| {
        (along * 4.2 + time * speed).sin() + (across * 3.1 - time * speed * 0.7).cos()
    };
    let bent = vec2(wave(at.y, at.x, 0.33), wave(at.x, at.y, 0.27)) * WAVE;
    (vec2(0.5, 0.5) + (at - vec2(0.5, 0.5)) * KEPT + bent).clamp(egui::Vec2::ZERO, vec2(1.0, 1.0))
}

/// [`shaded_image`] bent by [`flowing_point`]: still one layer the size of
/// the window, only cut into a coarse grid.
fn flowing_image(
    texture: egui::TextureId,
    rect: Rect,
    uv: Rect,
    [top, bottom]: [Color32; 2],
    time: f32,
) -> egui::Shape {
    const COLUMNS: u32 = 16;
    const ROWS: u32 = 10;
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.reserve_vertices(((COLUMNS + 1) * (ROWS + 1)) as usize);
    mesh.reserve_triangles((COLUMNS * ROWS * 2) as usize);
    for row in 0..=ROWS {
        let y = row as f32 / ROWS as f32;
        let color = top.lerp_to_gamma(bottom, y);
        for column in 0..=COLUMNS {
            let at = vec2(column as f32 / COLUMNS as f32, y);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rect.min + at * rect.size(),
                uv: uv.min + flowing_point(at, time) * uv.size(),
                color,
            });
        }
    }
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let corner = row * (COLUMNS + 1) + column;
            let below = corner + COLUMNS + 1;
            mesh.add_triangle(corner, corner + 1, below + 1);
            mesh.add_triangle(corner, below + 1, below);
        }
    }
    egui::Shape::mesh(mesh)
}

/// `texture` over `rect`, cut to `uv` and tinted from `top` down to `bottom`.
pub(super) fn shaded_image(
    texture: egui::TextureId,
    rect: Rect,
    uv: Rect,
    [top, bottom]: [Color32; 2],
) -> egui::Shape {
    let mut mesh = egui::Mesh::with_texture(texture);
    for (pos, uv, color) in [
        (rect.left_top(), uv.left_top(), top),
        (rect.right_top(), uv.right_top(), top),
        (rect.right_bottom(), uv.right_bottom(), bottom),
        (rect.left_bottom(), uv.left_bottom(), bottom),
    ] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

pub(super) fn cover_uv(view: egui::Vec2, image: egui::Vec2) -> Rect {
    let ratio = (view.x / view.y.max(1.0)) / (image.x / image.y.max(1.0));
    let size = if ratio > 1.0 {
        vec2(1.0, 1.0 / ratio)
    } else {
        vec2(ratio, 1.0)
    };
    Rect::from_center_size(pos2(0.5, 0.5), size)
}

/// `choice` offers to give the words the whole window.
fn fullscreen_header(app: &mut App, ui: &mut egui::Ui, choice: bool) {
    let palette = theme::Palette::dark();
    let shown = controls_shown(ui.ctx());
    ui.horizontal(|ui| {
        ui.multiply_opacity(shown);
        if shown <= 0.0 {
            // Out of sight, its buttons take no clicks and show no tooltips.
            ui.disable();
        }
        theme::text(
            ui,
            gettext(app.locale, "Lyrics"),
            theme::bold(18.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::Shrink,
                18.0,
                palette.text,
                palette.text,
                &gettext(app.locale, "Leave full screen (Esc)"),
            )
            .clicked()
            {
                app.actions.push(Action::SetLyricsFullscreen(false));
            }
            options_menu(app, ui, &palette);
            visualizer_menu(app, ui, &palette);
            if has_words(app) {
                karaoke_controls(app, ui, &palette);
            }
            if choice
                && !app.karaoke
                && theme::pill_button(
                    ui,
                    &palette,
                    &gettext(app.locale, "Big lyrics"),
                    app.settings.lyrics_big,
                )
                .clicked()
            {
                app.settings.lyrics_big = !app.settings.lyrics_big;
                app.actions.push(Action::SettingsChanged);
                // The words move to other places: bring the sung one back.
                app.actions.push(Action::FollowLyrics);
            }
            let loaded = !app.settings.lyrics_free && matches!(&app.lyrics, Loadable::Loaded(Some(_)));
            if loaded
                && !app.lyrics_following
                && theme::pill_button(
                    ui,
                    &palette,
                    &pgettext(app.locale, "lyrics", "Follow"),
                    false,
                )
                .clicked()
            {
                app.actions.push(Action::FollowLyrics);
            }
        });
    });
}

/// The button that chooses what moves with the sound in full screen.
fn visualizer_menu(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette) {
    use crate::settings::PlayerBarVis;
    if !app.visualizers_available() {
        return;
    }
    let locale = app.locale;
    let current = app.settings.fullscreen_vis;
    let color = if current == PlayerBarVis::Off { palette.secondary } else { palette.text };
    let button = theme::icon_button(
        ui,
        Icon::AudioLines,
        18.0,
        color,
        palette.text,
        &gettext(locale, "Visualizer (V)"),
    );
    fastframe_ui::Menu::new().show(&button, |menu| {
        for (mode, label) in [
            (PlayerBarVis::Off, gettext(locale, "Off")),
            (PlayerBarVis::Spectrum, gettext(locale, "Spectrum")),
            (PlayerBarVis::Waveform, gettext(locale, "Waveform")),
        ] {
            let chosen = (mode == current).then_some(Icon::Check);
            if widgets::menu_item(menu, palette, chosen, &label) {
                app.actions.push(Action::SetFullscreenVis(mode));
            }
        }
    });
}

/// Karaoke's button and, while it is on, how much of the voice stays as a
/// guide and the key it is sung in.
fn karaoke_controls(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette) {
    let locale = app.locale;
    if theme::pill_button(ui, palette, &gettext(locale, "Karaoke"), app.karaoke).clicked() {
        app.actions.push(Action::ToggleKaraoke);
    }
    if !app.karaoke || !app.studio_available() || ui.available_width() < 420.0 {
        return;
    }
    ui.add_space(8.0);
    let key = app.karaoke_key;
    for (icon, step, tip) in [
        (Icon::Plus, 1, gettext(locale, "Sing higher")),
        (Icon::Minus, -1, gettext(locale, "Sing lower")),
    ] {
        if step < 0 {
            // Translators: {key} is how many semitones the song is moved, such as +2.
            let label = gettext(locale, "Key {key}").replace("{key}", &format!("{key:+}"));
            theme::text(ui, label, theme::medium(13.0), palette.text);
        }
        if theme::icon_button(ui, icon, 16.0, palette.text, palette.text, &tip).clicked() {
            app.actions.push(Action::SetKaraokeKey(key + step));
        }
    }
    ui.add_space(12.0);
    let guide = gettext(locale, "Guide voice");
    let (_, rect) = ui.allocate_space(vec2(96.0, 16.0));
    let id = egui::Id::unique("karaoke-voice");
    match widgets::thin_slider_at(ui, palette, id, &guide, app.settings.karaoke_voice, rect, Some(0.05)) {
        widgets::SliderEvent::Dragging(level) | widgets::SliderEvent::Committed(level) => {
            app.actions.push(Action::SetKaraokeVoice(if level < 0.03 { 0.0 } else { level }));
        }
        widgets::SliderEvent::None => {}
    }
    theme::text(ui, guide, theme::medium(13.0), palette.text);
}

/// The colour the words are sung in with karaoke: the cover's, made light
/// enough to read from across the room.
fn karaoke_colour(app: &App) -> Color32 {
    use egui::ecolor::Hsva;
    let tint = app
        .now_playing_palette()
        .and_then(|colours| colours.iter().copied().find(|rgb| crate::images::has_hue(*rgb)));
    let mut colour = tint.map_or(Hsva::new(0.12, 0.6, 1.0, 1.0), Hsva::from_srgb);
    colour.s = colour.s.clamp(0.35, 0.6);
    colour.v = 1.0;
    Color32::from(colour)
}

fn track_heading(app: &mut App, ui: &mut egui::Ui, big: bool) {
    if let Some(now) = app.now_playing() {
        let size = if big {
            (ui.available_width() * 0.045).clamp(52.0, 110.0)
        } else {
            52.0
        };
        let title = theme::semibold(size * 0.423);
        let artists = theme::regular(size * 0.25);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            widgets::playing_cover(
                ui,
                &theme::Palette::dark(),
                app.backend.art(),
                "lyrics-heading",
                app.small_art(&now, size),
                rect,
                4.0,
            );
            ui.vertical(|ui| {
                let slide = widgets::playing_words(
                    ui,
                    "lyrics-heading",
                    app.song_way(),
                    [
                        (&now.title, title.clone(), Color32::WHITE),
                        (&now.subtitle, artists.clone(), Color32::from_gray(235)),
                    ],
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.title)
                            .font(title)
                            .color(Color32::WHITE),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.subtitle)
                            .font(artists)
                            .color(Color32::from_gray(235)),
                    )
                    .truncate(),
                );
                widgets::words_slid(ui, slide);
            });
        });
    }
}

/// How far into the wait for the first line, `first` long, each of the three
/// dots is lit.
fn dots_lit(position: u32, first: u32) -> [f32; 3] {
    let come = position as f32 / first.max(1) as f32 * 3.0;
    [0.0, 1.0, 2.0].map(|dot| (come - dot).clamp(0.0, 1.0))
}

/// Three dots above the first line that light up while the song opens, when
/// it does so for long enough to wonder.
fn intro_dots(
    ui: &egui::Ui,
    lyrics: &crate::lyrics::Lyrics,
    position: u32,
    size: f32,
    gap: f32,
    centred: bool,
) {
    const WORTH_IT_MS: u32 = 4_000;
    let Some(first) = lyrics.lines.iter().find_map(|line| line.at_ms) else {
        return;
    };
    if first < WORTH_IT_MS {
        return;
    }
    let radius = size * 0.11;
    let left = if centred {
        ui.cursor().left() + ui.available_width() * 0.5 - radius * 3.6
    } else {
        ui.cursor().left() + radius
    };
    let y = ui.cursor().top() - gap.min(size * 0.5);
    for (index, lit) in dots_lit(position, first).into_iter().enumerate() {
        ui.painter().circle_filled(
            pos2(left + index as f32 * radius * 3.6, y),
            radius * (0.8 + 0.2 * lit),
            Color32::WHITE.gamma_multiply(0.25 + 0.75 * lit),
        );
    }
}

fn fullscreen_contents(app: &mut App, ui: &mut egui::Ui, big: bool) {
    let palette = theme::Palette::dark();
    let Some(now) = app.now_playing() else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        Loadable::Failed(error) => {
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.text);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };
    app.request_translation();
    let mut now = now;
    let ahead = app.lyrics_position(&now);
    // Where a click on a line goes, against where the line shows.
    let offset = app.lyrics_shift(&now.uri);
    now.position_ms = ahead;
    let free = app.settings.lyrics_free && lyrics.synced;
    let synced = lyrics.synced && !free;
    let active = lyrics.active_line(now.position_ms).filter(|_| synced);
    // A Follow click resets the remembered line after drawing. Other frames
    // record the shown line before any line-click action restores following.
    if !app
        .actions
        .iter()
        .any(|action| matches!(action, Action::FollowLyrics))
    {
        app.actions.push(Action::LyricsLineShown(active));
    }
    let viewport = ui.available_rect_before_wrap();
    let manual_scroll = ui.rect_contains_pointer(viewport)
        && ui.input(|input| {
            input.smooth_scroll_delta.y != 0.0
                || (input.pointer.primary_down() && input.pointer.delta().y != 0.0)
        });
    let following = app.lyrics_following && !manual_scroll;
    let follow = following && app.lyrics_line_shown != Some(active);
    let animation = crate::motion::scroll(ui.ctx(), 0.45);
    let size = fullscreen_line_size(ui.available_width(), big) * app.settings.lyrics_scale;
    let pointed = controls_shown(ui.ctx()) > 0.0;
    let sung_colour = if app.karaoke { karaoke_colour(app) } else { palette.text };
    let gap = (size * 0.64).max(FULLSCREEN_LINE_GAP);
    // The line being sung grows and fills with white as it is sung; each
    // line wraps for its full size all along, so growing can't rewrap its
    // words. A line takes 300 ms to light up or fade.
    ui.spacing_mut().scroll.fade.strength = 0.0;
    egui::ScrollArea::vertical()
        .id_salt(("fullscreen-lyrics-scroll", &now.uri))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                    animation,
                );
            }
            // Room for the first line to sit where a sung line sits.
            let padding = if synced {
                (viewport.height() * SUNG_LINE_AT - size).max(12.0)
            } else {
                12.0
            };
            ui.add_space(padding);
            if synced && active.is_none() {
                intro_dots(ui, &lyrics, now.position_ms, size, gap, app.settings.lyrics_centered);
            }
            // Where the line being sung and the last line end, for the room
            // the last line needs below it.
            let mut sung_center = None;
            let mut sung_height = 0.0;
            let mut last_bottom = 0.0;
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("lyric-line").with(("fullscreen", &now.uri, index)),
                    is_active,
                    crate::motion::seconds(ui.ctx(), 0.3),
                );
                let grown = if synced {
                    1.0 + (SUNG_LINE_GROWTH - 1.0) * lit
                } else {
                    1.0
                };
                // On its way between quiet and sung, a line is the nearer
                // size's letters scaled, never a size of its own.
                let (drawn, scale) = drawn_from(grown);
                let wrap = ui.available_width() / SUNG_LINE_GROWTH * drawn;
                let font = theme::bold(size * drawn);
                // A timed line with no words is the band playing on: dots
                // that fill while it is, a note otherwise.
                let text = match (line.text.is_empty() && synced, is_active) {
                    (true, true) => DOTS,
                    (true, false) => "\u{266a}",
                    _ => line.text.as_str(),
                };
                // Untimed words have nowhere to jump to, but a click on them
                // is still on a line, so it must not reach the backdrop.
                let sense = Sense::click();
                let galley = crate::bidi::layout(
                    ui.painter(),
                    text,
                    font,
                    palette.text,
                    wrap,
                    usize::MAX,
                    None,
                );
                let galley = aligned(
                    scaled(galley, scale),
                    ui.available_width(),
                    app.settings.lyrics_centered,
                );
                let center = ui.cursor().top() + galley.size().y * 0.5;
                // Several rows fade by their last one below, so none is cut
                // where the view ends.
                let below = viewport.bottom() - center - (galley.size().y - size).max(0.0) * 0.5;
                let edge = ((center - viewport.top()).min(below) / (size * 2.0))
                    .clamp(0.0, 1.0);
                let fade = edge * edge * (3.0 - 2.0 * edge);
                let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, text)
                });
                let painter = ui.painter();
                if synced {
                    // Quiet lines, then the sung one filling syllable by
                    // syllable in white, as in the side panel.
                    let hover = if response.hovered() && !is_active && pointed { 0.25 } else { 0.0 };
                    let distance = active.map(|at| index as i32 - at as i32);
                    let quiet = hover
                        + match distance {
                            // Karaoke keeps the eye on this line and the next.
                            Some(distance) if app.karaoke => match distance {
                                ..=0 => 0.1,
                                1 => 0.7,
                                _ => 0.28,
                            },
                            distance => quiet_alpha(distance),
                        };
                    let quiet = palette.text.gamma_multiply((quiet + (0.55 - quiet) * lit) * fade);
                    if !is_active {
                        if ui.is_rect_visible(rect) {
                            painter.galley_with_override_text_color(rect.min, galley.clone(), quiet);
                        }
                    } else {
                        let (progress, sung) = sung(&lyrics, index, &now);
                        if !crate::motion::reduced(ui.ctx()) {
                            glow(painter, rect.min, &galley, sung, size, fade * lit);
                        }
                        let bright = quiet.blend(sung_colour.gamma_multiply(fade * lit.max(0.4)));
                        painter.galley(rect.min, filled(&galley, sung, bright, quiet), quiet);
                        if now.playing && still_filling(ui, rect, progress) {
                            next_fill_frame(app, ui, &lyrics, index, &now);
                        }
                    }
                } else {
                    painter.galley_with_override_text_color(
                        rect.min,
                        galley.clone(),
                        palette.text.gamma_multiply(fade),
                    );
                }
                line_menu(app, ui, &palette, &response, &lyrics, index);
                let light = if synced {
                    0.7 * quiet_alpha(active.map(|at| index as i32 - at as i32)).max(0.9 * lit)
                } else {
                    0.6
                };
                let below = translation(app, ui, &line.text, size, palette.text.gamma_multiply(light * fade));
                if is_active {
                    sung_center = Some(rect.center().y);
                    sung_height = rect.height();
                }
                last_bottom = below.unwrap_or(rect.bottom());
                if synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    app.actions.push(Action::Seek(shifted(at_ms, -offset)));
                    app.actions.push(Action::FollowLyrics);
                }
                if is_active && follow {
                    show_sung_line(ui, rect, Some(animation));
                }
                ui.add_space(gap);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if following && !free && !synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                    animation,
                );
            }
            // Room for the last line to rise to where a sung line sits, only
            // as far as the line being sung still has to rise.
            ui.add_space(end_room(
                viewport.height(),
                synced,
                sung_height,
                content_below_sung_line(sung_center, last_bottom, gap),
            ));
        });
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if manual_scroll && app.lyrics_following {
        app.actions.push(Action::PauseLyricsFollow);
    }
    if synced {
        wake_for_next_line(app, ui, &now, &lyrics);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    /// The sung line asks for frames only while they would change it.
    #[test]
    fn a_filled_or_hidden_line_asks_for_no_frames() {
        egui::__run_test_ui(|ui| {
            let seen = ui.max_rect();
            assert!(super::still_filling(ui, seen, 0.5));
            assert!(!super::still_filling(ui, seen, 1.0));
            let above = seen.translate(egui::vec2(0.0, -2.0 * ui.clip_rect().height() - 9999.0));
            assert!(!super::still_filling(ui, above, 0.5));
        });
    }

    use super::{fullscreen_content_width, preferred_backdrop_art};

    /// The room past the last line is only what the centre of the line being
    /// sung still needs to reach its place: none when the lines below already
    /// fill the view, and more as they run out.
    #[test]
    fn room_after_the_sung_line_is_only_what_it_still_needs() {
        let h = 1000.0;
        assert_eq!(super::room_after_sung_line(h, 100.0, None), 0.0);
        assert_eq!(super::room_after_sung_line(h, 100.0, Some(5000.0)), 0.0);
        // From a centre 400 to a last bottom 900, plus the 27 gap, the
        // room left under a 100-tall row is 273.
        let below = super::content_below_sung_line(Some(400.0), 900.0, 27.0);
        assert_eq!(below, Some(527.0));
        assert_eq!(super::room_after_sung_line(h, 100.0, below), 273.0);
    }

    /// A row too tall for the follow position to let it rise is clamped to
    /// the top, so its room is measured from there rather than 20% down.
    #[test]
    fn a_tall_sung_row_does_not_need_room_above_its_clamped_follow() {
        let h = 1000.0;
        // A 600-tall final row: above clamps to zero, so only the 300 below
        // its centre and the 27 gap need room.
        let below = super::content_below_sung_line(Some(300.0), 600.0, 27.0);
        assert_eq!(super::above_sung_line(h, 600.0), 0.0);
        assert_eq!(below, Some(327.0));
        assert_eq!(super::room_after_sung_line(h, 600.0, below), 373.0);
        // A short row still rises to SUNG_LINE_AT.
        assert_eq!(super::above_sung_line(h, 100.0), 150.0);
    }

    /// Words without timing have no sung line to raise, so both views keep a
    /// small floor at the end instead of 80% of the view.
    #[test]
    fn untimed_lyrics_leave_only_the_small_end_floor() {
        let h = 1000.0;
        assert_eq!(super::end_room(h, false, 0.0, None), 60.0);
        assert_eq!(super::end_room(h, false, 0.0, Some(900.0)), 60.0);
        assert_ne!(
            super::end_room(h, false, 0.0, None),
            h * (1.0 - super::SUNG_LINE_AT)
        );
        // The timed path still returns what the sung line needs.
        assert_eq!(super::end_room(h, true, 100.0, Some(527.0)), 273.0);
    }

    /// A line growing into the sung line is laid out at one of two sizes all
    /// the way, and scaled to the rest, so the font atlas is asked for two
    /// sizes however long the songs go on.
    #[test]
    fn a_growing_line_is_drawn_from_the_quiet_or_the_sung_letters() {
        let sung = super::SUNG_LINE_GROWTH;
        for step in 0..=300 {
            let grown = 1.0 + (sung - 1.0) * step as f32 / 300.0;
            let (drawn, scale) = super::drawn_from(grown);
            assert!(drawn == 1.0 || drawn == sung, "step {step}");
            assert!((drawn * scale - grown).abs() < 1e-6, "step {step}");
        }
        // At rest a line is its letters as they were drawn.
        assert_eq!(super::drawn_from(1.0), (1.0, 1.0));
        assert_eq!(super::drawn_from(sung), (sung, 1.0));
    }

    /// A lyric line laid out at `size` points.
    fn line(ui: &egui::Ui, size: f32) -> Arc<egui::Galley> {
        line_of(ui, "Words of a song", size)
    }

    /// `text` as a lyric line laid out at `size` points.
    fn line_of(ui: &egui::Ui, text: &str, size: f32) -> Arc<egui::Galley> {
        crate::bidi::layout(
            ui.painter(),
            text,
            crate::theme::bold(size),
            egui::Color32::WHITE,
            f32::INFINITY,
            usize::MAX,
            None,
        )
    }

    /// What the font atlas holds after a pass that draws `pass`.
    fn atlas_after(ctx: &egui::Context, pass: impl Fn(&egui::Ui)) -> egui::ColorImage {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| pass(ui));
        output.textures_delta.clear();
        ctx.fonts(|fonts| fonts.image())
    }

    /// A scaled line takes the room of its size and is made of the letters
    /// already in the font atlas, where a line laid out at a size of its own
    /// adds its letters to it.
    #[test]
    fn a_scaled_line_adds_no_letters_to_the_font_atlas() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let before = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 30.0);
        });
        let after = atlas_after(&ctx, |ui| {
            let size = line(ui, 30.0).size();
            for step in 1..=20 {
                let scale = 1.0 + 0.15 * step as f32 / 20.0;
                let grown = super::scaled(line(ui, 30.0), scale).size();
                assert!((grown.x - size.x * scale).abs() < 0.01, "step {step}");
                assert!((grown.y - size.y * scale).abs() < 0.01, "step {step}");
            }
        });
        assert!(before == after, "a scaled line added letters");
        let resized = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 31.5);
        });
        assert!(after != resized, "a size of its own adds its letters");
    }

    /// Whether every letter `galley` draws has its middle inside the span
    /// its glyph says it takes.
    fn letters_in_place(galley: &egui::Galley) -> bool {
        galley.rows.iter().all(|placed| {
            let row = &placed.row;
            row.glyphs.iter().all(|glyph| {
                if glyph.uv_rect.is_nothing() {
                    return true;
                }
                let first = glyph.first_vertex as usize;
                let quad = &row.visuals.mesh.vertices[first..first + 4];
                let middle = quad.iter().map(|vertex| vertex.pos.x).sum::<f32>() / 4.0;
                (glyph.pos.x..=glyph.max_x()).contains(&middle)
            })
        })
    }

    /// A scaled line's glyphs say where its letters now are. An emoji's
    /// picture is painted from its glyph, so on a growing line it would
    /// otherwise stay where the emoji was laid out, off its place by more
    /// the further along the line it is.
    #[test]
    fn a_scaled_line_keeps_each_glyph_under_its_letter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text = "Words of a song that goes on \u{1F600} and on";
            let laid_out = line_of(ui, text, 30.0);
            assert!(letters_in_place(&laid_out), "as laid out");
            for scale in [0.935, 1.05, 1.075] {
                let scaled = super::scaled(laid_out.clone(), scale);
                assert!(letters_in_place(&scaled), "scaled by {scale}");
            }
        });
        output.textures_delta.clear();
    }

    /// A line too long for the mini player's row starts at its beginning,
    /// slides with the singing and stops at its end; one that fits stays.
    #[test]
    fn a_long_line_slides_along_with_the_singing() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text = "a line with far more words than the small window holds";
            let galley = crate::bidi::layout_line(
                ui.painter(),
                text,
                crate::theme::medium(12.5),
                egui::Color32::WHITE,
            );
            let width = galley.size().x;
            let room = width / 2.0;
            let count = text.chars().count();
            let places: Vec<f32> =
                (0..=count).map(|lit| super::slid(&galley, lit as f32, room)).collect();
            assert_eq!(places[0], 0.0);
            assert!(places.windows(2).all(|pair| pair[0] <= pair[1]), "{places:?}");
            assert!((places[count] - (width - room)).abs() < 0.01);
            assert_eq!(super::slid(&galley, 20.0, width + 1.0), 0.0);
        });
        output.textures_delta.clear();
    }

    /// The sung part of a line is bright, what follows the soft edge quiet,
    /// and a row below waits its turn; a right-to-left line fills from the
    /// right.
    #[test]
    fn a_line_fills_its_letters_in_reading_order() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let (bright, quiet) = (egui::Color32::WHITE, egui::Color32::from_gray(90));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let colour = |galley: &egui::Galley, row: usize, glyph: usize| {
                let row = &galley.rows[row].row;
                let first = row.glyphs[glyph].first_vertex as usize;
                row.visuals.mesh.vertices[first].color
            };
            let words = line(ui, 30.0);
            let half = super::filled(&words, 5.5, bright, quiet);
            assert_eq!(colour(&half, 0, 0), bright);
            assert_eq!(colour(&half, 0, 14), quiet);
            let none = super::filled(&words, 0.0, bright, quiet);
            assert_eq!(colour(&none, 0, 0), quiet);
            let all = super::filled(&words, 15.0, bright, quiet);
            assert!((0..15).filter(|at| *at != 5 && *at != 8 && *at != 10).all(|at| colour(&all, 0, at) == bright));
            let rows = crate::bidi::layout(
                ui.painter(), "one two", crate::theme::bold(30.0), bright, 70.0, usize::MAX, None,
            );
            assert_eq!(rows.rows.len(), 2);
            let first = super::filled(&rows, 2.0, bright, quiet);
            assert_eq!(colour(&first, 1, 0), quiet);

            let hebrew = line_of(ui, "\u{5e9}\u{5dc}\u{5d5}\u{5dd}", 30.0);
            let begun = super::filled(&hebrew, 1.0, bright, quiet);
            assert!(hebrew.rows[0].row.glyphs[0].pos.x > hebrew.rows[0].row.glyphs[3].pos.x);
            assert_eq!(colour(&begun, 0, 0), bright);
            assert_eq!(colour(&begun, 0, 3), quiet);
        });
        output.textures_delta.clear();
    }

    /// Every row stays inside the column: in its middle when centred, and
    /// along the right edge for a right-to-left script.
    #[test]
    fn rows_are_placed_inside_their_column() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let plain = line(ui, 30.0);
            let width = plain.size().x;
            assert!(Arc::ptr_eq(&plain, &super::aligned(plain.clone(), 900.0, false)));
            let middle = super::aligned(plain, 900.0, true);
            assert!((middle.rows[0].pos.x - (900.0 - width) / 2.0).abs() < 1.0);
            assert_eq!(middle.size().x, 900.0);
            let hebrew = line_of(ui, "\u{5e9}\u{5dc}\u{5d5}\u{5dd}", 30.0);
            let right = super::aligned(hebrew, 900.0, false);
            let row = &right.rows[0];
            assert!(row.pos.x > 0.0 && (row.pos.x + row.row.size.x - 900.0).abs() < 1.0);
        });
        output.textures_delta.clear();
    }

    /// The backdrop is one layer as dark as the three it was: the art at 180
    /// of 255, under black at 120, under a gradient to black that reached 95
    /// at the bottom. Without art the same black lies over the bare window.
    #[test]
    fn the_backdrop_is_one_layer_as_dark_as_the_three_it_was() {
        let veiled = 1.0 - 120.0 / 255.0;
        let shaded = veiled * (1.0 - 95.0 / 255.0);
        let (tint, veil) = super::backdrop_layers(Some(true));
        let art = |light: f32| (180.0 * light).round() as u8;
        assert_eq!(tint, Some([art(veiled), art(shaded)]));
        assert_eq!(tint, Some([95, 60]));
        assert_eq!(veil, None, "art that fills its picture needs no black");
        assert_eq!(super::backdrop_layers(None), (None, Some([120, 170])));
    }

    /// A cover with see-through parts shows the window through them, and
    /// only black over the whole view darkens that. So it is the art at 180
    /// under the two blacks as one, which leaves the art as dark as before.
    #[test]
    fn a_see_through_cover_keeps_the_black_over_it() {
        let (tint, veil) = super::backdrop_layers(Some(false));
        assert_eq!(tint, Some([180, 180]));
        assert_eq!(veil, Some([120, 170]));
        let under = |veil: u8| (180.0 * (1.0 - f32::from(veil) / 255.0)).round() as u8;
        let (whole, _) = super::backdrop_layers(Some(true));
        assert_eq!(whole, Some([under(120), under(170)]));
    }

    #[test]
    fn fullscreen_backdrop_prefers_small_art_with_large_art_as_fallback() {
        let small = "small".to_string();
        let large = "large".to_string();
        assert_eq!(
            preferred_backdrop_art(Some(small.clone()), Some(large.clone())),
            Some(small)
        );
        assert_eq!(
            preferred_backdrop_art(None, Some(large.clone())),
            Some(large)
        );
        assert_eq!(preferred_backdrop_art(None, None), None);
    }

    #[test]
    fn fullscreen_content_width_never_inverts_a_narrow_viewport() {
        for viewport_width in [0.0, 24.0, 47.0, 48.0, 64.0, 760.0, 2_000.0] {
            let width = fullscreen_content_width(viewport_width);
            assert!(width >= 0.0);
            assert!(width <= (viewport_width - 48.0).max(0.0));
        }
        assert_eq!(fullscreen_content_width(47.0), 0.0);
        assert_eq!(fullscreen_content_width(2_000.0), 960.0);
    }

    #[test]
    fn big_words_are_larger_than_those_beside_the_cover_and_fit_the_window() {
        for viewport in [900.0, 1280.0, 1600.0, 1920.0, 3840.0] {
            let width = super::big_content_width(viewport);
            assert!(width <= viewport - 96.0);
            assert!(
                super::fullscreen_line_size(width, true)
                    > super::fullscreen_line_size(super::LYRICS_BESIDE_WIDTH, false)
                    || viewport < 1000.0
            );
        }
        assert_eq!(super::big_content_width(0.0), 0.0);
    }

    #[test]
    fn lines_step_back_with_their_distance() {
        use super::quiet_alpha;
        assert!(quiet_alpha(Some(1)) > quiet_alpha(Some(3)));
        assert!(quiet_alpha(Some(40)) >= 0.3);
        assert!(quiet_alpha(Some(-1)) < quiet_alpha(Some(40)));
    }

    #[test]
    fn the_cover_rests_smaller_and_settles_at_full_size() {
        use super::cover_scale;
        assert!((cover_scale(0.0) - 0.88).abs() < 1e-4);
        assert!((cover_scale(1.0) - 1.0).abs() < 1e-4);
        assert!((0..=100).all(|step| cover_scale(step as f32 / 100.0) < 1.02));
    }

    #[test]
    fn the_backdrop_flows_with_the_music_and_rests_without_it() {
        let ctx = egui::Context::default();
        let flow = |time: f64, playing: bool| {
            let mut flowed = None;
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                flowed = super::backdrop_flow(ui.ctx(), playing);
            });
            output.textures_delta.clear();
            flowed
        };
        assert_eq!(flow(1.0, true), Some(0.0));
        assert!(flow(1.1, true).unwrap() > 0.05);
        let paused = flow(1.2, false);
        assert_eq!(flow(5.0, false), paused);
        // Resuming goes on from there instead of leaping.
        assert!(flow(5.05, true).unwrap() - paused.unwrap() < 0.1);
        crate::motion::apply(&ctx, true);
        assert_eq!(flow(5.1, true), None);
    }

    #[test]
    fn the_next_song_shows_only_near_the_end_of_a_song_of_some_length() {
        use super::near_the_end;
        assert!(!near_the_end(100_000, 180_000, 0));
        assert!(near_the_end(161_000, 180_000, 0));
        assert!(near_the_end(151_000, 180_000, 10_000));
        assert!(!near_the_end(20_000, 30_000, 0));
        assert!(!near_the_end(0, 0, 0));
    }

    #[test]
    fn the_opening_dots_light_one_after_the_other() {
        use super::dots_lit;
        assert_eq!(dots_lit(0, 9_000), [0.0, 0.0, 0.0]);
        assert_eq!(dots_lit(4_500, 9_000), [1.0, 0.5, 0.0]);
        assert_eq!(dots_lit(9_000, 9_000), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn the_controls_rest_once_nobody_touches_anything() {
        let ctx = egui::Context::default();
        let rest = |time: f64, busy: bool, moved: bool| {
            let mut resting = false;
            let mut input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            if moved {
                input
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(time as f32, 5.0)));
            }
            let mut output = ctx.run_ui(input, |ui| {
                resting = super::controls_resting(ui.ctx(), busy);
            });
            output.textures_delta.clear();
            resting
        };
        assert!(!rest(1.0, false, false));
        assert!(!rest(4.0, false, false));
        assert!(rest(5.5, false, false));
        assert!(!rest(6.0, false, true), "a moved pointer brings them back");
        assert!(rest(10.5, false, false));
        assert!(!rest(20.0, true, false), "a pause keeps them");
        assert!(!rest(23.0, false, false));
        assert!(rest(24.5, false, false));
    }

    #[test]
    fn the_flowing_backdrop_never_reads_outside_its_picture() {
        for step in 0..400 {
            let time = step as f32 * 0.7;
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
                let read = super::flowing_point(egui::vec2(x, y), time);
                assert!((0.0..=1.0).contains(&read.x) && (0.0..=1.0).contains(&read.y));
            }
        }
    }


}

#[cfg(test)]
mod shift_tests {
    #[test]
    fn a_shift_never_goes_before_the_start() {
        assert_eq!(super::shifted(1_000, 250), 1_250);
        assert_eq!(super::shifted(100, -250), 0);
    }
}
