//! Listening statistics.
//!
//! The play history ([`crate::history`]) keeps the last few hundred plays
//! with everything about each song. Statistics need years of plays, so each
//! play is also appended as one short line to `plays.tsv`: when, how long,
//! the song, its artists and its album. The file stays on this computer, and
//! is read only while the Statistics page is open.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use crate::api::models::{PlayHistory, Track};

/// One line of the log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Play {
    pub at: jiff::Timestamp,
    pub duration_ms: u32,
    pub uri: String,
    pub title: String,
    pub artists: String,
    pub album: String,
    /// What the page opens and shows. Lines written before these were kept
    /// have none, and take them from the history when it knows the song.
    pub album_id: String,
    pub image: String,
    /// Each artist's id, empty when unknown, and name.
    pub credits: Vec<(String, String)>,
}

/// Between artists, and between an artist's id and name.
const ARTIST: char = '\u{1e}';
const NAME: char = '\u{1f}';

fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r', ARTIST, NAME], " ")
}

impl Play {
    fn new(track: &Track, at: jiff::Timestamp) -> Self {
        let credits: Vec<_> = track
            .artists
            .iter()
            .map(|artist| (clean(artist.id.as_deref().unwrap_or_default()), clean(&artist.name)))
            .collect();
        let album = track.album.as_ref();
        Self {
            at,
            duration_ms: track.duration_ms,
            uri: clean(&track.uri),
            title: clean(&track.name),
            artists: credits
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            album: album.map(|album| clean(&album.name)).unwrap_or_default(),
            album_id: album.map(|album| clean(&album.id)).unwrap_or_default(),
            image: track.image(300).map(clean).unwrap_or_default(),
            credits,
        }
    }

    /// Each artist's id, empty when unknown, and name.
    // Lines without credits only have the names, joined.
    fn names(&self) -> Vec<(&str, &str)> {
        if self.credits.is_empty() {
            self.artists.split(", ").map(|name| ("", name)).collect()
        } else {
            self.credits
                .iter()
                .map(|(id, name)| (id.as_str(), name.as_str()))
                .collect()
        }
    }

    /// The song as a list shows and plays it, with what the log kept of it.
    fn track(&self) -> Track {
        use crate::api::models::{Album, ArtistRef, Image};
        let known = |text: &str| (!text.is_empty()).then(|| text.to_string());
        let mut artists: Vec<_> = self
            .credits
            .iter()
            .map(|(id, name)| ArtistRef {
                id: known(id),
                name: name.clone(),
                uri: known(id).map(|id| format!("spotify:artist:{id}")),
            })
            .collect();
        if artists.is_empty() {
            artists.push(ArtistRef {
                name: self.artists.clone(),
                ..ArtistRef::default()
            });
        }
        Track {
            id: self.uri.strip_prefix("spotify:track:").map(str::to_string),
            name: self.title.clone(),
            uri: self.uri.clone(),
            duration_ms: self.duration_ms,
            is_local: self.uri.starts_with("spotify:local:"),
            artists,
            album: known(&self.album).map(|name| Album {
                id: self.album_id.clone(),
                name,
                uri: known(&self.album_id)
                    .map(|id| format!("spotify:album:{id}"))
                    .unwrap_or_default(),
                images: known(&self.image)
                    .map(|url| Image {
                        url,
                        ..Image::default()
                    })
                    .into_iter()
                    .collect(),
                ..Album::default()
            }),
            ..Track::default()
        }
    }

    fn line(&self) -> String {
        let credits: Vec<_> = self
            .credits
            .iter()
            .map(|(id, name)| format!("{id}{NAME}{name}"))
            .collect();
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            self.at,
            self.duration_ms,
            self.uri,
            self.title,
            self.artists,
            self.album,
            self.album_id,
            self.image,
            credits.join(&ARTIST.to_string()),
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split('\t');
        let mut play = Self {
            at: fields.next()?.parse().ok()?,
            duration_ms: fields.next()?.parse().ok()?,
            uri: fields.next()?.to_string(),
            title: fields.next()?.to_string(),
            artists: fields.next()?.to_string(),
            ..Self::default()
        };
        let mut rest = || fields.next().unwrap_or_default().to_string();
        play.album = rest();
        play.album_id = rest();
        play.image = rest();
        play.credits = rest()
            .split(ARTIST)
            .filter_map(|credit| credit.split_once(NAME))
            .map(|(id, name)| (id.to_string(), name.to_string()))
            .collect();
        Some(play)
    }
}

/// Adds a play to the log at `path`. The first time, the plays already in
/// the history go in first, oldest first, so the page starts with them.
// ponytail: a small append on the UI thread, once per song; move it to the
// file writer if it ever shows in a profile.
pub fn append(path: &Path, track: &Track, at: jiff::Timestamp, earlier: &[PlayHistory]) {
    let mut text = String::new();
    if !path.exists() {
        for play in earlier.iter().rev() {
            if let Some(at) = play.played_at.as_deref().and_then(|at| at.parse().ok()) {
                text.push_str(&Play::new(&play.track, at).line());
            }
        }
    }
    text.push_str(&Play::new(track, at).line());
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()));
    if let Err(error) = written {
        log::warn!("could not add to the listening statistics: {error}");
    }
}

/// The plays in the log; lines that don't read are skipped. Older lines get
/// the ids and covers they lack from `history`, and the log keeps them.
pub fn load(path: &Path, history: &[PlayHistory]) -> Vec<Play> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut skipped = false;
    let mut plays: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let play = Play::parse(line);
            skipped |= play.is_none();
            play
        })
        .collect();
    let known: HashMap<String, &Track> = history
        .iter()
        .map(|play| (clean(&play.track.uri), &play.track))
        .collect();
    let mut filled = false;
    for play in plays.iter_mut().filter(|play| play.credits.is_empty()) {
        if let Some(track) = known.get(&play.uri)
            && !track.artists.is_empty()
        {
            *play = Play {
                duration_ms: play.duration_ms,
                ..Play::new(track, play.at)
            };
            filled = true;
        }
    }
    // A line this version cannot read stays in the file.
    if filled && !skipped {
        let text: String = plays.iter().map(Play::line).collect();
        let temporary = path.with_extension("tmp");
        if let Err(error) =
            std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, path))
        {
            log::warn!("could not update the listening statistics: {error}");
        }
    }
    plays
}

/// Which plays a summary covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Period {
    #[default]
    FourWeeks,
    Year,
    AllTime,
}

/// Flexible date-window selector for Statistics & Wrapped views.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StatsRange {
    FourWeeks,
    Year,
    AllTime,
    Month { year: i32, month: i8 },
    CalendarYear(i32),
    Custom { start: jiff::civil::Date, end: jiff::civil::Date },
}

impl From<Period> for StatsRange {
    fn from(period: Period) -> Self {
        match period {
            Period::FourWeeks => Self::FourWeeks,
            Period::Year => Self::Year,
            Period::AllTime => Self::AllTime,
        }
    }
}

/// One artist, song or album in a top ten.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranked {
    pub name: String,
    /// Who a song or album is by.
    pub by: String,
    pub plays: usize,
    /// The artist's id, or the id of the album (a song's own album).
    pub id: String,
    /// What plays: the artist, song or album.
    pub uri: String,
    /// The cover; for an artist, their most played song's.
    pub image: String,
}

/// What the Statistics page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub plays: usize,
    /// Whole songs, as a play counts once enough of it was heard.
    pub listened_ms: u64,
    pub artist_count: usize,
    pub active_days: usize,
    pub unique_tracks: usize,
    /// The most days in a row with a play.
    pub streak: usize,
    /// Plays begun in each hour of the day, from midnight.
    pub hours: [usize; 24],
    /// Plays on each day of the week, from Monday.
    pub weekdays: [usize; 7],
    pub bar_months: bool,
    /// The ten most played, first to last.
    pub artists: Vec<Ranked>,
    pub songs: Vec<Ranked>,
    pub albums: Vec<Ranked>,
    /// Plays per bar, oldest first: a day each over short windows, a month each
    /// over longer windows.
    pub bars: Vec<usize>,
    /// The first bar's day.
    pub start: jiff::civil::Date,
    /// The same stretch of time just before, when the page asks for it.
    pub earlier: Option<Earlier>,
}

/// The period before the one shown, to tell how habits change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Earlier {
    pub start: jiff::civil::Date,
    pub end: jiff::civil::Date,
    /// The day the log began, when it missed the start of this earlier
    /// period: its counts are then too low to compare with.
    pub since: Option<jiff::civil::Date>,
    pub plays: usize,
    pub listened_ms: u64,
    /// Artists of the period shown that the log has nowhere before it.
    pub new_artists: usize,
}

/// The period before `range`; none when it has no plays. A month or year
/// still running is compared with the same days of the one before.
pub fn earlier(plays: &[Play], range: &StatsRange, now: &jiff::Zoned) -> Option<Earlier> {
    use jiff::ToSpan;
    let today = now.date();
    let (start, last, span) = match *range {
        StatsRange::AllTime => return None,
        StatsRange::FourWeeks => (today.saturating_sub(27.days()), today, 28.days()),
        StatsRange::Year => (
            today.first_of_month().saturating_sub(11.months()),
            today.last_of_month(),
            12.months(),
        ),
        StatsRange::Month { year, month } => {
            let start = jiff::civil::Date::new(i16::try_from(year).ok()?, month, 1).ok()?;
            (start, start.last_of_month(), 1.month())
        }
        StatsRange::CalendarYear(year) => {
            let start = jiff::civil::Date::new(i16::try_from(year).ok()?, 1, 1).ok()?;
            (start, start.last_of_year(), 12.months())
        }
        StatsRange::Custom { start, end } => {
            let (start, end) = (start.min(end), start.max(end));
            let days = i64::from((end - start).get_days()) + 1;
            (start, end, days.days())
        }
    };
    let mut earlier = Earlier {
        start: start.saturating_sub(span),
        end: if last <= today {
            start.saturating_sub(1.day())
        } else {
            today.saturating_sub(span)
        },
        ..Earlier::default()
    };
    let mut began = today;
    let mut before = std::collections::HashSet::new();
    let mut shown = std::collections::HashSet::new();
    for play in plays {
        let date = play.at.to_zoned(now.time_zone().clone()).date();
        began = began.min(date);
        if date > last {
            continue;
        }
        let names = play.names().into_iter().map(|(_, name)| name);
        let names = names.filter(|name| !name.is_empty());
        if date >= start {
            shown.extend(names);
        } else {
            before.extend(names);
        }
        if date >= earlier.start && date <= earlier.end {
            earlier.plays += 1;
            earlier.listened_ms += u64::from(play.duration_ms);
        }
    }
    earlier.since = (began > earlier.start).then_some(began);
    earlier.new_artists = shown.difference(&before).count();
    (earlier.plays > 0).then_some(earlier)
}

/// Lists distinct `(year, month)` and `year` buckets present in `plays` (descending),
/// always ensuring `now`'s current month/year are available.
pub fn available_months_and_years(
    plays: &[Play],
    now: &jiff::Zoned,
) -> (Vec<(i32, i8)>, Vec<i32>) {
    use std::collections::BTreeSet;
    let zone = now.time_zone().clone();
    let today = now.date();
    let mut months: BTreeSet<(i32, i8)> = BTreeSet::new();
    let mut years: BTreeSet<i32> = BTreeSet::new();
    months.insert((i32::from(today.year()), today.month()));
    years.insert(i32::from(today.year()));
    for play in plays {
        let d = play.at.to_zoned(zone.clone()).date();
        months.insert((i32::from(d.year()), d.month()));
        years.insert(i32::from(d.year()));
    }
    (months.into_iter().rev().collect(), years.into_iter().rev().collect())
}

/// Counts `plays` within `period` before `now`, in time zone `zone`.
pub fn summarize(plays: &[Play], period: Period, now: jiff::Zoned) -> Summary {
    summarize_range(plays, &StatsRange::from(period), now)
}

/// Counts `plays` within `range` in time zone `now.time_zone()`.
pub fn summarize_range(plays: &[Play], range: &StatsRange, now: jiff::Zoned) -> Summary {
    use jiff::ToSpan;
    let today = now.date();
    let zone = now.time_zone().clone();
    let (start, end, bar_months, bars) = match *range {
        StatsRange::FourWeeks => (today.saturating_sub(27.days()), today, false, 28usize),
        StatsRange::Year => (
            today.first_of_month().saturating_sub(11.months()),
            today,
            true,
            12usize,
        ),
        StatsRange::AllTime => (
            today.first_of_month().saturating_sub(11.months()),
            today,
            true,
            12usize,
        ),
        StatsRange::Month { year, month } => {
            let y = year.clamp(-9999, 9999) as i16;
            let m = month.clamp(1, 12);
            let s = jiff::civil::Date::new(y, m, 1).unwrap_or(today.first_of_month());
            let e = s.last_of_month();
            let days = (e - s).get_days().max(0) as usize + 1;
            (s, e, false, days)
        }
        StatsRange::CalendarYear(year) => {
            let y = year.clamp(-9999, 9999) as i16;
            let s = jiff::civil::Date::new(y, 1, 1).unwrap_or(today.first_of_year());
            let e = jiff::civil::Date::new(y, 12, 31).unwrap_or(today);
            (s, e, true, 12usize)
        }
        StatsRange::Custom { start, end } => {
            let (s, e) = if start <= end { (start, end) } else { (end, start) };
            let days = (e - s).get_days().max(0) as usize + 1;
            if days <= 45 {
                (s, e, false, days)
            } else {
                let s_m = s.first_of_month();
                let months = ((i32::from(e.year()) - i32::from(s_m.year())) * 12
                    + i32::from(e.month())
                    - i32::from(s_m.month()))
                .clamp(0, 120) as usize
                    + 1;
                (s, e, true, months)
            }
        }
    };
    let bar_start = if bar_months {
        start.first_of_month()
    } else {
        start
    };
    let mut summary = Summary {
        bars: vec![0; bars],
        bar_months,
        start: bar_start,
        ..Summary::default()
    };
    let mut artists: HashMap<&str, Ranked> = HashMap::new();
    let mut songs: HashMap<&str, Ranked> = HashMap::new();
    let mut albums: HashMap<(&str, &str), Ranked> = HashMap::new();
    let mut days_seen: std::collections::HashSet<jiff::civil::Date> =
        std::collections::HashSet::new();
    let unbounded_start = matches!(range, StatsRange::AllTime);
    for play in plays {
        let at = play.at.to_zoned(zone.clone());
        let date = at.date();
        if !unbounded_start && (date < start || date > end) {
            continue;
        }
        summary.plays += 1;
        summary.hours[at.hour() as usize] += 1;
        summary.weekdays[date.weekday().to_monday_zero_offset() as usize] += 1;
        summary.listened_ms += u64::from(play.duration_ms);
        days_seen.insert(date);
        let song = songs.entry(&play.uri).or_insert_with(|| Ranked {
            name: play.title.clone(),
            by: play.artists.clone(),
            uri: play.uri.clone(),
            ..Ranked::default()
        });
        count(song, &play.album_id, &play.image);
        // ponytail: two artists of the same name count as one.
        for (id, name) in play.names().into_iter().filter(|(_, name)| !name.is_empty()) {
            let artist = artists.entry(name).or_insert_with(|| Ranked {
                name: name.to_string(),
                ..Ranked::default()
            });
            count(artist, id, "");
        }
        if !play.album.is_empty() {
            let album = albums
                .entry((&play.album, &play.artists))
                .or_insert_with(|| Ranked {
                    name: play.album.clone(),
                    by: play.artists.clone(),
                    ..Ranked::default()
                });
            count(album, &play.album_id, &play.image);
        }
        if date >= bar_start && date <= end {
            let bar = if !bar_months {
                (date - bar_start).get_days() as usize
            } else {
                (date.year() - bar_start.year()) as usize * 12 + date.month() as usize
                    - bar_start.month() as usize
            };
            if let Some(count) = summary.bars.get_mut(bar) {
                *count += 1;
            }
        }
    }
    summary.active_days = days_seen.len();
    summary.streak = longest_streak(days_seen);
    summary.artist_count = artists.len();
    summary.unique_tracks = songs.len();
    let songs = ranked(songs);
    let mut artists = ranked(artists);
    let mut albums = ranked(albums);
    artists.truncate(TOP);
    albums.truncate(TOP);
    for artist in &mut artists {
        let song = songs.iter().find(|song| {
            !song.image.is_empty()
                && (song.by == artist.name || song.by.split(", ").any(|name| name == artist.name))
        });
        artist.image = song.map(|song| song.image.clone()).unwrap_or_default();
        if !artist.id.is_empty() {
            artist.uri = format!("spotify:artist:{}", artist.id);
        }
    }
    for album in albums.iter_mut().filter(|album| !album.id.is_empty()) {
        album.uri = format!("spotify:album:{}", album.id);
    }
    summary.artists = artists;
    summary.albums = albums;
    summary.songs = songs;
    summary.songs.truncate(TOP);
    summary
}

/// The most of `days` that follow one another.
fn longest_streak(days: std::collections::HashSet<jiff::civil::Date>) -> usize {
    let mut days: Vec<_> = days.into_iter().collect();
    days.sort_unstable();
    let (mut longest, mut run, mut last) = (0, 0, None);
    for day in days {
        let follows = last.is_some_and(|last: jiff::civil::Date| last.tomorrow().ok() == Some(day));
        run = if follows { run + 1 } else { 1 };
        longest = longest.max(run);
        last = Some(day);
    }
    longest
}

/// The whole log as a spreadsheet reads it, oldest first, in `zone`'s time.
pub fn csv(plays: &[Play], zone: &jiff::tz::TimeZone) -> String {
    use crate::playlist_tools::csv_escape;
    // The mark at the start has Excel read the accents right.
    let mut text = String::from("\u{feff}date,title,artists,album,seconds,uri\r\n");
    for play in plays {
        let at = play.at.to_zoned(zone.clone());
        let fields = [
            at.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            csv_escape(&play.title),
            csv_escape(&play.artists),
            csv_escape(&play.album),
            (play.duration_ms / 1000).to_string(),
            csv_escape(&play.uri),
        ];
        text.push_str(&fields.join(","));
        text.push_str("\r\n");
    }
    text
}

const TOP: usize = 10;

/// What tells a song from another whichever release it is played from.
fn song_key(title: &str, first_artist: &str) -> (String, String) {
    (
        crate::lyrics::plain(title),
        crate::lyrics::plain(first_artist),
    )
}

/// The songs of `year` missing from `lately`, in the same order. The same song
/// comes under several URIs, from its single, its album and its reissues, so
/// its name and first artist tell it too.
pub fn forgotten<'a>(year: &[Track], lately: impl Iterator<Item = &'a Track>) -> Vec<Track> {
    let song = |track: &Track| {
        let artist = track.artists.first().map(|artist| artist.name.as_str());
        song_key(&track.name, artist.unwrap_or_default())
    };
    let mut uris = std::collections::HashSet::new();
    let mut songs = std::collections::HashSet::new();
    for track in lately {
        uris.insert(track.uri.as_str());
        songs.insert(song(track));
    }
    year.iter()
        .filter(|track| !uris.contains(track.uri.as_str()) && !songs.contains(&song(track)))
        .cloned()
        .collect()
}

/// The most songs a list of the most played holds.
const MOST_PLAYED: usize = 50;

/// The songs most played over the last `days` days, today included; of two
/// played as often, the one played last comes first.
pub fn most_played(plays: &[Play], days: i8, now: &jiff::Zoned) -> Vec<Track> {
    use jiff::ToSpan;
    let today = now.date();
    let start = today.saturating_sub((i64::from(days) - 1).days());
    let mut songs: HashMap<(String, String), (usize, &Play)> = HashMap::new();
    for play in plays {
        // Podcast episodes are logged too.
        if !play.uri.starts_with("spotify:track:") && !play.uri.starts_with("spotify:local:") {
            continue;
        }
        let date = play.at.to_zoned(now.time_zone().clone()).date();
        if date < start || date > today {
            continue;
        }
        let key = if play.title.is_empty() {
            (play.uri.clone(), String::new())
        } else {
            let artist = play.credits.first().map_or_else(
                || play.artists.split(", ").next().unwrap_or_default(),
                |(_, name)| name,
            );
            song_key(&play.title, artist)
        };
        let (count, last) = songs.entry(key).or_insert((0, play));
        *count += 1;
        if play.at >= last.at {
            *last = play;
        }
    }
    let mut songs: Vec<_> = songs.into_values().collect();
    songs.sort_by(|(a, last_a), (b, last_b)| (b, last_b.at).cmp(&(a, last_a.at)));
    songs.truncate(MOST_PLAYED);
    songs.into_iter().map(|(_, play)| play.track()).collect()
}

/// Counts a play, keeping the id and cover of the latest one that has them.
fn count(ranked: &mut Ranked, id: &str, image: &str) {
    ranked.plays += 1;
    if !id.is_empty() {
        ranked.id = id.to_string();
    }
    if !image.is_empty() {
        ranked.image = image.to_string();
    }
}

fn ranked<K>(counted: HashMap<K, Ranked>) -> Vec<Ranked> {
    let mut all: Vec<_> = counted.into_values().collect();
    all.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| a.name.cmp(&b.name)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_heard_lately_under_another_uri_is_not_forgotten() {
        let track = |uri: &str, name: &str| Track {
            uri: uri.into(),
            name: name.into(),
            artists: vec![crate::api::models::ArtistRef {
                name: "Bonobo".into(),
                ..Default::default()
            }],
            ..Track::default()
        };
        let year = [
            track("a", "Kerala"),
            track("b", "Rosewood"),
            track("c", "Été"),
            track("d", "Cirrus"),
        ];
        let lately = [track("a", "Kerala"), track("other", "ete")];
        let left: Vec<_> = forgotten(&year, lately.iter())
            .into_iter()
            .map(|track| track.uri)
            .collect();
        assert_eq!(left, ["b", "d"], "in the year's order");
    }

    fn play(at: &str, uri: &str, artists: &str) -> Play {
        Play {
            at: at.parse().unwrap(),
            duration_ms: 180_000,
            uri: uri.into(),
            title: uri.to_uppercase(),
            artists: artists.into(),
            album: "Album".into(),
            ..Play::default()
        }
    }

    #[test]
    fn the_most_played_songs_of_the_last_days_come_first() {
        let now: jiff::Zoned = "2026-12-20T12:00:00+00:00[UTC]".parse().unwrap();
        let plays = [
            play("2026-12-13T23:59:00Z", "spotify:track:older", "A"),
            play("2026-12-13T23:59:10Z", "spotify:track:older", "A"),
            play("2026-12-14T00:00:00Z", "spotify:track:tied", "A"),
            // The same song from its single, then from its album.
            Play {
                title: "TWICE".into(),
                ..play("2026-12-15T10:00:00Z", "spotify:track:single", "A, B")
            },
            Play {
                title: "Twice".into(),
                ..play("2026-12-16T10:00:00Z", "spotify:track:twice", "A, B")
            },
            play("2026-12-19T10:00:00Z", "spotify:track:later", "A"),
            play("2026-12-19T11:00:00Z", "spotify:episode:podcast", ""),
        ];
        let uris = |days| -> Vec<String> {
            most_played(&plays, days, &now)
                .into_iter()
                .map(|track| track.uri.replace("spotify:track:", ""))
                .collect()
        };
        assert_eq!(uris(7), ["twice", "later", "tied"]);
        assert_eq!(uris(30), ["twice", "older", "later", "tied"]);
        assert!(most_played(&[], 7, &now).is_empty());

        // What the log kept is enough to show the song and open its pages.
        let mut kept = play("2026-12-20T10:00:00Z", "spotify:track:x", "Bonobo");
        kept.credits = vec![("artist".into(), "Bonobo".into())];
        kept.album_id = "album".into();
        kept.image = "cover".into();
        let track = &most_played(&[kept], 7, &now)[0];
        assert_eq!(track.id.as_deref(), Some("x"));
        assert_eq!(track.artist_names(), "Bonobo");
        assert_eq!(track.artists[0].id.as_deref(), Some("artist"));
        assert_eq!(track.album.as_ref().unwrap().uri, "spotify:album:album");
        assert_eq!(track.image(64), Some("cover"));
    }

    #[test]
    fn a_period_is_compared_with_the_same_days_before_it() {
        let now: jiff::Zoned = "2026-12-20T12:00:00+00:00[UTC]".parse().unwrap();
        let plays = [
            play("2026-09-01T10:00:00Z", "a", "Old"),
            play("2026-11-01T10:00:00Z", "a", "Queen"),
            play("2026-11-22T10:00:00Z", "b", "Wham!"),
            play("2026-12-01T10:00:00Z", "c", "Queen, New"),
            play("2026-12-02T10:00:00Z", "d", "Old"),
        ];
        let weeks = earlier(&plays, &StatsRange::FourWeeks, &now).unwrap();
        assert_eq!(weeks.start, jiff::civil::date(2026, 10, 26));
        assert_eq!(weeks.end, jiff::civil::date(2026, 11, 22));
        assert_eq!((weeks.plays, weeks.listened_ms), (2, 360_000));
        assert_eq!((weeks.new_artists, weeks.since), (1, None));

        // December has run for twenty days: so many of November count.
        let december = StatsRange::Month {
            year: 2026,
            month: 12,
        };
        let month = earlier(&plays, &december, &now).unwrap();
        assert_eq!(month.end, jiff::civil::date(2026, 11, 20));
        assert_eq!(month.plays, 1);
        let november = StatsRange::Month {
            year: 2026,
            month: 11,
        };
        assert_eq!(earlier(&plays, &november, &now), None, "nothing in October");

        // A log begun halfway through says so; one begun after has nothing.
        let late = earlier(&plays[1..], &StatsRange::FourWeeks, &now).unwrap();
        assert_eq!(late.since, Some(jiff::civil::date(2026, 11, 1)));
        assert_eq!(earlier(&plays[3..], &StatsRange::FourWeeks, &now), None);
        assert_eq!(earlier(&plays, &StatsRange::AllTime, &now), None);
    }

    #[test]
    fn plays_are_counted_ranked_and_bucketed_by_period() {
        let now: jiff::Zoned = "2026-12-20T12:00:00+00:00[UTC]".parse().unwrap();
        let plays = [
            play("2026-12-20T10:00:00Z", "a", "Queen, David Bowie"),
            play("2026-12-19T10:00:00Z", "a", "Queen, David Bowie"),
            play("2026-12-01T10:00:00Z", "b", "Wham!"),
            play("2026-06-01T10:00:00Z", "c", "Wham!"),
            play("2020-01-01T10:00:00Z", "d", "Wham!"),
        ];
        let weeks = summarize(&plays, Period::FourWeeks, now.clone());
        assert_eq!(weeks.plays, 3);
        assert_eq!(weeks.listened_ms, 3 * 180_000);
        assert_eq!(weeks.songs[0].uri, "a");
        assert_eq!(weeks.songs[0].plays, 2);
        assert_eq!(weeks.artists[0].name, "David Bowie");
        assert_eq!(weeks.artists[0].plays, 2);
        assert_eq!(weeks.artist_count, 3);
        assert_eq!(weeks.bars.len(), 28);
        assert_eq!(weeks.bars[27], 1, "today");
        assert_eq!(weeks.bars[26], 1, "yesterday");

        let year = summarize(&plays, Period::Year, now.clone());
        assert_eq!(year.plays, 4);
        assert_eq!(year.bars[11], 3, "this month");
        assert_eq!(year.bars[5], 1, "June");

        let all = summarize(&plays, Period::AllTime, now);
        assert_eq!(all.plays, 5);
        assert_eq!(all.artists[0].name, "Wham!");
        assert_eq!(all.artists[0].plays, 3);
    }

    #[test]
    fn habits_are_counted_in_the_listeners_own_time() {
        let now: jiff::Zoned = "2026-12-20T12:00:00+01:00[Europe/Paris]".parse().unwrap();
        let plays = [
            // Already the 15th, a Tuesday, in Paris.
            play("2026-12-14T23:30:00Z", "a", "A"),
            play("2026-12-16T08:00:00Z", "a", "A"),
            play("2026-12-17T08:10:00Z", "a", "A"),
            play("2026-12-19T08:20:00Z", "a", "A"),
        ];
        let summary = summarize(&plays, Period::FourWeeks, now);
        assert_eq!(summary.hours[0], 1);
        assert_eq!(summary.hours[9], 3);
        assert_eq!(summary.weekdays, [0, 1, 1, 1, 0, 1, 0]);
        assert_eq!((summary.streak, summary.active_days), (3, 4));
        assert_eq!(longest_streak(Default::default()), 0);
    }

    #[test]
    fn the_log_exports_as_a_spreadsheet() {
        let mut kept = play("2026-12-19T10:00:00Z", "spotify:track:x", "Queen, David Bowie");
        kept.title = "Say \"Été\"".into();
        assert_eq!(
            csv(&[kept], &jiff::tz::TimeZone::UTC),
            "\u{feff}date,title,artists,album,seconds,uri\r\n2026-12-19 10:00:00,\"Say \"\"Été\"\"\",\"Queen, David Bowie\",Album,180,spotify:track:x\r\n"
        );
    }

    #[test]
    fn the_log_round_trips_and_starts_with_the_history() {
        let dir = std::env::temp_dir().join(format!("spotilite-stats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plays.tsv");
        let _ = std::fs::remove_file(&path);
        let track = |name: &str| Track {
            name: name.into(),
            uri: format!("spotify:track:{name}"),
            duration_ms: 1000,
            ..Track::default()
        };
        let earlier = [PlayHistory {
            track: track("old\tone"),
            played_at: Some("2026-01-01T00:00:00Z".into()),
            context: None,
        }];
        append(&path, &track("new"), "2026-02-01T00:00:00Z".parse().unwrap(), &earlier);
        append(&path, &track("next"), "2026-03-01T00:00:00Z".parse().unwrap(), &earlier);
        let plays = load(&path, &[]);
        assert_eq!(
            plays.iter().map(|play| play.title.as_str()).collect::<Vec<_>>(),
            ["old one", "new", "next"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn older_lines_gain_ids_and_covers_and_a_comma_stays_in_a_name() {
        use crate::api::models::{Album, ArtistRef, Image};
        let dir = std::env::temp_dir().join(format!("spotilite-stats-ids-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plays.tsv");
        let old = "2026-01-01T00:00:00Z\t1000\tspotify:track:x\tX\tTyler, The Creator\tIgor\n";
        std::fs::write(&path, old).unwrap();
        let history = [PlayHistory {
            track: Track {
                name: "X".into(),
                uri: "spotify:track:x".into(),
                duration_ms: 1000,
                artists: vec![ArtistRef {
                    id: Some("tyler".into()),
                    name: "Tyler, The Creator".into(),
                    uri: None,
                }],
                album: Some(Album {
                    id: "igor".into(),
                    name: "Igor".into(),
                    images: vec![Image {
                        url: "cover".into(),
                        width: None,
                        height: None,
                    }],
                    ..Album::default()
                }),
                ..Track::default()
            },
            played_at: None,
            context: None,
        }];
        load(&path, &history);
        // Kept in the file, so the history may forget the song.
        let plays = load(&path, &[]);
        let now: jiff::Zoned = "2026-01-02T12:00:00+00:00[UTC]".parse().unwrap();
        let summary = summarize(&plays, Period::FourWeeks, now);
        assert_eq!(summary.artist_count, 1);
        let artist = &summary.artists[0];
        assert_eq!(artist.name, "Tyler, The Creator");
        assert_eq!(artist.uri, "spotify:artist:tyler");
        assert_eq!(artist.image, "cover");
        assert_eq!(summary.songs[0].id, "igor");
        assert_eq!(summary.albums[0].uri, "spotify:album:igor");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn summarize_range_supports_month_year_and_custom_dates() {
        let plays = vec![
            play("2025-11-10T10:00:00Z", "spotify:track:a", "Alpha"),
            play("2026-03-02T10:00:00Z", "spotify:track:b", "Beta"),
            play("2026-03-14T15:00:00Z", "spotify:track:b", "Beta"),
            play("2026-04-01T12:00:00Z", "spotify:track:c", "Gamma"),
        ];
        let now: jiff::Zoned = "2026-04-20T12:00:00+00:00[UTC]".parse().unwrap();

        let (months, years) = available_months_and_years(&plays, &now);
        assert!(months.contains(&(2026, 3)));
        assert!(years.contains(&2025));

        let march = summarize_range(
            &plays,
            &StatsRange::Month {
                year: 2026,
                month: 3,
            },
            now.clone(),
        );
        assert_eq!(march.plays, 2);
        assert_eq!(march.active_days, 2);
        assert_eq!(march.unique_tracks, 1);
        assert!(!march.bar_months);

        let y2026 = summarize_range(&plays, &StatsRange::CalendarYear(2026), now.clone());
        assert_eq!(y2026.plays, 3);
        assert_eq!(y2026.artist_count, 2);
        assert!(y2026.bar_months);

        let custom = summarize_range(
            &plays,
            &StatsRange::Custom {
                start: jiff::civil::date(2026, 3, 10),
                end: jiff::civil::date(2026, 4, 2),
            },
            now,
        );
        assert_eq!(custom.plays, 2);
    }
}
