//! Lyrics in the listener's language, from [MyMemory], a free service that
//! needs no account and allows a few songs a day.
//!
//! Only the words are sent, and only once translation is turned on. Every
//! answer is kept on disk, so a song is asked about once.
//!
//! [MyMemory]: https://mymemory.translated.net

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha1::{Digest, Sha1};

const API: &str = "https://api.mymemory.translated.net/get";
/// The service takes one short paragraph at a time: a few lines of a verse.
const MOST_BYTES: usize = 450;
const MOST_LINES: usize = 4;
const PAUSE: Duration = Duration::from_millis(250);

/// Lines to their translation. Lines already in the language are left out.
pub type Lines = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The day's free words are used up.
    Quota,
    Unreachable,
}

/// The languages to choose from: their code and their own name.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("fr", "Français"),
    ("en", "English"),
    ("es", "Español"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("sv", "Svenska"),
    ("tr", "Türkçe"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("zh-CN", "中文"),
];

/// The chosen language, or the interface's: `chosen` is empty for that.
pub fn target(chosen: &str, interface: &str) -> &'static str {
    let wanted = if chosen.is_empty() { interface } else { chosen };
    let base = |tag: &str| tag.split('-').next().unwrap_or_default().to_lowercase();
    LANGUAGES
        .iter()
        .find(|(code, _)| base(code) == base(wanted))
        .map_or("en", |(code, _)| code)
}

fn worth_translating(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphabetic()).count() > 1
}

/// The different lines of a song as paragraphs the service takes.
fn paragraphs(lines: &[String]) -> Vec<Vec<&str>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut paragraphs: Vec<Vec<&str>> = Vec::new();
    let mut bytes = 0;
    for line in lines {
        let line = line.trim();
        if !worth_translating(line) || line.len() > MOST_BYTES || !seen.insert(line) {
            continue;
        }
        match paragraphs.last_mut() {
            Some(last) if last.len() < MOST_LINES && bytes + line.len() < MOST_BYTES => {
                last.push(line);
                bytes += line.len() + 1;
            }
            _ => {
                paragraphs.push(vec![line]);
                bytes = line.len();
            }
        }
    }
    paragraphs
}

/// Reads one answer about `lines`.
fn read(answer: &serde_json::Value, lines: &[&str]) -> Result<Lines, Failure> {
    let status = answer.get("responseStatus");
    let status = status
        .and_then(serde_json::Value::as_u64)
        .or_else(|| status?.as_str()?.parse().ok())
        .unwrap_or(0);
    let text = answer
        .pointer("/responseData/translatedText")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if status == 429
        || answer.get("quotaFinished").and_then(serde_json::Value::as_bool) == Some(true)
        || text.starts_with("MYMEMORY WARNING")
    {
        return Err(Failure::Quota);
    }
    if status != 200 {
        // Said of a text already in the language, among others.
        return if status == 403 { Ok(Lines::new()) } else { Err(Failure::Unreachable) };
    }
    let translated: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if translated.len() != lines.len() {
        return Ok(Lines::new());
    }
    Ok(lines
        .iter()
        .zip(translated)
        .filter(|(line, translated)| line.to_lowercase() != translated.to_lowercase())
        .map(|(line, translated)| ((*line).to_owned(), translated.to_owned()))
        .collect())
}

fn cache_path(cache_dir: &Path, lines: &[String], to: &str) -> PathBuf {
    let digest = Sha1::digest(format!("{to}\n{}", lines.join("\n")).as_bytes());
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    cache_dir.join(format!("translation-{name}.json"))
}

/// Translates `lines`, handing over what is known as it comes. `Ok` once all
/// of it is.
pub async fn fetch(
    http: &reqwest::Client,
    cache_dir: &Path,
    lines: &[String],
    to: &str,
    mut arrived: impl FnMut(&Lines),
) -> Result<(), Failure> {
    let path = cache_path(cache_dir, lines, to);
    let kept = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Lines>(&text).ok());
    if let Some(kept) = kept {
        arrived(&kept);
        return Ok(());
    }
    let mut known = Lines::new();
    for (index, paragraph) in paragraphs(lines).into_iter().enumerate() {
        if index > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        let pair = format!("Autodetect|{to}");
        let response = http
            .get(API)
            .query(&[("q", paragraph.join("\n").as_str()), ("langpair", pair.as_str())])
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|_| Failure::Unreachable)?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(Failure::Quota);
        }
        let answer = response.json().await.map_err(|_| Failure::Unreachable)?;
        known.extend(read(&answer, &paragraph)?);
        arrived(&known);
    }
    if let Ok(text) = serde_json::to_string(&known) {
        let _ = std::fs::create_dir_all(cache_dir);
        let _ = std::fs::write(path, text);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_goes_out_in_short_paragraphs_without_repeats() {
        let lines: Vec<String> = ["One line", "", "Two", "One line", "♪", "Three", "Four", "Five"]
            .map(String::from)
            .into();
        assert_eq!(paragraphs(&lines), [vec!["One line", "Two", "Three", "Four"], vec!["Five"]]);
        let long = vec!["a".repeat(300), "b".repeat(300), "c".repeat(500)];
        assert_eq!(paragraphs(&long).len(), 2);
    }

    #[test]
    fn answers_and_refusals_are_told_apart() {
        let answer = |status, text| serde_json::json!({"responseStatus": status, "responseData": {"translatedText": text}});
        let lines = ["The road is long", "Oh Oh"];
        let read_lines = read(&answer(200, "La route est longue\noh oh"), &lines).unwrap();
        assert_eq!(read_lines.get("The road is long").map(String::as_str), Some("La route est longue"));
        assert_eq!(read_lines.len(), 1, "a line that stays the same is not shown twice");
        assert!(read(&answer(200, "Tout en une"), &lines).unwrap().is_empty());
        assert_eq!(read(&answer(429, ""), &lines), Err(Failure::Quota));
        assert_eq!(read(&answer(200, "MYMEMORY WARNING: YOU USED ALL"), &lines), Err(Failure::Quota));
        assert_eq!(read(&answer(500, ""), &lines), Err(Failure::Unreachable));
    }

    #[test]
    fn the_language_follows_the_interface_until_one_is_chosen() {
        assert_eq!(target("", "fr"), "fr");
        assert_eq!(target("", "pt-BR"), "pt");
        assert_eq!(target("", "zh-Hans"), "zh-CN");
        assert_eq!(target("es", "fr"), "es");
    }
}
