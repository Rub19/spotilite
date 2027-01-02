//! Lyrics whose words are timed, from LRCLIB's word-synced transcriptions.
//!
//! Spotify and most transcriptions time whole lines. LRCLIB has a growing
//! number of songs timed word by word, in a `lyricsfile` of its own. One is
//! used only when it fits the recording: its lines have to start where the
//! lyrics already found say, once any constant shift is taken out.

use std::path::{Path, PathBuf};

use crate::lyrics::{self, Line, Lyrics, Query, Record};

/// How far a transcription's length may be from the song's, in seconds.
const MAX_DRIFT_SECS: f64 = 3.0;
/// How much of the known lyrics a transcription has to share.
const LEAST_SHARED: f32 = 0.6;
/// The most a whole transcription may be shifted, and how far its lines may
/// stray around that, in milliseconds.
const MOST_SHIFT_MS: i64 = 4_000;
const MOST_STRAY_MS: i64 = 350;

/// Reads a `lyricsfile`: YAML as LRCLIB writes it, of which only the lines
/// and their words matter here.
fn parse(file: &str) -> Option<Lyrics> {
    #[derive(Default)]
    struct Read {
        line: Line,
        end_ms: Option<u32>,
        /// Each word and its start.
        words: Vec<(String, Option<u32>)>,
    }
    let mut read: Vec<Read> = Vec::new();
    let mut within = false;
    for raw in file.lines() {
        if raw.starts_with("lines:") {
            within = true;
            continue;
        }
        if !within || raw.trim().is_empty() {
            continue;
        }
        if !raw.starts_with([' ', '-']) {
            break;
        }
        if let Some(text) = raw.strip_prefix("- text:") {
            read.push(Read { line: Line { text: scalar(text), ..Line::default() }, ..Read::default() });
            continue;
        }
        let Some(current) = read.last_mut() else { continue };
        let number = |key: &str| raw.trim().strip_prefix(key)?.trim().parse::<u32>().ok();
        if let Some(text) = raw.strip_prefix("  - text:") {
            current.words.push((scalar(text), None));
        } else if raw.starts_with("    ") {
            if let (Some(start), Some(word)) = (number("start_ms:"), current.words.last_mut()) {
                word.1 = Some(start);
            }
        } else if let Some(start) = number("start_ms:") {
            current.line.at_ms = Some(start);
        } else if let Some(end) = number("end_ms:") {
            current.end_ms = Some(end);
        }
    }
    let mut lines = Vec::with_capacity(read.len());
    for Read { mut line, end_ms, words } in read {
        let start = line.at_ms?;
        if !words.is_empty() {
            let mut text = String::new();
            for (word, at) in &words {
                // The spaces belong to the words; some files leave them out.
                let word = if text.is_empty() { word.trim_start() } else { word };
                if let Some(at) = at {
                    line.marks.push(((*at).max(start), text.chars().count() as u32));
                }
                text.push_str(word);
            }
            let spaced = text.contains(char::is_whitespace) || !line.text.contains(char::is_whitespace);
            line.text = text.trim_end().to_owned();
            if !spaced {
                return None;
            }
            let length = line.text.chars().count() as u32;
            line.marks.retain(|(_, from)| *from < length);
            if !line.marks.is_sorted() {
                line.marks.clear();
            }
            if let (Some(end), Some(last)) = (end_ms, line.marks.last())
                && end > last.0
            {
                line.marks.push((end, length));
            }
        }
        lines.push(line);
    }
    lines.sort_by_key(|line| line.at_ms);
    let timed = lines.iter().filter(|line| !line.marks.is_empty()).count();
    (timed * 2 > lines.len()).then_some(Lyrics { lines, synced: true, ..Lyrics::default() })
}

/// A YAML value on one line: plain, or in either kind of quotes. The space
/// that ends a quoted word is part of it.
fn scalar(text: &str) -> String {
    let text = text.trim();
    if let Some(quoted) = text.strip_prefix('\'').and_then(|text| text.strip_suffix('\'')) {
        return quoted.replace("''", "'");
    }
    if text.len() > 1 && text.starts_with('"') && text.ends_with('"') {
        return serde_json::from_str(text).unwrap_or_else(|_| text[1..text.len() - 1].to_owned());
    }
    text.to_owned()
}

/// A line's letters alone, to tell it again in another transcription.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn middle(mut values: Vec<i64>) -> i64 {
    values.sort_unstable();
    values.get(values.len() / 2).copied().unwrap_or(0)
}

/// How well `timed` fits `known`, and the shift that makes it.
fn fit(timed: &Lyrics, known: &Lyrics) -> Option<(f32, i64)> {
    let mut shifts = Vec::new();
    let mut next = 0;
    let mut wanted = 0;
    let mut shared = 0;
    let theirs: Vec<String> = timed.lines.iter().map(|line| letters(&line.text)).collect();
    for line in &known.lines {
        let letters = letters(&line.text);
        if letters.is_empty() {
            continue;
        }
        wanted += 1;
        let near = theirs.iter().enumerate().skip(next).take(8);
        if let Some((at, _)) = near.into_iter().find(|(_, theirs)| **theirs == letters) {
            next = at + 1;
            shared += 1;
            if let (Some(ours), Some(theirs)) = (line.at_ms, timed.lines[at].at_ms) {
                shifts.push(i64::from(ours) - i64::from(theirs));
            }
        }
    }
    let share = shared as f32 / wanted.max(1) as f32;
    if share < LEAST_SHARED {
        return None;
    }
    if !known.synced {
        return Some((share, 0));
    }
    if shifts.len() < 3 {
        return None;
    }
    let shift = middle(shifts.clone());
    let stray = middle(shifts.iter().map(|other| (other - shift).abs()).collect());
    (shift.abs() <= MOST_SHIFT_MS && stray <= MOST_STRAY_MS)
        .then_some((share - stray as f32 / 1_000.0, shift))
}

fn moved(mut lyrics: Lyrics, by: i64) -> Lyrics {
    let by = by as i32;
    for line in &mut lyrics.lines {
        line.at_ms = line.at_ms.map(|at| at.saturating_add_signed(by));
        for mark in &mut line.marks {
            mark.0 = mark.0.saturating_add_signed(by);
        }
    }
    lyrics
}

/// The transcription of `records` that times the words of this recording.
fn pick(records: &[Record], query: &Query, known: Option<&Lyrics>) -> Option<Lyrics> {
    let length = f64::from(query.duration_ms) / 1_000.0;
    let mut best: Option<(f32, Lyrics)> = None;
    for record in records {
        let drift = record.duration.map(|duration| (duration - length).abs());
        if !record.has_word_sync
            || drift.is_none_or(|drift| drift > MAX_DRIFT_SECS)
            || !lyrics::same_song(record, query)
        {
            continue;
        }
        let Some(timed) = record.lyricsfile.as_deref().and_then(parse) else {
            continue;
        };
        let (score, shift) = match known {
            Some(known) => match fit(&timed, known) {
                Some(fit) => fit,
                None => continue,
            },
            // Nothing to check it against but the length.
            None => (1.0 - drift.unwrap_or(0.0) as f32 / 10.0, 0),
        };
        if best.as_ref().is_none_or(|(held, _)| score > *held) {
            best = Some((score, moved(timed, shift)));
        }
    }
    best.map(|(_, lyrics)| lyrics)
}

/// The transcription of `records` that times the lines of this recording,
/// for words that came without any times.
fn pick_lines(records: &[Record], query: &Query, known: &Lyrics) -> Option<Lyrics> {
    let length = f64::from(query.duration_ms) / 1_000.0;
    records
        .iter()
        .filter(|record| lyrics::same_song(record, query))
        .filter_map(|record| {
            let drift = (record.duration? - length).abs();
            let timed = record.lyrics().filter(|lyrics| lyrics.synced && drift <= MAX_DRIFT_SECS)?;
            let (share, _) = fit(&timed, known)?;
            Some((share - drift as f32 / 10.0, timed))
        })
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(_, lyrics)| lyrics)
}

fn cache_path(cache_dir: &Path, query: &Query) -> PathBuf {
    cache_dir.join(format!("words-{}.json", lyrics::cache_key(query)))
}

/// What an earlier search found: `None` when it was not made lately.
pub fn cached(cache_dir: &Path, query: &Query) -> Option<Option<Lyrics>> {
    lyrics::cached(&cache_path(cache_dir, query))
}

/// Looks for the words' own times, to take the place of `known`.
pub async fn fetch(
    http: &reqwest::Client,
    cache_dir: &Path,
    query: &Query,
    known: Option<&Lyrics>,
) -> Option<Lyrics> {
    if query.duration_ms == 0 || known.is_some_and(|known| known.instrumental) {
        return None;
    }
    let records = match lyrics::search(http, query).await {
        Ok(records) => records,
        Err(error) => {
            log::debug!("no word times: {error:#}");
            return None;
        }
    };
    let found = pick(&records, query, known).or_else(|| {
        known
            .filter(|known| !known.synced)
            .and_then(|known| pick_lines(&records, query, known))
    });
    lyrics::store(&cache_path(cache_dir, query), &found);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "version: '1.0'
metadata:
  title: Song
  language: en
lines:
- text: I've been: tryna
  start_ms: 27880
  end_ms: 28978
  words:
  - text: 'I''ve '
    start_ms: 27919
  - text: \"been: \"
    start_ms: 28308
  - text: tryna
    start_ms: 28599
- text: On my own
  start_ms: 30600
  end_ms: 32419
  words:
  - text: 'On '
    start_ms: 30639
  - text: 'my '
    start_ms: 30800
  - text: own
    start_ms: 31020
- text: Again
  start_ms: 33000
  end_ms: 34000
  words:
  - text: Again
    start_ms: 33000
plain: |-
  I've been: tryna
";

    fn query() -> Query {
        Query { artist: "Someone".into(), title: "Song".into(), album: String::new(), duration_ms: 200_000 }
    }

    fn record(duration: f64) -> Record {
        serde_json::from_value(serde_json::json!({
            "trackName": "Song", "artistName": "Someone", "duration": duration,
            "hasWordSync": true, "lyricsfile": FILE,
        }))
        .unwrap()
    }

    fn known(text: &str) -> Lyrics {
        lyrics::from_text(text).unwrap()
    }

    #[test]
    fn a_lyricsfile_gives_each_word_its_time() {
        let lyrics = parse(FILE).unwrap();
        assert_eq!(lyrics.lines.len(), 3);
        assert_eq!(lyrics.lines[0].text, "I've been: tryna");
        assert_eq!(
            lyrics.lines[0].marks,
            [(27_919, 0), (28_308, 5), (28_599, 11), (28_978, 16)]
        );
        assert!(parse("version: '1.0'\nlines: []\n").is_none());
        assert!(parse("lines:\n- text: No time\n").is_none());
    }

    #[test]
    fn it_moves_onto_the_lines_already_known() {
        let known = known("[00:28.38]I've been tryna\n[00:31.10]On my own\n[00:33.52]Again!");
        let found = pick(&[record(201.0)], &query(), Some(&known)).unwrap();
        assert_eq!(found.lines[0].at_ms, Some(28_380));
        assert_eq!(found.lines[0].marks[1].0, 28_808);
    }

    #[test]
    fn another_recording_is_left_alone() {
        let other_words = known("[00:28]Nothing\n[00:31]Like\n[00:33]It");
        assert!(pick(&[record(200.0)], &query(), Some(&other_words)).is_none());
        let other_times = known("[00:28]I've been tryna\n[00:36]On my own\n[00:52]Again");
        assert!(pick(&[record(200.0)], &query(), Some(&other_times)).is_none());
        assert!(pick(&[record(230.0)], &query(), None).is_none());
        assert!(pick(&[record(200.0)], &query(), None).is_some());
    }

    #[test]
    fn words_without_times_take_the_lines_of_another_transcription() {
        let timed = |duration: f64, words: &str| -> Record {
            serde_json::from_value(serde_json::json!({
                "trackName": "Song", "artistName": "Someone", "duration": duration,
                "syncedLyrics": words,
            }))
            .unwrap()
        };
        let words = "[00:28]I've been tryna\n[00:31]On my own\n[00:33]Again";
        let plain = known("I've been tryna\nOn my own\nAgain");
        assert!(!plain.synced);
        let found = pick_lines(&[timed(202.0, words), timed(200.5, words)], &query(), &plain);
        assert_eq!(found.unwrap().lines[1].at_ms, Some(31_000));
        // Another length is another recording, and other words another song.
        assert!(pick_lines(&[timed(210.0, words)], &query(), &plain).is_none());
        let other = known("Nothing\nLike\nIt");
        assert!(pick_lines(&[timed(200.0, words)], &query(), &other).is_none());
    }

    /// Asks the real services, for `cargo test -- --ignored live`.
    #[tokio::test]
    #[ignore = "uses the network"]
    async fn live_word_times_and_translation() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::new();
        let dir = std::env::temp_dir().join(format!("spotilite-live-{}", std::process::id()));
        let query = Query {
            artist: "The Weeknd".into(),
            title: "Blinding Lights".into(),
            album: String::new(),
            duration_ms: 200_040,
        };
        let mut lyrics = fetch(&http, &dir, &query, None).await.unwrap();
        lyrics.prepare();
        let marked = lyrics.lines.iter().filter(|line| !line.marks.is_empty()).count();
        println!("{} lines, {marked} timed by word, {} ms a syllable", lyrics.lines.len(), lyrics.pace_ms);
        assert_eq!(cached(&dir, &query).unwrap().unwrap().lines.len(), lyrics.lines.iter().filter(|line| !line.text.is_empty()).count());
        let lines = ["The road is long tonight".to_owned(), "We are young and free".to_owned()];
        let mut known = 0;
        crate::translation::fetch(&http, &dir, &lines, "fr", |lines| known = lines.len()).await.unwrap();
        assert_eq!(known, 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
