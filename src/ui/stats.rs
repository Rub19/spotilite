//! The Statistics page: listening time, plays and favourites, from the
//! plays made on this computer ([`crate::stats`]).

use std::sync::Arc;

use egui::{Color32, CornerRadius, CursorIcon, Rect, Sense, Vec2, pos2, vec2};
use jiff::ToSpan;

use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Page};
use crate::stats::{Ranked, StatsRange, Summary};
use crate::theme::{self, Icon, Palette};
use crate::wrapped_poster::{WrappedExport, WrappedLabels};

use super::widgets;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatsMode {
    FourWeeks,
    Year,
    AllTime,
    Month,
    CalendarYear,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Artist,
    Song,
    Album,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(12.0);
    let title = theme::text(
        ui,
        gettext(locale, "Statistics"),
        theme::bold(30.0),
        palette.text,
    );
    ui.add_space(4.0);
    theme::text(
        ui,
        gettext(
            locale,
            "From the songs played on this computer. Nothing leaves it.",
        ),
        theme::regular(13.5),
        palette.secondary,
    );
    ui.add_space(14.0);

    let now = jiff::Zoned::now();
    let today = now.date();
    let (avail_months, avail_years) = calendar(app, ui, &now);

    let mode_id = egui::Id::unique("stats-mode");
    let month_id = egui::Id::unique("stats-month-pick");
    let year_id = egui::Id::unique("stats-year-pick");
    let custom_start_id = egui::Id::unique("stats-custom-start");
    let custom_end_id = egui::Id::unique("stats-custom-end");

    let mut mode = ui
        .data(|data| data.get_temp::<StatsMode>(mode_id))
        .unwrap_or(StatsMode::FourWeeks);
    let mut month_pick = ui
        .data(|data| data.get_temp::<(i32, i8)>(month_id))
        .unwrap_or((i32::from(today.year()), today.month()));
    let mut year_pick = ui
        .data(|data| data.get_temp::<i32>(year_id))
        .unwrap_or_else(|| i32::from(today.year()));
    let mut custom_start = ui
        .data(|data| data.get_temp::<String>(custom_start_id))
        .unwrap_or_else(|| today.saturating_sub(30.days()).strftime("%Y-%m-%d").to_string());
    let mut custom_end = ui
        .data(|data| data.get_temp::<String>(custom_end_id))
        .unwrap_or_else(|| today.strftime("%Y-%m-%d").to_string());

    if let Some(chosen) = widgets::chips(
        ui,
        &palette,
        &[
            (StatsMode::FourWeeks, &*gettext(locale, "Last 4 weeks")),
            (StatsMode::Year, &*gettext(locale, "Last 12 months")),
            (StatsMode::AllTime, &*gettext(locale, "All time")),
            (StatsMode::Month, &*gettext(locale, "Monthly Wrapped")),
            (StatsMode::CalendarYear, &*gettext(locale, "Yearly Wrapped")),
            (StatsMode::Custom, &*gettext(locale, "Custom period")),
        ],
        mode,
    ) {
        mode = chosen;
        ui.data_mut(|data| data.insert_temp(mode_id, mode));
    }

    let mut custom_invalid = false;
    let range = match mode {
        StatsMode::FourWeeks => StatsRange::FourWeeks,
        StatsMode::Year => StatsRange::Year,
        StatsMode::AllTime => StatsRange::AllTime,
        StatsMode::Month => {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let idx = avail_months
                    .iter()
                    .position(|&m| m == month_pick)
                    .unwrap_or(0);
                let has_older = idx + 1 < avail_months.len();
                let has_newer = idx > 0;
                ui.add_enabled_ui(has_older, |ui| {
                    if step_button(ui, &palette, Icon::ChevronLeft, &gettext(locale, "Earlier"))
                    {
                        month_pick = avail_months[idx + 1];
                        ui.data_mut(|d| d.insert_temp(month_id, month_pick));
                    }
                });
                theme::text(
                    ui,
                    month_name(locale, month_pick.0, month_pick.1),
                    theme::semibold(15.0),
                    palette.text,
                );
                ui.add_enabled_ui(has_newer, |ui| {
                    if step_button(ui, &palette, Icon::ChevronRight, &gettext(locale, "Later"))
                    {
                        month_pick = avail_months[idx - 1];
                        ui.data_mut(|d| d.insert_temp(month_id, month_pick));
                    }
                });
            });
            StatsRange::Month {
                year: month_pick.0,
                month: month_pick.1,
            }
        }
        StatsMode::CalendarYear => {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let idx = avail_years
                    .iter()
                    .position(|&y| y == year_pick)
                    .unwrap_or(0);
                let has_older = idx + 1 < avail_years.len();
                let has_newer = idx > 0;
                ui.add_enabled_ui(has_older, |ui| {
                    if step_button(ui, &palette, Icon::ChevronLeft, &gettext(locale, "Earlier"))
                    {
                        year_pick = avail_years[idx + 1];
                        ui.data_mut(|d| d.insert_temp(year_id, year_pick));
                    }
                });
                theme::text(
                    ui,
                    format!("{year_pick}"),
                    theme::semibold(15.0),
                    palette.text,
                );
                ui.add_enabled_ui(has_newer, |ui| {
                    if step_button(ui, &palette, Icon::ChevronRight, &gettext(locale, "Later"))
                    {
                        year_pick = avail_years[idx - 1];
                        ui.data_mut(|d| d.insert_temp(year_id, year_pick));
                    }
                });
            });
            StatsRange::CalendarYear(year_pick)
        }
        StatsMode::Custom => {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                theme::text(ui, gettext(locale, "From"), theme::regular(13.0), palette.secondary);
                ui.add(
                    egui::TextEdit::singleline(&mut custom_start)
                        .desired_width(130.0)
                        .hint_text(gettext(locale, "YYYY-MM-DD")),
                );
                theme::text(ui, gettext(locale, "To"), theme::regular(13.0), palette.secondary);
                ui.add(
                    egui::TextEdit::singleline(&mut custom_end)
                        .desired_width(130.0)
                        .hint_text(gettext(locale, "YYYY-MM-DD")),
                );
            });
            ui.data_mut(|d| {
                d.insert_temp(custom_start_id, custom_start.clone());
                d.insert_temp(custom_end_id, custom_end.clone());
            });
            match (
                custom_start.trim().parse::<jiff::civil::Date>(),
                custom_end.trim().parse::<jiff::civil::Date>(),
            ) {
                (Ok(s), Ok(e)) => StatsRange::Custom { start: s, end: e },
                _ => {
                    custom_invalid = true;
                    StatsRange::Custom {
                        start: today.saturating_sub(30.days()),
                        end: today,
                    }
                }
            }
        }
    };
    if custom_invalid {
        ui.add_space(6.0);
        theme::text(
            ui,
            gettext(locale, "Enter valid YYYY-MM-DD dates."),
            theme::regular(12.5),
            palette.warning,
        );
    }
    ui.add_space(16.0);

    let summary = summary(app, ui, &range);
    if summary.plays == 0 {
        widgets::empty_state(
            ui,
            &palette,
            Icon::TrendingUp,
            &gettext(locale, "No listening yet"),
            &gettext(
                locale,
                "A song counts once you have listened to 30 seconds of it here.",
            ),
        );
        return;
    }

    let period_title = match &range {
        StatsRange::FourWeeks => gettext(locale, "Last 4 weeks").into_owned(),
        StatsRange::Year => gettext(locale, "Last 12 months").into_owned(),
        StatsRange::AllTime => gettext(locale, "All time").into_owned(),
        StatsRange::Month { year, month } => month_name(locale, *year, *month),
        StatsRange::CalendarYear(year) => format!("{year}"),
        StatsRange::Custom { start, end } => format!(
            "{} – {}",
            crate::util::format_date(locale, &start.to_string()),
            crate::util::format_date(locale, &end.to_string())
        ),
    };
    // The picture of these figures, across from the page's title.
    let corner = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), title.rect.y_range());
    let mut corner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(corner)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    corner.scope(|ui| {
        if theme::soft_button(
            ui,
            &palette,
            Some(Icon::ExternalLink),
            &gettext(locale, "Save as an image…"),
            false,
        )
        .clicked()
        {
            let cover_path = summary
                .songs
                .first()
                .filter(|s| !s.image.is_empty())
                .and_then(|s| app.backend.art().cached_file(&s.image));
            let listener_name = app
                .user
                .as_ref()
                .and_then(|u| u.display_name.clone())
                .unwrap_or_default();
            app.actions.push(Action::ExportWrappedPng(WrappedExport {
                period_title: period_title.clone(),
                listener_name,
                summary: Summary::clone(&summary),
                palette,
                labels: WrappedLabels {
                    brand: "SPOTILITE WRAPPED".to_string(),
                    minutes_label: gettext(locale, "MINUTES").into_owned(),
                    plays_label: gettext(locale, "PLAYS").into_owned(),
                    artists_label: gettext(locale, "ARTISTS").into_owned(),
                    days_label: gettext(locale, "ACTIVE DAYS").into_owned(),
                    top_artists_heading: gettext(locale, "TOP ARTISTS").into_owned(),
                    top_songs_heading: gettext(locale, "TOP SONGS").into_owned(),
                    row_plays: gettext(locale, "{count} plays").into_owned(),
                },
                cover_path,
            }));
        }
        ui.add_space(8.0);
        let export = gettext(locale, "Export as CSV…");
        // Beside the page's title only the icon fits in a narrow window.
        let button = if ui.max_rect().width() < 620.0 {
            theme::icon_button(ui, Icon::ExternalLink, 18.0, palette.secondary, palette.text, &export)
        } else {
            theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &export, false)
                .on_hover_text(gettext(
                    locale,
                    "Every song played here, with its date, for a spreadsheet.",
                ))
        };
        if button.clicked() {
            app.actions.push(Action::ExportPlays);
        }
    });

    let lists = [
        (
            Kind::Artist,
            gettext(locale, "Top artists"),
            &summary.artists,
        ),
        (Kind::Song, gettext(locale, "Top songs"), &summary.songs),
        (Kind::Album, gettext(locale, "Top albums"), &summary.albums),
    ];
    let wide = ui.available_width() > 760.0;

    // The three favourites, on their covers' colours.
    let first = lists
        .iter()
        .filter_map(|(kind, _, rows)| Some((*kind, rows.first()?)));
    if wide {
        ui.columns(3, |columns| {
            for (column, (kind, item)) in columns.iter_mut().zip(first) {
                favourite(app, column, kind, item);
            }
        });
    } else {
        for (kind, item) in first {
            favourite(app, ui, kind, item);
            ui.add_space(10.0);
        }
    }
    ui.add_space(20.0);

    let hours = summary.listened_ms / 3_600_000;
    let minutes = summary.listened_ms / 60_000 % 60;
    let time = if hours > 0 {
        format!("{hours} h {minutes:02}")
    } else {
        format!("{minutes} min")
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(36.0, 14.0);
        figure(ui, &palette, &time, &gettext(locale, "Listened"));
        figure(
            ui,
            &palette,
            &summary.plays.to_string(),
            &gettext(locale, "Plays"),
        );
        figure(
            ui,
            &palette,
            &summary.artist_count.to_string(),
            &gettext(locale, "Artists"),
        );
        figure(
            ui,
            &palette,
            &summary.active_days.to_string(),
            &gettext(locale, "Active days"),
        );
        figure(
            ui,
            &palette,
            &summary.unique_tracks.to_string(),
            &gettext(locale, "Unique tracks"),
        );
        figure(
            ui,
            &palette,
            &summary.streak.to_string(),
            &gettext(locale, "Days in a row, at best"),
        );
        figure(
            ui,
            &palette,
            &per_day(summary.plays, summary.active_days).to_string(),
            &gettext(locale, "Plays per active day"),
        );
    });
    if let Some(earlier) = &summary.earlier {
        ui.add_space(12.0);
        comparison(ui, &palette, locale, &summary, earlier);
    }
    ui.add_space(20.0);

    let title = if summary.bar_months {
        gettext(locale, "Plays per month")
    } else {
        gettext(locale, "Plays per day")
    };
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(10.0);
    let tint = app.now_playing_tint();
    let day = |index: usize| {
        let step = index as i64;
        if summary.bar_months {
            summary.start.saturating_add(step.months()).strftime("%m/%Y").to_string()
        } else {
            summary.start.saturating_add(step.days()).strftime("%d/%m").to_string()
        }
    };
    bars(ui, &palette, locale, tint, "plays", 120.0, &summary.bars, &day);
    ui.add_space(24.0);

    let habits = |ui: &mut egui::Ui, hours: bool| {
        let title = if hours {
            gettext(locale, "By time of day")
        } else {
            gettext(locale, "By day of the week")
        };
        theme::text(ui, title, theme::bold(18.0), palette.text);
        ui.add_space(10.0);
        if hours {
            let hour = |index: usize| format!("{index} h");
            bars(ui, &palette, locale, tint, "hours", 72.0, &summary.hours, &hour);
        } else {
            let weekday = |index: usize| gettext(locale, WEEKDAYS[index]).into_owned();
            bars(ui, &palette, locale, tint, "weekdays", 72.0, &summary.weekdays, &weekday);
        }
    };
    if wide {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 32.0;
            ui.columns(2, |columns| {
                habits(&mut columns[0], true);
                habits(&mut columns[1], false);
            });
        });
    } else {
        habits(ui, true);
        ui.add_space(18.0);
        habits(ui, false);
    }
    ui.add_space(26.0);

    if wide {
        ui.columns(3, |columns| {
            for (column, (kind, title, rows)) in columns.iter_mut().zip(&lists) {
                ranking(app, column, *kind, title, rows);
            }
        });
    } else {
        for (kind, title, rows) in &lists {
            ranking(app, ui, *kind, title, rows);
            ui.add_space(18.0);
        }
    }
    ui.add_space(24.0);
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `plays` shared over `days`, to the nearest whole one.
fn per_day(plays: usize, days: usize) -> usize {
    (plays + days / 2) / days.max(1)
}

fn step_button(ui: &mut egui::Ui, palette: &Palette, icon: Icon, tip: &str) -> bool {
    theme::icon_button(ui, icon, 18.0, palette.secondary, palette.text, tip).clicked()
}

fn month_name(locale: crate::i18n::Locale, year: i32, month: i8) -> String {
    crate::util::format_date(locale, &format!("{year:04}-{month:02}"))
}

/// The months and years with plays, newest first, read again only when the
/// log grows.
fn calendar(app: &mut App, ui: &egui::Ui, now: &jiff::Zoned) -> (Vec<(i32, i8)>, Vec<i32>) {
    let path = app.dirs.stats_file();
    let key = (std::fs::metadata(&path).map_or(0, |meta| meta.len()), now.date());
    let id = egui::Id::unique("stats-calendar");
    type Kept = ((u64, jiff::civil::Date), (Vec<(i32, i8)>, Vec<i32>));
    if let Some((for_key, found)) = ui.data(|data| data.get_temp::<Kept>(id))
        && for_key == key
    {
        return found;
    }
    let found = crate::stats::available_months_and_years(
        &app.logged_plays(),
        now,
    );
    ui.data_mut(|data| data.insert_temp::<Kept>(id, (key, found.clone())));
    found
}

/// The summary for `range`, worked out again only when the log grows or
/// the range changes, and kept with the page rather than the app.
fn summary(app: &mut App, ui: &egui::Ui, range: &StatsRange) -> Arc<Summary> {
    let path = app.dirs.stats_file();
    let length = || std::fs::metadata(&path).map_or(0, |meta| meta.len());
    let id = egui::Id::unique("stats-summary");
    if let Some((for_range, for_length, summary)) =
        ui.data(|data| data.get_temp::<(StatsRange, u64, Arc<Summary>)>(id))
        && &for_range == range
        && for_length == length()
    {
        return summary;
    }
    let now = jiff::Zoned::now();
    let plays = app.logged_plays();
    let earlier = crate::stats::earlier(&plays, range, &now);
    let summary = Arc::new(Summary {
        earlier,
        ..crate::stats::summarize_range(&plays, range, now)
    });
    ui.data_mut(|data| data.insert_temp(id, (range.clone(), length(), Arc::clone(&summary))));
    summary
}

fn plays_text(locale: crate::i18n::Locale, count: usize) -> String {
    let text = if count == 1 {
        "{count} play"
    } else {
        "{count} plays"
    };
    gettext(locale, text).replace("{count}", &count.to_string())
}

/// How the figures differ from the period before, or why they cannot be
/// compared yet.
fn comparison(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    summary: &Summary,
    earlier: &crate::stats::Earlier,
) {
    let date = |day: jiff::civil::Date| crate::util::format_date(locale, &day.to_string());
    let text = if let Some(since) = earlier.since {
        // Translators: {date} is the day of the first song kept on this computer.
        gettext(
            locale,
            "The history on this computer begins on {date}, too late to compare with the period before.",
        )
        .replace("{date}", &date(since))
    } else {
        let sign = |more: bool| if more { "+" } else { "\u{2212}" };
        let plays = format!(
            "{}{}",
            sign(summary.plays >= earlier.plays),
            summary.plays.abs_diff(earlier.plays)
        );
        let time = format!(
            "{}{}",
            sign(summary.listened_ms >= earlier.listened_ms),
            crate::util::format_total_ms(
                locale,
                summary.listened_ms.abs_diff(earlier.listened_ms)
            )
        );
        // Translators: {plays} and {time} are differences with their sign, such as +12 and −1 hr 5 min.
        let change = gettext(
            locale,
            "Compared with {start} – {end}: {plays} plays, {time} of listening.",
        )
        .replace("{start}", &date(earlier.start))
        .replace("{end}", &date(earlier.end))
        .replace("{plays}", &plays)
        .replace("{time}", &time);
        let artists = gettext(locale, "Artists played here for the first time: {count}")
            .replace("{count}", &earlier.new_artists.to_string());
        if earlier.new_artists == 0 {
            change
        } else {
            format!("{change}\n{artists}")
        }
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(13.5))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

/// A big number over its label.
fn figure(ui: &mut egui::Ui, palette: &Palette, value: &str, label: &str) {
    // One block, which a full row sends to the next: a nested layout would
    // widen the page instead.
    let painter = ui.painter();
    let value_text = painter.layout_no_wrap(value.to_string(), theme::bold(28.0), palette.text);
    let label_text =
        painter.layout_no_wrap(label.to_string(), theme::regular(13.0), palette.secondary);
    let size = vec2(
        value_text.size().x.max(label_text.size().x),
        value_text.size().y + 2.0 + label_text.size().y,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{value} {label}"))
    });
    let below = rect.left_top() + vec2(0.0, value_text.size().y + 2.0);
    ui.painter().galley(rect.min, value_text, palette.text);
    ui.painter().galley(below, label_text, palette.secondary);
}

/// The page a click opens: the artist, the album, or the song's album.
fn page(kind: Kind, item: &Ranked) -> Option<Page> {
    let id = (!item.id.is_empty()).then(|| item.id.clone())?;
    Some(match kind {
        Kind::Artist => Page::Artist(id),
        Kind::Song | Kind::Album => Page::Album(id),
    })
}

/// An artist's photo once it has arrived, and the cover until then.
fn picture(app: &mut App, kind: Kind, item: &Ranked) -> Option<String> {
    let photo = (kind == Kind::Artist)
        .then(|| app.artist_photo(&item.id))
        .flatten();
    photo.or_else(|| (!item.image.is_empty()).then(|| item.image.clone()))
}

/// The area of a card or row: a hand over it and a click when it opens
/// something, and its name for screen readers.
fn open_area(app: &mut App, ui: &mut egui::Ui, height: f32, kind: Kind, item: &Ranked) -> Rect {
    let page = page(kind, item);
    let sense = if page.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
    if let Some(page) = page {
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, item.name.as_str())
        });
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                egui::Stroke::new(2.0, app.palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.actions.push(Action::Open(page));
        }
    }
    rect
}

/// The play button at the right of a card or row under the pointer.
fn play_button(app: &mut App, ui: &mut egui::Ui, rect: Rect, size: f32, kind: Kind, uri: &str) {
    let palette = app.palette;
    let area = Rect::from_center_size(
        pos2(rect.right() - size / 2.0 - 10.0, rect.center().y),
        Vec2::splat(size),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    if theme::circle_button(
        &mut child,
        Icon::PlayFilled,
        size,
        palette.accent,
        palette.accent_hover,
        palette.on_accent,
        &gettext(app.locale, "Play"),
    )
    .clicked()
    {
        app.actions.push(match kind {
            Kind::Song => Action::PlayUris {
                uris: vec![uri.to_string()],
                index: 0,
            },
            Kind::Artist | Kind::Album => Action::PlayContext {
                uri: uri.to_string(),
                offset_uri: None,
                offset_index: None,
            },
        });
    }
}

/// Lines of text, each cut short to fit, centred in `rect`.
fn lines(ui: &mut egui::Ui, rect: Rect, lines: &[(&str, egui::FontId, Color32)]) {
    let gap = 2.0;
    let galleys: Vec<_> = lines
        .iter()
        .filter(|(text, ..)| !text.is_empty())
        .map(|(text, font, color)| {
            let rich = egui::RichText::new(*text).font(font.clone()).color(*color);
            egui::WidgetText::from(rich).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                rect.width(),
                font.clone(),
            )
        })
        .collect();
    let height: f32 = galleys.iter().map(|galley| galley.size().y + gap).sum::<f32>() - gap;
    let mut y = rect.center().y - height / 2.0;
    for galley in galleys {
        let tall = galley.size().y;
        ui.painter()
            .galley(pos2(rect.left(), y), galley, Color32::PLACEHOLDER);
        y += tall + gap;
    }
}

/// The most played artist, song or album, on a card in its cover's colour.
fn favourite(app: &mut App, ui: &mut egui::Ui, kind: Kind, item: &Ranked) {
    const HEIGHT: f32 = 136.0;
    const COVER: f32 = 104.0;
    let palette = app.palette;
    let rect = open_area(app, ui, HEIGHT, kind, item);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let image = picture(app, kind, item);
    let tint = app.tint_for(image.as_deref()).unwrap_or(palette.surface);
    let hovered = ui.rect_contains_pointer(rect);
    let left = super::blend(tint, palette.text, if hovered { 0.12 } else { 0.05 });
    let right = super::blend(palette.surface, tint, 0.35);
    // Two halves, so the gradient keeps round corners.
    let radius = 12;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), left);
    let mut mesh = egui::Mesh::default();
    let inner = Rect::from_min_max(
        pos2(rect.left() + 40.0, rect.top()),
        pos2(rect.right() - 2.0 * f32::from(radius), rect.bottom()),
    );
    for (x, color) in [(inner.left(), left), (inner.right(), right)] {
        mesh.colored_vertex(pos2(x, inner.top()), color);
        mesh.colored_vertex(pos2(x, inner.bottom()), color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(mesh);
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(inner.right(), rect.top()), rect.max),
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: radius,
            se: radius,
        },
        right,
    );

    let cover = Rect::from_min_size(rect.min + Vec2::splat(16.0), Vec2::splat(COVER));
    let round = kind == Kind::Artist;
    widgets::paint_cover(
        ui,
        &palette,
        image.as_deref(),
        cover,
        if round { COVER / 2.0 } else { 8.0 },
        if round { Icon::User } else { Icon::Music },
        Some(app.backend.art()),
    );
    let plays = plays_text(app.locale, item.plays);
    let title = match kind {
        Kind::Artist => gettext(app.locale, "Your top artist"),
        Kind::Song => gettext(app.locale, "Your top song"),
        Kind::Album => gettext(app.locale, "Your top album"),
    };
    let button = hovered && !item.uri.is_empty();
    let text = Rect::from_min_max(
        pos2(cover.right() + 16.0, rect.top()),
        pos2(rect.right() - if button { 64.0 } else { 14.0 }, rect.bottom()),
    );
    lines(
        ui,
        text,
        &[
            (&title, theme::medium(12.5), palette.secondary),
            (&item.name, theme::bold(21.0), palette.text),
            (&item.by, theme::regular(13.5), palette.text),
            (&plays, theme::regular(13.0), palette.secondary),
        ],
    );
    if button {
        play_button(app, ui, rect, 44.0, kind, &item.uri);
    }
}

/// A bar per count, in the cover's colour when one plays. The bars slide to
/// their new height when the period changes, and tell their `label` and plays
/// under the pointer. `key` tells the page's charts apart.
#[allow(clippy::too_many_arguments)]
fn bars(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    tint: Option<Color32>,
    key: &str,
    height: f32,
    counts: &[usize],
    label: &dyn Fn(usize) -> String,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let most = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
    let gap = 4.0;
    let width = ((rect.width() - gap * (counts.len() as f32 - 1.0)) / counts.len() as f32).max(1.0);
    let colour = tint.map_or(palette.accent, |tint| {
        super::blend(tint, palette.text, 0.35)
    });
    // Zero when the listener asked for less motion.
    let slide = ui.style().animation_time * 3.0;
    for (index, &count) in counts.iter().enumerate() {
        let left = rect.left() + index as f32 * (width + gap);
        let column = Rect::from_min_size(pos2(left, rect.top()), vec2(width, height));
        let id = egui::Id::unique(("stats-bar", key, index));
        let share = ui
            .ctx()
            .animate_value_with_time(id, count as f32 / most, slide);
        let tall = (share * height).max(if count > 0 { 3.0 } else { 1.0 });
        let bar = Rect::from_min_max(pos2(left, rect.bottom() - tall), column.max);
        let response = ui.interact(column, id.with("hover"), Sense::hover());
        let fill = if response.hovered() {
            ui.painter().rect_filled(
                column,
                CornerRadius::same(4),
                palette.surface.gamma_multiply(0.6),
            );
            super::blend(colour, palette.text, 0.25)
        } else if count > 0 {
            colour
        } else {
            palette.outline
        };
        ui.painter().rect_filled(bar, CornerRadius::same(4), fill);
        response.on_hover_ui(|ui| {
            ui.label(format!("{} \u{2022} {}", label(index), plays_text(locale, count)));
        });
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        theme::text(ui, label(0), theme::regular(12.0), palette.dim);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::text(
                ui,
                label(counts.len().saturating_sub(1)),
                theme::regular(12.0),
                palette.dim,
            );
        });
    });
}

/// The top ten with their pictures. A row opens its page, and plays from the
/// button under the pointer.
fn ranking(app: &mut App, ui: &mut egui::Ui, kind: Kind, title: &str, rows: &[Ranked]) {
    const HEIGHT: f32 = 56.0;
    const COVER: f32 = 42.0;
    let palette = app.palette;
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let most = rows.first().map_or(1, |row| row.plays.max(1)) as f32;
    for (rank, item) in rows.iter().enumerate() {
        let rect = open_area(app, ui, HEIGHT, kind, item);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), palette.surface_hover);
        }
        ui.painter().text(
            pos2(rect.left() + 18.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            rank + 1,
            theme::bold(15.0),
            if rank < 3 {
                palette.accent
            } else {
                palette.dim
            },
        );
        let image = picture(app, kind, item);
        let cover = Rect::from_center_size(
            pos2(rect.left() + 36.0 + COVER / 2.0, rect.center().y),
            Vec2::splat(COVER),
        );
        let round = kind == Kind::Artist;
        widgets::paint_cover(
            ui,
            &palette,
            image.as_deref(),
            cover,
            if round { COVER / 2.0 } else { 5.0 },
            if round { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let button = hovered && !item.uri.is_empty();
        let text = Rect::from_min_max(
            pos2(cover.right() + 12.0, rect.top()),
            pos2(
                rect.right() - if button { 52.0 } else { 10.0 },
                rect.bottom() - 5.0,
            ),
        );
        let plays =
            plays_text(app.locale, item.plays);
        let line = if item.by.is_empty() {
            plays
        } else {
            format!("{plays} \u{2022} {}", item.by)
        };
        lines(
            ui,
            text,
            &[
                (&item.name, theme::semibold(14.0), palette.text),
                (&line, theme::regular(12.5), palette.secondary),
            ],
        );
        // How it compares with the first.
        let track = Rect::from_min_max(
            pos2(text.left(), rect.bottom() - 6.0),
            pos2(rect.right() - 52.0, rect.bottom() - 4.0),
        );
        if track.width() > 0.0 {
            let share = vec2(track.width() * item.plays as f32 / most, track.height());
            ui.painter().rect_filled(
                Rect::from_min_size(track.min, share),
                CornerRadius::same(1),
                palette.accent.gamma_multiply(0.55),
            );
        }
        if button {
            play_button(app, ui, rect, 34.0, kind, &item.uri);
        }
    }
}
