//! The Statistics page: listening time, plays and favourites, from the
//! plays made on this computer ([`crate::stats`]).

use egui::{Color32, CornerRadius, Frame, Margin, Rect, Sense, pos2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::stats::{Period, Summary};
use crate::theme::{self, Icon, Palette};

use super::widgets;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(12.0);
    theme::text(ui, gettext(locale, "Statistics"), theme::bold(30.0), palette.text);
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

    let period_id = egui::Id::unique("stats-period");
    let mut period = ui.data(|data| data.get_temp::<Period>(period_id)).unwrap_or_default();
    if let Some(chosen) = widgets::chips(
        ui,
        &palette,
        &[
            (Period::FourWeeks, &*gettext(locale, "Last 4 weeks")),
            (Period::Year, &*gettext(locale, "Last 12 months")),
            (Period::AllTime, &*gettext(locale, "All time")),
        ],
        period,
    ) {
        period = chosen;
        ui.data_mut(|data| data.insert_temp(period_id, period));
    }
    ui.add_space(18.0);

    let summary = summary(app, ui, period);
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

    let hours = summary.listened_ms / 3_600_000;
    let minutes = summary.listened_ms / 60_000 % 60;
    let time = if hours > 0 {
        format!("{hours} h {minutes:02}")
    } else {
        format!("{minutes} min")
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let width = ((ui.available_width() - 24.0) / 3.0).max(120.0);
        figure(ui, &palette, width, &time, &gettext(locale, "Listened"));
        figure(ui, &palette, width, &summary.plays.to_string(), &gettext(locale, "Plays"));
        figure(
            ui,
            &palette,
            width,
            &summary.artist_count.to_string(),
            &gettext(locale, "Artists"),
        );
    });
    ui.add_space(22.0);

    let title = match period {
        Period::FourWeeks => gettext(locale, "Plays per day"),
        _ => gettext(locale, "Plays per month"),
    };
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(10.0);
    bars(ui, &palette, app.now_playing_tint(), &summary.bars);
    ui.add_space(26.0);

    let artists: Vec<(String, String, usize)> = summary
        .artists
        .iter()
        .map(|(name, plays)| (name.clone(), String::new(), *plays))
        .collect();
    let songs: Vec<(String, String, usize)> = summary
        .songs
        .iter()
        .map(|(_, title, by, plays)| (title.clone(), by.clone(), *plays))
        .collect();
    let wide = ui.available_width() > 720.0;
    let lists = [
        (gettext(locale, "Top artists"), artists),
        (gettext(locale, "Top songs"), songs),
        (gettext(locale, "Top albums"), summary.albums.clone()),
    ];
    if wide {
        ui.columns(3, |columns| {
            for (column, (title, rows)) in columns.iter_mut().zip(&lists) {
                ranking(column, &palette, locale, title, rows);
            }
        });
    } else {
        for (title, rows) in &lists {
            ranking(ui, &palette, locale, title, rows);
            ui.add_space(18.0);
        }
    }
}

/// The summary for `period`, worked out again only when the log grows or
/// the period changes, and kept with the page rather than the app.
fn summary(app: &App, ui: &egui::Ui, period: Period) -> Summary {
    let path = app.dirs.stats_file();
    let length = std::fs::metadata(&path).map_or(0, |meta| meta.len());
    let id = egui::Id::unique("stats-summary");
    if let Some((for_period, for_length, summary)) =
        ui.data(|data| data.get_temp::<(Period, u64, Summary)>(id))
        && for_period == period
        && for_length == length
    {
        return summary;
    }
    let now = jiff::Zoned::now();
    let summary = crate::stats::summarize(&crate::stats::load(&path), period, now);
    ui.data_mut(|data| data.insert_temp(id, (period, length, summary.clone())));
    summary
}

/// A big number over its label, on a card.
fn figure(ui: &mut egui::Ui, palette: &Palette, width: f32, value: &str, label: &str) {
    Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                theme::text(ui, value, theme::bold(28.0), palette.text);
                theme::text(ui, label, theme::regular(13.0), palette.secondary);
            });
        });
}

/// A bar per day or month, in the cover's colour when one plays.
fn bars(ui: &mut egui::Ui, palette: &Palette, tint: Option<Color32>, counts: &[usize]) {
    let height = 110.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let most = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
    let gap = 4.0;
    let width = ((rect.width() - gap * (counts.len() as f32 - 1.0)) / counts.len() as f32).max(1.0);
    let colour = tint.map_or(palette.accent, |tint| super::blend(tint, palette.text, 0.35));
    let painter = ui.painter();
    for (index, &count) in counts.iter().enumerate() {
        let left = rect.left() + index as f32 * (width + gap);
        let tall = (count as f32 / most * height).max(if count > 0 { 3.0 } else { 1.0 });
        let bar = Rect::from_min_max(pos2(left, rect.bottom() - tall), pos2(left + width, rect.bottom()));
        let fill = if count > 0 { colour } else { palette.outline };
        painter.rect_filled(bar, CornerRadius::same(3), fill);
    }
}

/// A numbered top ten: name, who by, and its plays.
fn ranking(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    title: &str,
    rows: &[(String, String, usize)],
) {
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(8.0);
    for (rank, (name, by, plays)) in rows.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            theme::text(
                ui,
                format!("{}", rank + 1),
                theme::bold(15.0),
                if rank < 3 { palette.accent } else { palette.dim },
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(egui::RichText::new(name).font(theme::semibold(14.0)).color(palette.text)).truncate());
                let count = gettext(locale, "{count} plays").replace("{count}", &plays.to_string());
                let line = if by.is_empty() { count } else { format!("{by} \u{2022} {count}") };
                ui.add(egui::Label::new(egui::RichText::new(line).font(theme::regular(12.5)).color(palette.secondary)).truncate());
            });
        });
        ui.add_space(6.0);
    }
}
