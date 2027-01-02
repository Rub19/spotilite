//! Where the singing is within a line of lyrics.
//!
//! Services nearly always time whole lines, so the syllables are worked out
//! from the spelling and share the line's time. How fast a song is sung
//! comes from all its lines, so a line before a solo is sung at the song's
//! own pace and then rests, rather than creeping through the solo.

use crate::lyrics::{Line, Lyrics};

/// A stretch of characters lit together, and the time it takes against the
/// others: a syllable, or the breath after a comma.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    chars: usize,
    weight: f32,
}

/// The last syllable of a line is held.
const HELD: f32 = 1.6;
/// The breath at a comma or a full stop.
const BREATH: f32 = 0.6;
/// How much slower than the song's pace a line may be sung.
const SLOWEST: f32 = 1.35;
/// A silence worth its own line, with the dots of the band playing on.
const BREAK_MS: u32 = 5_000;

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn is_vowel(c: char) -> bool {
    matches!(
        lower(c),
        'a' | 'e' | 'i' | 'o' | 'u' | 'y'
            | 'à'..='æ' | 'è'..='ï' | 'ò'..='ö' | 'ø'..='ý' | 'ÿ' | 'œ'
            | 'ā' | 'ă' | 'ą' | 'ē' | 'ė' | 'ę' | 'ě' | 'ī' | 'į' | 'ı'
            | 'ō' | 'ő' | 'ū' | 'ů' | 'ű' | 'ư' | 'ơ' | 'ạ'..='ỹ'
            | 'α' | 'ε' | 'η' | 'ι' | 'ο' | 'υ' | 'ω'
            | 'ά' | 'έ' | 'ή' | 'ί' | 'ό' | 'ύ' | 'ώ'
    ) || is_cyrillic_vowel(c)
}

fn is_cyrillic_vowel(c: char) -> bool {
    "аеёиоуыэюяіїє".contains(lower(c))
}

/// Scripts that write about a syllable a letter.
fn is_wide(c: char) -> bool {
    c > '\u{2e80}' && c.is_alphanumeric()
}

/// Kana that lengthen or bend the one before them.
fn is_small_kana(c: char) -> bool {
    "ゃゅょぁぃぅぇぉっャュョァィゥェォッー".contains(c)
}

/// Whether an `e` that ends a word stays silent, as in French and English
/// and hardly anywhere else, going by the commonest words of `lyrics`.
fn ends_silently(lyrics: &[Line]) -> bool {
    const SILENT: &[&str] = &[
        "the", "you", "and", "my", "to", "it", "of", "is", "that", "i'm", "je", "tu", "les", "des",
        "est", "pas", "une", "dans", "et", "moi", "toi", "c'est", "j'ai", "on", "le",
    ];
    const SPOKEN: &[&str] = &[
        "el", "los", "y", "por", "con", "yo", "mi", "una", "como", "il", "che", "non", "di", "sono",
        "per", "sei", "ich", "und", "du", "die", "der", "nicht", "das", "eu", "não", "você", "um",
        "meu", "het", "een", "ik", "och", "jag",
    ];
    let mut silent = 0;
    let mut spoken = 0;
    for word in lyrics.iter().flat_map(|line| line.text.split_whitespace()) {
        let word = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .replace('’', "'")
            .to_lowercase();
        silent += u32::from(SILENT.contains(&word.as_str()));
        spoken += u32::from(SPOKEN.contains(&word.as_str()));
    }
    silent > spoken
}

/// How many characters into `word` each of its syllables ends.
fn syllable_ends(word: &[char], silent_e: bool) -> Vec<usize> {
    let at = |index: usize| word.get(index).map(|c| lower(*c)).unwrap_or(' ');
    if word.iter().any(|c| is_wide(*c)) {
        return (1..=word.len())
            .filter(|&end| end == word.len() || (is_wide(word[end]) && !is_small_kana(word[end])))
            .collect();
    }
    if word.iter().all(char::is_ascii_digit) {
        return (1..=word.len()).collect();
    }
    // Each syllable's vowels, from their first to past their last.
    let mut vowels: Vec<(usize, usize)> = Vec::new();
    for index in 0..word.len() {
        let c = at(index);
        let before = if index == 0 { ' ' } else { at(index - 1) };
        let after = at(index + 1);
        let sounds = is_vowel(c)
            // The u of "que" and "langue" and the y of "voyage" are not.
            && !(c == 'u' && (before == 'q' || (before == 'g' && matches!(after, 'e' | 'i' | 'é' | 'è' | 'ê'))))
            && !(c == 'y' && is_vowel(before) && is_vowel(after));
        if !sounds {
            continue;
        }
        let joins = vowels.last().is_some_and(|&(_, end)| end == index)
            // "naïf", "poésie", "créer", "théâtre".
            && !matches!(c, 'ï' | 'ë')
            && !(matches!(c, 'é' | 'è') && matches!(before, 'a' | 'o' | 'é'))
            && !(before == 'é' && index + 1 < word.len() && !(c == 'e' && at(index + 1) == 's'))
            && !is_cyrillic_vowel(c);
        match vowels.last_mut() {
            Some((_, end)) if joins => *end = index + 1,
            _ => vowels.push((index, index + 1)),
        }
    }
    let letters = word.len();
    if vowels.is_empty() && letters > 3 && !word.iter().any(char::is_ascii) {
        // Arabic and Hebrew leave their vowels out: about one every two.
        return (1..=letters).filter(|end| end % 2 == 0 || *end == letters).collect();
    }
    // "rêve", "make", "roses", "loved", but "me", "little" and "wanted".
    if silent_e && vowels.len() > 1 {
        let &(first, end) = vowels.last().unwrap_or(&(0, 0));
        let tail: String = word[first..].iter().map(|c| lower(*c)).collect();
        let (before, further) = (at(first.saturating_sub(1)), at(first.saturating_sub(2)));
        let hissed = matches!(before, 's' | 'x' | 'z' | 'c' | 'g')
            || (before == 'h' && matches!(further, 'c' | 's'));
        let mute = end == first + 1
            && match tail.as_str() {
                "e" => !(before == 'l' && !is_vowel(further) && further != 'l'),
                "es" => !hissed,
                "ed" => !matches!(before, 't' | 'd'),
                _ => false,
            };
        if mute {
            vowels.pop();
        }
    }
    let mut ends: Vec<usize> = vowels
        .windows(2)
        .map(|pair| {
            let (end, next) = (pair[0].1, pair[1].0);
            // One consonant opens the next syllable; of several, the first
            // closes this one, unless the two are said as one.
            match next - end {
                0 | 1 => end,
                2 if matches!(at(end + 1), 'l' | 'r' | 'h') && !matches!(at(end), 'l' | 'r' | 'n') => end,
                _ => end + 1,
            }
        })
        .collect();
    ends.push(letters);
    ends
}

/// The parts of `text` from its `from`th character to before its `to`th.
fn parts(text: &str, from: usize, to: usize, silent_e: bool) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let chars: Vec<char> = text.chars().skip(from).take(to.saturating_sub(from)).collect();
    let is_letter = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
    let mut at = 0;
    while at < chars.len() {
        let end = chars[at..]
            .iter()
            .position(|c| !is_letter(*c))
            .map_or(chars.len(), |length| at + length);
        if end > at && chars[at..end].iter().any(|c| c.is_alphanumeric()) {
            let mut start = 0;
            for end in syllable_ends(&chars[at..end], silent_e) {
                parts.push(Part { chars: end - start, weight: 1.0 });
                start = end;
            }
            at = end;
            continue;
        }
        // What lies between words passes at once, with a breath at a pause.
        let end = end.max(at + 1);
        let breath = chars[at..end]
            .iter()
            .any(|c| matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '…' | '،' | '、' | '。'));
        parts.push(Part {
            chars: end - at,
            weight: if breath && end < chars.len() { BREATH } else { 0.0 },
        });
        at = end;
    }
    if let Some(last) = parts.iter_mut().rev().find(|part| part.weight >= 1.0) {
        last.weight = HELD;
    }
    parts
}

fn weight(parts: &[Part]) -> f32 {
    parts.iter().map(|part| part.weight).sum()
}

/// How many characters are lit `fraction` of the way through `parts`. A
/// syllable lights up and holds, so that each is seen on its own.
fn lit(parts: &[Part], fraction: f32) -> f32 {
    let all: usize = parts.iter().map(|part| part.chars).sum();
    if fraction >= 1.0 || weight(parts) <= 0.0 {
        return all as f32 * fraction.clamp(0.0, 1.0);
    }
    let mut left = weight(parts) * fraction.max(0.0);
    let mut chars = 0.0;
    for part in parts {
        if part.weight > 0.0 && left < part.weight {
            let t = (left / part.weight / 0.8).min(1.0);
            return chars + part.chars as f32 * t * (2.0 - t);
        }
        left -= part.weight;
        chars += part.chars as f32;
    }
    all as f32
}

impl Lyrics {
    /// Works out how the song is sung and gives its long silences a line of
    /// their own. Once for each song, when its lyrics arrive.
    pub fn prepare(&mut self) {
        if !self.synced || self.pace_ms != 0 {
            return;
        }
        self.silent_e = ends_silently(&self.lines);
        let mut paces: Vec<u32> = self
            .lines
            .windows(2)
            .filter(|pair| !pair[0].text.is_empty())
            .filter_map(|pair| {
                let gap = pair[1].at_ms?.checked_sub(pair[0].at_ms?)?;
                let sung = weight(&parts(&pair[0].text, 0, usize::MAX, self.silent_e));
                (gap > 0 && sung > 0.0).then_some((gap as f32 / sung) as u32)
            })
            .collect();
        paces.sort_unstable();
        self.pace_ms = paces.get(paces.len() / 2).copied().unwrap_or(330).clamp(90, 800);

        let mut lines = Vec::with_capacity(self.lines.len());
        for (index, line) in self.lines.iter().enumerate() {
            // Two silences in a row are one.
            if line.text.is_empty() && lines.last().is_some_and(|last: &Line| last.text.is_empty()) {
                continue;
            }
            lines.push(line.clone());
            let next = self.lines.get(index + 1).and_then(|next| next.at_ms);
            if let (Some(at), Some(next)) = (line.at_ms, next)
                && !line.text.is_empty()
                && !self.lines[index + 1].text.is_empty()
            {
                let done = at + self.longest_ms(line) + 600;
                if done + BREAK_MS <= next {
                    lines.push(Line { at_ms: Some(done), ..Line::default() });
                }
            }
        }
        self.lines = lines;
    }

    /// The longest `line` takes to sing at the song's pace.
    fn longest_ms(&self, line: &Line) -> u32 {
        if let (Some((last, from)), Some(at)) = (line.marks.last(), line.at_ms) {
            let ended = *from as usize >= line.text.chars().count();
            return last.saturating_sub(at) + if ended { 0 } else { self.pace_ms * 2 };
        }
        let sung = weight(&parts(&line.text, 0, usize::MAX, self.silent_e));
        ((sung * self.pace_ms as f32 * SLOWEST) as u32).max(500)
    }

    /// How far line `index` is sung at `position_ms`: how much of its time
    /// has passed, 1 once nothing in it moves any more, and how many of its
    /// characters are lit.
    pub fn sung(&self, index: usize, position_ms: u32, duration_ms: u32) -> (f32, f32) {
        let Some(line) = self.lines.get(index) else {
            return (1.0, 0.0);
        };
        let all = line.text.chars().count();
        let Some(start) = line.at_ms else {
            return (1.0, all as f32);
        };
        let end = self.lines[index + 1..]
            .iter()
            .find_map(|line| line.at_ms)
            .unwrap_or(duration_ms.max(start + 1));
        // Done a little before the words that follow.
        let mut span = (end.saturating_sub(start) as f32 * 0.92).max(1.0);
        if line.text.is_empty() {
            span = end.saturating_sub(start).max(1) as f32;
        } else if self.pace_ms > 0 {
            let longest = self.longest_ms(line).max(1) as f32;
            // Words with times of their own may run right up to the next.
            let room = if line.marks.is_empty() { span } else { end.saturating_sub(start).max(1) as f32 };
            span = room.min(longest);
        }
        let progress = (position_ms.saturating_sub(start) as f32 / span).clamp(0.0, 1.0);
        let Some(first) = line.marks.first() else {
            return (progress, lit(&parts(&line.text, 0, all, self.silent_e), progress));
        };
        // The service timed the words themselves.
        if progress >= 1.0 || position_ms < first.0 {
            return (progress, if progress >= 1.0 { all as f32 } else { 0.0 });
        }
        let at = line.marks.partition_point(|mark| mark.0 <= position_ms).max(1) - 1;
        let (from_ms, from) = line.marks[at];
        let (to_ms, to) = line
            .marks
            .get(at + 1)
            .copied()
            .unwrap_or(((start as f32 + span) as u32, all as u32));
        let word = parts(&line.text, from as usize, to as usize, self.silent_e);
        // A word is not held through the silence that follows it.
        let held = weight(&word) * self.pace_ms.max(90) as f32 * 2.5;
        let time = (to_ms.saturating_sub(from_ms).max(1) as f32).min(held.max(1.0));
        let through = (position_ms - from_ms) as f32 / time;
        (progress, from as f32 + lit(&word, through.min(1.0)))
    }

    /// How long after `position_ms` line `index` is seen to fill further,
    /// looked for every `step` milliseconds: one step while it fills, more
    /// while a syllable is held or the singer breathes.
    pub fn still_ms(&self, index: usize, position_ms: u32, duration_ms: u32, step: u32) -> u32 {
        const LONGEST_MS: u32 = 500;
        let lit = |position| self.sung(index, position, duration_ms).1;
        let now = lit(position_ms);
        let step = step.max(1);
        let mut wait = step;
        while wait < LONGEST_MS && lit(position_ms.saturating_add(wait)) == now {
            wait += step;
        }
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str, silent_e: bool) -> String {
        let mut chars = text.chars();
        parts(text, 0, usize::MAX, silent_e)
            .iter()
            .map(|part| chars.by_ref().take(part.chars).collect::<String>())
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn words_part_where_they_are_sung() {
        for (word, wanted) in [
            ("banana", "ba|na|na"),
            ("merveilleux", "mer|veil|leux"),
            ("rêve", "rêve"),
            ("make", "make"),
            ("the", "the"),
            ("little", "lit|tle"),
            ("loved", "loved"),
            ("wanted", "wan|ted"),
            ("poésie", "po|é|sie"),
            ("naïf", "na|ïf"),
            ("aimée", "ai|mée"),
            ("créer", "cré|er"),
            ("voyage", "vo|yage"),
            ("langue", "langue"),
            ("qu'elle", "qu'elle"),
            ("you're", "you're"),
            ("don't", "don't"),
            ("hmm", "hmm"),
            ("apprendre", "ap|prendre"),
            ("Привет", "При|вет"),
            ("さくら", "さ|く|ら"),
            ("きょう", "きょ|う"),
        ] {
            assert_eq!(split(word, true), wanted, "{word}");
        }
        // A final e is said in Spanish, Italian and German.
        assert_eq!(split("noche", false), "no|che");
    }

    #[test]
    fn every_character_belongs_to_one_part() {
        for text in ["", " ", "Oh, oh… (yeah)!", "L’été — 24 h", "你好, world", "مرحبا بالعالم", "e\u{301}te\u{301}", "👩‍🎤 la la"] {
            for silent_e in [false, true] {
                let parts = parts(text, 0, usize::MAX, silent_e);
                assert_eq!(parts.iter().map(|part| part.chars).sum::<usize>(), text.chars().count(), "{text}");
                let mut last = 0.0;
                for step in 0..=100 {
                    let now = lit(&parts, step as f32 / 100.0);
                    assert!(now >= last, "{text} goes back");
                    last = now;
                }
                assert_eq!(last, text.chars().count() as f32);
            }
        }
    }

    fn song(text: &str) -> Lyrics {
        let mut lyrics = crate::lyrics::from_text(text).unwrap();
        lyrics.prepare();
        lyrics
    }

    #[test]
    fn a_line_before_a_solo_keeps_the_songs_pace() {
        let lyrics = song("[00:10]la la la la\n[00:12]la la la la\n[00:14]la la la la\n[00:16]la la la la\n[00:56]la la la la");
        // The solo has its own line, and the last words are long done.
        assert_eq!(lyrics.lines.len(), 6);
        assert!(lyrics.lines[4].text.is_empty());
        assert_eq!(lyrics.sung(3, 19_000, 90_000), (1.0, 11.0));
        // So are the song's last ones, with half a minute left.
        assert_eq!(lyrics.sung(5, 59_000, 90_000).0, 1.0);
        // Silence fills to the very end: it counts the singers in.
        assert!(lyrics.sung(4, 55_000, 90_000).0 < 1.0);
        let again = lyrics.clone();
        let mut twice = lyrics;
        twice.prepare();
        assert_eq!(twice, again);
    }

    #[test]
    fn words_timed_by_the_service_are_followed() {
        let lyrics = song("[00:10.00]<00:10.00>One <00:13.00>two <00:13.50>three\n[00:15]Next");
        assert_eq!(lyrics.lines[0].text, "One two three");
        // "One" is not drawn out over its three seconds.
        assert_eq!(lyrics.sung(0, 12_900, 60_000).1, 3.0);
        assert_eq!(lyrics.sung(0, 13_050, 60_000).1.floor(), 4.0);
        assert_eq!(lyrics.sung(0, 13_500, 60_000).1, 8.0);
        assert_eq!(lyrics.sung(0, 14_990, 60_000).1, 13.0);
    }

    #[test]
    fn a_held_word_needs_no_frames_until_the_next() {
        let lyrics = song("[00:10.00]<00:10.00>One <00:13.00>two <00:13.50>three\n[00:15]Next");
        // It fills at first, a step at a time.
        assert_eq!(lyrics.still_ms(0, 10_050, 60_000, 33), 33);
        // Then "One" is held until "two" starts at 13 s.
        let wait = lyrics.still_ms(0, 12_800, 60_000, 33);
        assert!((200..=233).contains(&wait), "{wait}");
    }

    #[test]
    fn the_language_decides_about_the_final_e() {
        assert!(song("[00:01]Je rêve et tu danses\n[00:03]C'est la vie").silent_e);
        assert!(!song("[00:01]Por la noche yo bailo\n[00:03]Con una rosa").silent_e);
    }
}
