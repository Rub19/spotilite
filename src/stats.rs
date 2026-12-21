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
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub at: jiff::Timestamp,
    pub duration_ms: u32,
    pub uri: String,
    pub title: String,
    pub artists: String,
    pub album: String,
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

fn line(track: &Track, at: jiff::Timestamp) -> String {
    let artists = track
        .artists
        .iter()
        .map(|artist| clean(&artist.name))
        .collect::<Vec<_>>()
        .join(", ");
    let album = track.album.as_ref().map(|album| clean(&album.name)).unwrap_or_default();
    format!(
        "{at}\t{}\t{}\t{}\t{artists}\t{album}\n",
        track.duration_ms,
        clean(&track.uri),
        clean(&track.name),
    )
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
                text.push_str(&line(&play.track, at));
            }
        }
    }
    text.push_str(&line(track, at));
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()));
    if let Err(error) = written {
        log::warn!("could not add to the listening statistics: {error}");
    }
}

/// The plays in the log; lines that don't read are skipped.
pub fn load(path: &Path) -> Vec<Play> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some(Play {
                at: fields.next()?.parse().ok()?,
                duration_ms: fields.next()?.parse().ok()?,
                uri: fields.next()?.to_string(),
                title: fields.next()?.to_string(),
                artists: fields.next()?.to_string(),
                album: fields.next().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// Which plays a summary covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Period {
    #[default]
    FourWeeks,
    Year,
    AllTime,
}

/// What the Statistics page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub plays: usize,
    /// Whole songs, as a play counts once enough of it was heard.
    pub listened_ms: u64,
    pub artist_count: usize,
    /// Name and plays, most played first.
    pub artists: Vec<(String, usize)>,
    /// Song URI, title, artists and plays.
    pub songs: Vec<(String, String, String, usize)>,
    /// Album, its artists and plays.
    pub albums: Vec<(String, String, usize)>,
    /// Plays per bar, oldest first: a day each over four weeks, a month each
    /// over a year.
    pub bars: Vec<usize>,
}

/// Counts `plays` within `period` before `now`, in time zone `zone`.
pub fn summarize(plays: &[Play], period: Period, now: jiff::Zoned) -> Summary {
    use jiff::ToSpan;
    let today = now.date();
    let (start, bars) = match period {
        Period::FourWeeks => (today.saturating_sub(27.days()), 28),
        Period::Year | Period::AllTime => (today.first_of_month().saturating_sub(11.months()), 12),
    };
    let zone = now.time_zone().clone();
    let mut summary = Summary {
        bars: vec![0; bars],
        ..Summary::default()
    };
    let mut artists: HashMap<&str, usize> = HashMap::new();
    let mut songs: HashMap<&str, (&str, &str, usize)> = HashMap::new();
    let mut albums: HashMap<(&str, &str), usize> = HashMap::new();
    for play in plays {
        let date = play.at.to_zoned(zone.clone()).date();
        if period != Period::AllTime && date < start {
            continue;
        }
        summary.plays += 1;
        summary.listened_ms += u64::from(play.duration_ms);
        for artist in play.artists.split(", ").filter(|name| !name.is_empty()) {
            *artists.entry(artist).or_default() += 1;
        }
        songs.entry(&play.uri).or_insert((&play.title, &play.artists, 0)).2 += 1;
        if !play.album.is_empty() {
            *albums.entry((&play.album, &play.artists)).or_default() += 1;
        }
        if date >= start {
            let bar = match period {
                Period::FourWeeks => (date - start).get_days() as usize,
                _ => {
                    (date.year() - start.year()) as usize * 12 + date.month() as usize
                        - start.month() as usize
                }
            };
            if let Some(count) = summary.bars.get_mut(bar) {
                *count += 1;
            }
        }
    }
    summary.artist_count = artists.len();
    let mut artists: Vec<_> = artists.into_iter().map(|(n, c)| (n.to_string(), c)).collect();
    artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    artists.truncate(10);
    summary.artists = artists;
    let mut songs: Vec<_> = songs
        .into_iter()
        .map(|(uri, (title, by, count))| (uri.to_string(), title.to_string(), by.to_string(), count))
        .collect();
    songs.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.1.cmp(&b.1)));
    songs.truncate(10);
    summary.songs = songs;
    let mut albums: Vec<_> = albums
        .into_iter()
        .map(|((album, by), count)| (album.to_string(), by.to_string(), count))
        .collect();
    albums.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    albums.truncate(10);
    summary.albums = albums;
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(at: &str, uri: &str, artists: &str) -> Play {
        Play {
            at: at.parse().unwrap(),
            duration_ms: 180_000,
            uri: uri.into(),
            title: uri.to_uppercase(),
            artists: artists.into(),
            album: "Album".into(),
        }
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
        assert_eq!(weeks.songs[0].0, "a");
        assert_eq!(weeks.songs[0].3, 2);
        assert_eq!(weeks.artists[0], ("David Bowie".to_string(), 2));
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
        assert_eq!(all.artists[0], ("Wham!".to_string(), 3));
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
        let plays = load(&path);
        assert_eq!(
            plays.iter().map(|play| play.title.as_str()).collect::<Vec<_>>(),
            ["old one", "new", "next"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
