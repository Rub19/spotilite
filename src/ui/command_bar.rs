//! The Ctrl+K bar: type a name or a command, press Enter.
//!
//! It answers from what this computer already knows, so nothing waits for
//! Spotify; its last row hands the words to Spotify's search.

use std::time::{Duration, Instant};

use egui::{Key, Modifiers, Sense, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::lyrics::plain;
use crate::model::{Action, Dialog, OwnList, Page};
use crate::settings::ThemeChoice;
use crate::theme::{self, Icon};

use super::widgets;

/// The rows shown, the search row aside.
const MOST_ROWS: usize = 8;
const ROW_HEIGHT: f32 = 48.0;

type Known = Option<(String, Instant, crate::api::models::SearchResults)>;

/// How long the library's matches are kept: it may still be loading.
const KNOWN_FRESH: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct CommandBar {
    pub query: String,
    selected: usize,
    /// What the library holds for a query: going through thousands of songs
    /// with every frame would be felt.
    known: Known,
}

struct Entry {
    icon: Icon,
    image: Option<String>,
    title: String,
    detail: String,
    /// What Enter does.
    run: Action,
    /// The page Ctrl+Enter opens instead.
    page: Option<Page>,
}

impl Entry {
    fn command(icon: Icon, title: impl Into<String>, run: Action) -> Self {
        Self {
            icon,
            image: None,
            title: title.into(),
            detail: String::new(),
            run,
            page: None,
        }
    }
}

fn play(uri: String) -> Action {
    Action::PlayContext {
        uri,
        offset_uri: None,
        offset_index: None,
    }
}

/// The commands that make sense now, with their English name, which is
/// understood in every language.
fn commands(app: &App) -> Vec<(Entry, &'static str)> {
    let mut rows = Vec::new();
    let mut add = |icon, name: &'static str, run| {
        rows.push((Entry::command(icon, gettext(app.locale, name), run), name));
    };
    if let Some(now) = app.now_playing() {
        let now_uri = now.uri.clone();
        add(Icon::Play, "Play or pause", Action::TogglePlay);
        add(Icon::SkipForward, "Next", Action::Next);
        add(Icon::SkipBack, "Previous", Action::Previous);
        add(
            Icon::Expand,
            "Open the large player",
            Action::SetLyricsFullscreen(true),
        );
        if !now.is_episode {
            add(
                Icon::Heart,
                "Like or unlike the playing song",
                Action::ToggleSaved(now.uri),
            );
        }
        add(
            Icon::Moon,
            "Pause at the end of this song",
            Action::SetSleepTimer(Some(0)),
        );
        if app.sleep.is_some() {
            add(Icon::Moon, "Turn off timer", Action::SetSleepTimer(None));
        }
        if crate::util::open_spotify_url(&now_uri).is_some() {
            add(Icon::Copy, "Copy the playing song's link", Action::CopyLink(now_uri));
        }
        add(
            Icon::Copy,
            "Copy the playing song's title and artist",
            Action::CopyText(format!("{} \u{2013} {}", now.title, now.subtitle)),
        );
        if let Some(crate::api::models::PlayableItem::Track(track)) = app.now_playing_item() {
            add(
                Icon::Radio,
                "Go to song radio",
                Action::OpenSongRadio {
                    uri: track.uri.clone(),
                    track: Box::new(track),
                },
            );
        }
        if let Some(id) = now.artists.first().and_then(|artist| artist.id.clone()) {
            add(
                Icon::User,
                "Go to the playing artist",
                Action::Open(Page::Artist(id)),
            );
        }
        if let Some(id) = now.album_id {
            add(
                Icon::Disc,
                "Go to the playing album",
                Action::Open(Page::Album(id)),
            );
        }
        if app.ab_loop.is_some() {
            add(Icon::Repeat, "Clear A-B loop", Action::ClearAbLoop);
        }
        if !now.is_episode {
            add(
                Icon::Mic,
                if app.karaoke { "Leave karaoke" } else { "Karaoke" },
                Action::ToggleKaraoke,
            );
        }
        if super::lyrics_card::offered(app) {
            add(
                Icon::Sparkles,
                "Create a lyrics card",
                Action::ShowDialog(Dialog::LyricsCard),
            );
        }
    }
    add(Icon::Shuffle, "Toggle shuffle", Action::ToggleShuffle);
    add(Icon::Repeat, "Cycle repeat", Action::CycleRepeat);
    add(Icon::VolumeX, "Mute or unmute", Action::ToggleMute);
    // Their actions are toggles, which would hide what is already shown.
    if !app.show_lyrics_panel {
        add(Icon::Mic, "Show the lyrics", Action::ToggleLyricsPanel);
    } else if app.lyrics_fullscreen.is_some() {
        add(
            Icon::Mic,
            "Show the lyrics",
            Action::SetLyricsFullscreen(false),
        );
    }
    if !app.show_queue_panel {
        add(Icon::ListVideo, "Show the queue", Action::ToggleQueuePanel);
    }
    add(
        Icon::PictureInPicture,
        "Mini player",
        Action::ToggleMiniPlayer,
    );
    add(Icon::House, "Home", Action::Open(Page::Home));
    add(
        Icon::HeartFilled,
        "Liked Songs",
        Action::Open(Page::LikedSongs),
    );
    for (icon, list) in [
        (Icon::Sparkles, OwnList::Forgotten),
        (Icon::TrendingUp, OwnList::Week),
        (Icon::TrendingUp, OwnList::Month),
    ] {
        add(icon, list.name(), Action::ShowOwnList(list));
    }
    add(Icon::TrendingUp, "Statistics", Action::Open(Page::Stats));
    add(Icon::Settings, "Settings", Action::Open(Page::Settings));
    add(Icon::Sun, "Theme Studio", Action::OpenThemeStudio);
    if !app.show_friends_panel {
        add(Icon::Users, "Listening activity", Action::ToggleFriendsPanel);
    }
    add(Icon::Speaker, "Connect to a device", Action::PlayOnAnotherDevice);
    add(
        Icon::PanelLeft,
        if app.settings.minimal_mode {
            "Leave minimal mode"
        } else {
            "Minimal mode"
        },
        Action::ToggleMinimalMode,
    );
    add(
        Icon::Sparkles,
        "Surprise me: play something from my library",
        Action::PlaySomething,
    );
    add(
        Icon::Zap,
        if app.settings.eco_mode {
            "Leave eco mode"
        } else {
            "Eco mode"
        },
        Action::ToggleEcoMode,
    );
    add(
        Icon::Globe,
        if app.settings.lyrics_translate {
            "Stop translating the lyrics"
        } else {
            "Translate the lyrics"
        },
        Action::ToggleTranslation,
    );
    if app.studio_available() {
        add(Icon::AudioLines, "Sound studio", Action::ShowDialog(Dialog::Sound));
    }
    if app.audio_processing_available() {
        add(
            Icon::AudioLines,
            if app.settings.eq_on {
                "Turn off the equalizer"
            } else {
                "Turn on the equalizer"
            },
            Action::ToggleEq,
        );
        add(
            Icon::Headphones,
            if app.settings.mono {
                "Back to stereo sound"
            } else {
                "Mono sound, the same in both ears"
            },
            Action::ToggleMono,
        );
    }
    for (icon, name, theme) in [
        (Icon::Moon, "Use the dark theme", ThemeChoice::Dark),
        (Icon::Sun, "Use the light theme", ThemeChoice::Light),
        (Icon::Monitor, "Use the system's theme", ThemeChoice::System),
    ] {
        if app.settings.theme != theme || app.settings.custom_theme.is_some() {
            add(icon, name, Action::SetTheme(theme));
        }
    }
    if app.queue.get().is_some_and(|queue| !queue.queue.is_empty()) {
        add(
            Icon::ListPlus,
            "Save the queue as a playlist",
            Action::SaveQueueAsPlaylist,
        );
    }
    add(
        Icon::Info,
        "Keyboard shortcuts",
        Action::ShowDialog(Dialog::Shortcuts),
    );
    rows
}

/// "1:30" or "1:02:03" as a place in a song, in milliseconds.
fn moment(word: &str) -> Option<u32> {
    let parts: Vec<u32> = word
        .split(':')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let seconds = match parts[..] {
        [minutes, seconds] if seconds < 60 => minutes.checked_mul(60)?.checked_add(seconds)?,
        [hours, minutes, seconds] if minutes < 60 && seconds < 60 => hours
            .checked_mul(3600)?
            .checked_add(minutes * 60 + seconds)?,
        _ => return None,
    };
    seconds.checked_mul(1000)
}

/// "23:30", "23h30" or "23h" as a time on the clock.
fn clock(word: &str) -> Option<jiff::civil::Time> {
    let (hour, minute) = word.split_once([':', 'h'])?;
    let minute = if minute.is_empty() { "0" } else { minute };
    jiff::civil::Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

/// The minutes from `now` until the clock next shows `then`.
fn minutes_until(now: jiff::civil::Time, then: jiff::civil::Time) -> u32 {
    let minutes = |time: jiff::civil::Time| i32::from(time.hour()) * 60 + i32::from(time.minute());
    match (minutes(then) - minutes(now)).rem_euclid(24 * 60) {
        0 => 24 * 60,
        wait => wait as u32,
    }
}

/// Whether each of `typed` begins a word of `name`.
fn begins(typed: &[&str], name: &str) -> bool {
    let name = plain(name);
    !typed.is_empty()
        && typed
            .iter()
            .all(|typed| name.split_whitespace().any(|word| word.starts_with(typed)))
}

/// "1:30", "minuteur 23:30", "minuteur 3 titres" or "vitesse 1,25": a place
/// in the song, or a command's words with a value that is not a plain number
/// of minutes or percents.
fn with_value(app: &App, words: &[&str]) -> Option<Entry> {
    let locale = app.locale;
    if let [word] = words {
        let at = moment(word)?;
        let now = app.now_playing().filter(|now| at < now.duration_ms)?;
        return Some(Entry::command(
            Icon::Clock,
            // Translators: {time} is a place in the playing song, such as 1:30.
            gettext(locale, "Go to {time}")
                .replace("{time}", &crate::util::format_duration_ms(at.min(now.duration_ms))),
            Action::Seek(at),
        ));
    }
    let (values, names): (Vec<&str>, Vec<&str>) = words
        .iter()
        .copied()
        .partition(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    let [value] = values[..] else {
        return None;
    };
    let timer = gettext(locale, "Sleep timer");
    let timer_words = format!("{timer} sleep timer");
    if let Some(then) = clock(value)
        && begins(&names, &timer_words)
    {
        return Some(Entry::command(
            Icon::Moon,
            format!("{timer} : {}", then.strftime("%H:%M")),
            Action::SetSleepTimer(Some(minutes_until(jiff::Zoned::now().time(), then))),
        ));
    }
    let songs = gettext(locale, "Songs");
    if let Ok(count @ 1..=50) = value.parse::<u32>()
        && begins(&names, &format!("{timer_words} {songs} songs"))
        && !begins(&names, &timer_words)
        && app.now_playing().is_some()
    {
        let after = gettext(locale, "After {count} songs").replace("{count}", &count.to_string());
        return Some(Entry::command(
            Icon::Moon,
            format!("{timer} : {after}"),
            Action::SetSleepAfterSongs(count),
        ));
    }
    let speed = gettext(locale, "Playback speed");
    if let Ok(times) = value.trim_end_matches(['x', '×']).replace(',', ".").parse::<f32>()
        && (0.5..=2.0).contains(&times)
        && begins(&names, &format!("{speed} speed"))
        && super::player_bar::speed_works(app, app.now_playing().as_ref())
    {
        return Some(Entry::command(
            Icon::Zap,
            format!("{speed} : {}", super::player_bar::format_speed(times)),
            Action::SetPlaybackSpeed(times),
        ));
    }
    None
}

/// The equalizer's presets for "égaliseur" or "eq", then those the next
/// words begin.
fn eq_presets(app: &App, words: &[&str]) -> Vec<Entry> {
    let locale = app.locale;
    let equalizer = gettext(locale, "Equalizer");
    let Some((first, rest)) = words.split_first() else {
        return Vec::new();
    };
    if first.len() < 2
        || !app.audio_processing_available()
        || !begins(&[first], &format!("{equalizer} equalizer"))
    {
        return Vec::new();
    }
    let own = app.settings.eq_user_presets.iter().map(|preset| {
        let run = Action::ApplyUserEqPreset(preset.name.clone());
        (preset.name.clone(), String::new(), run)
    });
    let built_in = crate::eq::PRESETS.iter().enumerate().map(|(index, preset)| {
        let name = pgettext(locale, "equalizer", preset.name).into_owned();
        (name, preset.name.to_string(), Action::ApplyEqPreset(index))
    });
    own.chain(built_in)
        .filter(|(name, english, _)| rest.is_empty() || begins(rest, &format!("{name} {english}")))
        .map(|(name, _, run)| {
            Entry::command(Icon::AudioLines, format!("{equalizer} : {name}"), run)
        })
        // "eq" alone may also be the start of a playlist's name.
        .take(if rest.is_empty() { 3 } else { MOST_ROWS })
        .collect()
}

/// The studio's ready-made sounds for "son" or "studio", then those the next
/// words begin.
fn studio_presets(app: &App, words: &[&str]) -> Vec<Entry> {
    let locale = app.locale;
    let studio = gettext(locale, "Sound studio");
    let Some((first, rest)) = words.split_first() else {
        return Vec::new();
    };
    if first.len() < 3 || !app.studio_available() || !begins(&[first], &format!("{studio} sound studio")) {
        return Vec::new();
    }
    let mixes = crate::sound::MIXES.iter().map(|mix| {
        let mut sound = app.settings.sound;
        sound.mix(mix);
        (mix.name, Action::SetSound(sound))
    });
    let moods = crate::sound::MOODS
        .iter()
        .enumerate()
        .map(|(index, mood)| (mood.name, Action::ApplyMood(index)));
    mixes
        .chain(moods)
        .map(|(english, run)| (gettext(locale, english), english, run))
        .filter(|(name, english, _)| rest.is_empty() || begins(rest, &format!("{name} {english}")))
        .map(|(name, _, run)| Entry::command(Icon::AudioLines, format!("{studio} : {name}"), run))
        .take(if rest.is_empty() { 3 } else { MOST_ROWS })
        .collect()
}

/// "minuteur 30" or "volume 40": a command's words with a number.
fn with_number(app: &App, words: &[&str]) -> Option<Entry> {
    let number: u32 = words.iter().find_map(|word| word.parse().ok())?;
    let names: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| word.parse::<u32>().is_err())
        .collect();
    let means = |name: &str| begins(&names, name);
    let timer = gettext(app.locale, "Sleep timer");
    if (1..=720).contains(&number) && means(&format!("{timer} sleep timer minutes")) {
        let minutes = gettext(app.locale, "{minutes} minutes")
            .replace("{minutes}", &number.to_string());
        return Some(Entry::command(
            Icon::Moon,
            format!("{timer} : {minutes}"),
            Action::SetSleepTimer(Some(number)),
        ));
    }
    let volume = gettext(app.locale, "Volume (%)");
    if number <= 100
        && means(&format!("{volume} volume"))
        && app.now_playing().is_some_and(|now| now.can_set_volume)
    {
        return Some(Entry::command(
            Icon::Volume2,
            format!("{} : {number} %", volume.trim_end_matches(" (%)")),
            Action::SetVolume(number as u8),
        ));
    }
    None
}

/// How well a name answers: whole, from its start, from a word's start.
fn rank(name: &str, query: &str) -> u8 {
    let name = plain(name);
    if name == query {
        0
    } else if name.starts_with(query) {
        1
    } else if name.split_whitespace().any(|word| word.starts_with(query)) {
        2
    } else {
        3
    }
}

fn entries(
    app: &App,
    query: &str,
    cache: &mut Known,
) -> Vec<Entry> {
    let text = query.trim();
    let query = plain(text);
    let words: Vec<&str> = query.split_whitespace().collect();
    let locale = app.locale;
    if words.is_empty() {
        let recent = app
            .resolve_recent_playlists(5)
            .into_iter()
            .map(|(uri, name)| {
                let id = uri.rsplit(':').next().unwrap_or_default().to_string();
                Entry {
                    icon: Icon::ListMusic,
                    image: app
                        .known_playlist(&id)
                        .and_then(|playlist| pick_image(&playlist.images, 64))
                        .map(str::to_string),
                    title: name,
                    detail: gettext(locale, "Playlist").into_owned(),
                    run: play(uri),
                    page: Some(Page::Playlist(id)),
                }
            });
        return recent
            .chain(commands(app).into_iter().map(|(entry, _)| entry))
            .take(MOST_ROWS)
            .collect();
    }

    let mut rows: Vec<Entry> = commands(app)
        .into_iter()
        .filter(|(entry, english)| {
            begins(&words, &format!("{} {english}", entry.title))
        })
        .map(|(entry, _)| entry)
        .collect();
    if cache
        .as_ref()
        .is_none_or(|(asked, at, _)| *asked != query || at.elapsed() > KNOWN_FRESH)
    {
        *cache = Some((query.clone(), Instant::now(), app.local_matches(&query)));
    }
    let known = cache.as_ref().map(|(_, _, known)| known.clone()).unwrap_or_default();
    let image = |images: &[crate::api::models::Image]| pick_image(images, 64).map(str::to_string);
    for playlist in known.playlists.into_iter().flat_map(|page| page.items) {
        rows.push(Entry {
            icon: Icon::ListMusic,
            image: image(&playlist.images),
            title: playlist.name,
            detail: gettext(locale, "Playlist").into_owned(),
            run: play(format!("spotify:playlist:{}", playlist.id)),
            page: Some(Page::Playlist(playlist.id)),
        });
    }
    for artist in known.artists.into_iter().flat_map(|page| page.items) {
        let id = artist.id;
        rows.push(Entry {
            icon: Icon::User,
            image: image(&artist.images),
            title: artist.name,
            detail: gettext(locale, "Artist").into_owned(),
            run: play(format!("spotify:artist:{id}")),
            page: Some(Page::Artist(id)),
        });
    }
    for album in known.albums.into_iter().flat_map(|page| page.items) {
        let id = album.id;
        let names =
            crate::api::models::join_names(album.artists.iter().map(|artist| artist.name.as_str()));
        rows.push(Entry {
            icon: Icon::Disc,
            image: image(&album.images),
            title: album.name,
            detail: format!("{} \u{2022} {names}", gettext(locale, "Album")),
            run: play(format!("spotify:album:{id}")),
            page: Some(Page::Album(id)),
        });
    }
    for show in known.shows.into_iter().flat_map(|page| page.items) {
        rows.push(Entry {
            icon: Icon::Mic,
            image: image(&show.images),
            title: show.name,
            detail: gettext(locale, "Podcast").into_owned(),
            run: Action::Open(Page::Show(show.id.clone())),
            page: Some(Page::Show(show.id)),
        });
    }
    for track in known.tracks.into_iter().flat_map(|page| page.items) {
        let names = track.artist_names();
        let album = track.album.as_ref();
        rows.push(Entry {
            icon: Icon::Music,
            image: album.and_then(|album| image(&album.images)),
            title: track.name,
            detail: names,
            page: album.map(|album| Page::Album(album.id.clone())),
            run: Action::PlayUris {
                uris: vec![track.uri],
                index: 0,
            },
        });
    }
    rows.sort_by_key(|entry| rank(&entry.title, &query));
    // Turning the equalizer on or off stays above its presets.
    let place = usize::from(words.len() == 1 && !rows.is_empty());
    rows.splice(place..place, eq_presets(app, &words));
    rows.splice(place..place, studio_presets(app, &words));
    if let Some(entry) = with_value(app, &words).or_else(|| with_number(app, &words)) {
        rows.insert(0, entry);
    }
    rows.truncate(MOST_ROWS);
    rows.push(Entry::command(
        Icon::Search,
        // Translators: {query} is what was typed.
        gettext(locale, "Search Spotify for “{query}”").replace("{query}", text),
        Action::Search(text.to_string()),
    ));
    rows
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut bar = std::mem::take(&mut app.command_bar);
    let palette = app.palette;
    let locale = app.locale;
    // Taken before the field sees them: it would drop its focus on Enter.
    let (up, down, enter, open_page) = ctx.input_mut(|input| {
        (
            input.consume_key(Modifiers::NONE, Key::ArrowUp),
            input.consume_key(Modifiers::NONE, Key::ArrowDown),
            input.consume_key(Modifiers::NONE, Key::Enter),
            input.consume_key(Modifiers::COMMAND, Key::Enter),
        )
    });
    let mut open = true;
    let mut chosen = None;
    let response = fastframe_ui::Dialog::new("command-bar")
        .width(600.0)
        .padding(12.0)
        .margin_top((ctx.content_rect().height() * 0.16).min(150.0))
        .close_button(false)
        .entrance(fastframe_ui::DialogEntrance::Fade)
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let field = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        theme::icon(ui, Icon::Search, 20.0, palette.secondary);
                        widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::singleline(&mut bar.query)
                                .id(egui::Id::unique("command-bar-field"))
                                .hint_text(
                                    egui::RichText::new(gettext(
                                        locale,
                                        "Play a playlist, set a timer, open a page…",
                                    ))
                                    .color(palette.dim),
                                )
                                .font(theme::regular(17.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY),
                        )
                    })
                    .inner
                })
                .inner;
            if !field.has_focus() {
                field.request_focus();
            }
            if field.changed() {
                bar.selected = 0;
            }
            ui.add_space(4.0);
            let mut rows = entries(app, &bar.query, &mut bar.known);
            let last = rows.len().saturating_sub(1);
            if down {
                bar.selected = if bar.selected >= last { 0 } else { bar.selected + 1 };
            }
            if up {
                bar.selected = bar.selected.checked_sub(1).unwrap_or(last);
            }
            bar.selected = bar.selected.min(last);
            let moved = ui.input(|input| input.pointer.is_moving());
            let mut clicked = None;
            for (index, entry) in rows.iter().enumerate() {
                let response = row(ui, app, entry, index == bar.selected);
                if response.hovered() && moved {
                    bar.selected = index;
                }
                if response.clicked() {
                    clicked = Some((index, ui.input(|input| input.modifiers.command)));
                }
            }
            if enter || open_page {
                clicked = Some((bar.selected, open_page));
            }
            if let Some((index, page)) = clicked
                && index < rows.len()
            {
                let entry = rows.swap_remove(index);
                chosen = Some(match entry.page {
                    Some(target) if page => Action::Open(target),
                    _ => entry.run,
                });
            }
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                theme::text(
                    ui,
                    gettext(locale, "Enter to play, Ctrl+Enter to open the page"),
                    theme::regular(12.0),
                    palette.dim,
                );
            });
        });
    if let Some(surface) = &response.response {
        app.dialog_rect = Some(surface.rect);
    }
    app.command_bar = bar;
    if matches!(chosen, Some(Action::ShowDialog(Dialog::LyricsCard))) {
        // Its dialog takes this one's place.
        app.command_bar = CommandBar::default();
        super::lyrics_card::open(app);
        return;
    }
    if chosen.is_some() || response.closed || !open {
        app.actions.push(Action::CloseDialog);
    }
    match chosen {
        // The large player is left before another page is opened under it.
        Some(action @ (Action::Open(_) | Action::Search(_) | Action::ShowOwnList(_))) => {
            if app.lyrics_fullscreen.is_some() {
                app.actions.push(Action::SetLyricsFullscreen(false));
            }
            app.actions.push(action);
        }
        Some(action) => app.actions.push(action),
        None => {}
    }
}

fn row(ui: &mut egui::Ui, app: &App, entry: &Entry, selected: bool) -> egui::Response {
    let palette = app.palette;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, &entry.title)
    });
    if selected {
        ui.painter().rect_filled(rect, 8.0, palette.text.gamma_multiply(0.1));
    }
    let cover = egui::Rect::from_center_size(
        pos2(rect.left() + 28.0, rect.center().y),
        egui::Vec2::splat(36.0),
    );
    if let Some(image) = &entry.image {
        widgets::paint_cover(
            ui,
            &palette,
            Some(image),
            cover,
            5.0,
            entry.icon,
            Some(app.backend.art()),
        );
    } else {
        let color = if selected {
            palette.accent
        } else {
            palette.secondary
        };
        theme::paint_icon(ui, entry.icon, cover, 18.0, color);
    }
    let line = |text: &str, font, color, room: f32| {
        crate::bidi::layout(ui.painter(), text, font, color, room, 1, Some(crate::bidi::ELLIPSIS))
    };
    let detail = line(
        &entry.detail,
        theme::regular(12.5),
        palette.secondary,
        rect.width() * 0.36,
    );
    let left = rect.right() - 14.0 - detail.size().x;
    let center = rect.center().y;
    let place = |left: f32, right: f32, height: f32| {
        egui::Rect::from_min_max(
            pos2(left, center - height / 2.0),
            pos2(right, center + height / 2.0),
        )
    };
    let at = crate::bidi::galley_pos(place(left, rect.right() - 14.0, detail.size().y), &detail);
    ui.painter().galley(at, detail, palette.secondary);
    let title = line(
        &entry.title,
        theme::medium(14.5),
        palette.text,
        left - 14.0 - (rect.left() + 58.0),
    );
    let at = crate::bidi::galley_pos(
        place(rect.left() + 58.0, left - 14.0, title.size().y),
        &title,
    );
    ui.painter().galley(at, title, palette.text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_starts_like_the_query_comes_first() {
        let mut names = ["Overdrive", "Night drive", "Drive", "Drive home"];
        names.sort_by_key(|name| rank(name, "drive"));
        assert_eq!(names, ["Drive", "Drive home", "Night drive", "Overdrive"]);
        assert_eq!(rank("Été", &plain("ete")), 0);
    }

    #[test]
    fn places_in_a_song_and_times_on_the_clock_are_read() {
        assert_eq!(moment("1:30"), Some(90_000));
        assert_eq!(moment("1:02:03"), Some(3_723_000));
        for wrong in ["90", "1:60", "1:", ":30", "a:10", "1:2:3:4", "99999999:00"] {
            assert_eq!(moment(wrong), None, "{wrong}");
        }
        let at = |hour, minute| jiff::civil::time(hour, minute, 0, 0);
        assert_eq!(clock("23:30"), Some(at(23, 30)));
        assert_eq!(clock("23h30"), Some(at(23, 30)));
        assert_eq!(clock("7h"), Some(at(7, 0)));
        for wrong in ["24:00", "12:60", "30", "h30"] {
            assert_eq!(clock(wrong), None, "{wrong}");
        }
        assert_eq!(minutes_until(at(22, 0), at(23, 30)), 90);
        assert_eq!(minutes_until(at(23, 30), at(0, 15)), 45, "past midnight");
        assert_eq!(minutes_until(at(12, 0), at(12, 0)), 1440);
    }
}
