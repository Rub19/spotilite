//! Pure helpers for exporting playlists and finding duplicate tracks.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use serde::Serialize;

use crate::api::models::{PlayableItem, PlaylistItem};
use crate::session_reads::RemovedRow;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlaylistExportRow {
    pub position: u32,
    pub title: String,
    pub artists: String,
    pub album: String,
    pub duration_ms: u32,
    pub uri: String,
    pub url: String,
    pub added_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistExportFormat {
    M3u8,
    Csv,
    Json,
    Txt,
}

impl PlaylistExportFormat {
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref()
        {
            Some("csv") => Self::Csv,
            Some("json") => Self::Json,
            Some("txt") => Self::Txt,
            _ => Self::M3u8,
        }
    }
}

pub fn sanitize_export_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "playlist".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn spotify_web_url(uri: &str) -> String {
    let mut parts = uri.split(':');
    if let (Some("spotify"), Some(kind), Some(id), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
        && !id.is_empty()
        && matches!(kind, "track" | "episode" | "album" | "playlist" | "artist" | "show")
    {
        return format!("https://open.spotify.com/{kind}/{id}");
    }
    uri.to_string()
}

pub fn export_rows_from_playlist_items(
    items: &[PlaylistItem],
    base_offset: u32,
) -> Vec<PlaylistExportRow> {
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, row)| {
            let item = row.playable()?;
            let album = match item {
                PlayableItem::Track(track) => track
                    .album
                    .as_ref()
                    .map(|album| album.name.clone())
                    .unwrap_or_default(),
                PlayableItem::Episode(episode) => episode
                    .show
                    .as_ref()
                    .map(|show| show.name.clone())
                    .unwrap_or_default(),
            };
            let uri = item.uri().to_string();
            let url = spotify_web_url(&uri);
            Some(PlaylistExportRow {
                position: base_offset + idx as u32 + 1,
                title: item.name().to_string(),
                artists: item.subtitle(),
                album,
                duration_ms: item.duration_ms(),
                uri,
                url,
                added_at: row.added_at.clone().unwrap_or_default(),
            })
        })
        .collect()
}

pub fn format_playlist_export(
    playlist_name: &str,
    rows: &[PlaylistExportRow],
    format: PlaylistExportFormat,
) -> String {
    match format {
        PlaylistExportFormat::M3u8 => {
            let mut out = String::from("#EXTM3U\n");
            let single_line_name = playlist_name.replace(['\r', '\n'], " ");
            out.push_str(&format!("#PLAYLIST:{single_line_name}\n"));
            for row in rows {
                let secs = row.duration_ms / 1000;
                let artist = row.artists.replace(['\r', '\n'], " ");
                let title = row.title.replace(['\r', '\n'], " ");
                let label = if artist.is_empty() {
                    title
                } else {
                    format!("{artist} - {title}")
                };
                out.push_str(&format!("#EXTINF:{secs},{label}\n"));
                let target = if row.url.is_empty() { &row.uri } else { &row.url };
                out.push_str(target);
                out.push('\n');
            }
            out
        }
        PlaylistExportFormat::Csv => {
            let mut out = String::from("Position,Title,Artists,Album,Duration,URI,URL,Added At\n");
            for row in rows {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    row.position,
                    csv_escape(&row.title),
                    csv_escape(&row.artists),
                    csv_escape(&row.album),
                    format_duration_ms(row.duration_ms),
                    csv_escape(&row.uri),
                    csv_escape(&row.url),
                    csv_escape(&row.added_at),
                ));
            }
            out
        }
        PlaylistExportFormat::Json => {
            #[derive(Serialize)]
            struct Payload<'a> {
                name: &'a str,
                count: usize,
                tracks: &'a [PlaylistExportRow],
            }
            serde_json::to_string_pretty(&Payload {
                name: playlist_name,
                count: rows.len(),
                tracks: rows,
            })
            .unwrap_or_else(|_| "{}".to_string())
        }
        PlaylistExportFormat::Txt => {
            let mut out = format!("{playlist_name}\n");
            for row in rows {
                let duration = format_duration_ms(row.duration_ms);
                if row.artists.is_empty() {
                    out.push_str(&format!(
                        "{}. {} ({duration}) — {}\n",
                        row.position, row.title, row.url
                    ));
                } else {
                    out.push_str(&format!(
                        "{}. {} - {} ({duration}) — {}\n",
                        row.position, row.artists, row.title, row.url
                    ));
                }
            }
            out
        }
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn format_duration_ms(duration_ms: u32) -> String {
    let total_secs = duration_ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicateKind {
    Exact,
    Similar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistDuplicateGroup {
    pub title: String,
    pub artists: String,
    pub kind: DuplicateKind,
    /// 1-based positions inside the playlist.
    pub positions: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateReport {
    pub playlist_id: String,
    pub playlist_name: String,
    pub editable: bool,
    pub groups: Vec<PlaylistDuplicateGroup>,
    pub exact_removals: Vec<RemovedRow>,
    pub exact_count: usize,
    pub similar_count: usize,
    pub scanned_count: usize,
    pub complete: bool,
}

pub fn find_duplicates(
    playlist_id: String,
    playlist_name: String,
    editable: bool,
    items: &[PlaylistItem],
    base_offset: u32,
    complete: bool,
) -> DuplicateReport {
    let mut by_uri: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_signature: HashMap<(String, String), Vec<usize>> = HashMap::new();

    for (idx, row) in items.iter().enumerate() {
        let Some(item) = row.playable() else { continue };
        let uri = item.uri();
        if !uri.is_empty() {
            by_uri.entry(uri.to_string()).or_default().push(idx);
        }
        let title_key = normalize_key(item.name());
        let artist_key = normalize_key(&item.subtitle());
        if !title_key.is_empty() {
            by_signature
                .entry((title_key, artist_key))
                .or_default()
                .push(idx);
        }
    }

    let mut groups = Vec::new();
    let mut exact_removals = Vec::new();
    let mut exact_indices: BTreeSet<usize> = BTreeSet::new();
    let mut exact_count = 0usize;

    let mut uri_groups: Vec<Vec<usize>> = by_uri
        .into_values()
        .filter(|indices| indices.len() > 1)
        .collect();
    uri_groups.sort_by_key(|indices| indices[0]);

    for indices in uri_groups {
        let first = indices[0];
        let Some(item) = items[first].playable() else {
            continue;
        };
        let uri = item.uri().to_string();
        let positions: Vec<u32> = indices
            .iter()
            .map(|idx| base_offset + *idx as u32 + 1)
            .collect();
        exact_count += indices.len() - 1;
        for (copy_idx, &idx) in indices.iter().enumerate().skip(1) {
            exact_indices.insert(idx);
            if base_offset == 0 {
                exact_removals.push(RemovedRow {
                    uri: uri.clone(),
                    position: idx as u32,
                    copy: copy_idx as u32,
                });
            }
        }
        exact_indices.insert(first);
        groups.push(PlaylistDuplicateGroup {
            title: item.name().to_string(),
            artists: item.subtitle(),
            kind: DuplicateKind::Exact,
            positions,
        });
    }

    let mut similar_groups: Vec<Vec<usize>> = Vec::new();
    for indices in by_signature.into_values() {
        if indices.len() <= 1 {
            continue;
        }
        // Only flag as "similar" if there is more than one distinct URI and
        // track durations are within 3 seconds of the first match.
        let Some(first_item) = items[indices[0]].playable() else {
            continue;
        };
        let first_uri = first_item.uri();
        let first_dur = first_item.duration_ms();
        let distinct_uris = indices.iter().any(|&idx| {
            items[idx]
                .playable()
                .is_some_and(|item| item.uri() != first_uri)
        });
        if !distinct_uris {
            continue;
        }
        let matching_dur: Vec<usize> = indices
            .into_iter()
            .filter(|&idx| {
                items[idx]
                    .playable()
                    .is_some_and(|item| item.duration_ms().abs_diff(first_dur) <= 3000)
            })
            .collect();
        if matching_dur.len() > 1
            && matching_dur
                .iter()
                .any(|&idx| items[idx].playable().is_some_and(|i| i.uri() != first_uri))
        {
            similar_groups.push(matching_dur);
        }
    }
    similar_groups.sort_by_key(|indices| indices[0]);

    let mut similar_count = 0usize;
    for indices in similar_groups {
        let Some(item) = items[indices[0]].playable() else {
            continue;
        };
        let positions: Vec<u32> = indices
            .iter()
            .map(|idx| base_offset + *idx as u32 + 1)
            .collect();
        similar_count += indices.len() - 1;
        groups.push(PlaylistDuplicateGroup {
            title: item.name().to_string(),
            artists: item.subtitle(),
            kind: DuplicateKind::Similar,
            positions,
        });
    }

    groups.sort_by_key(|g| g.positions.first().copied().unwrap_or(u32::MAX));

    DuplicateReport {
        playlist_id,
        playlist_name,
        editable: editable && base_offset == 0,
        groups,
        exact_removals,
        exact_count,
        similar_count,
        scanned_count: items.len(),
        complete,
    }
}

fn normalize_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{Album, ArtistRef, Track};

    fn playlist_track(uri: &str, name: &str, artist: &str, duration_ms: u32) -> PlaylistItem {
        PlaylistItem {
            added_at: Some("2026-01-10T12:00:00Z".to_string()),
            added_by: None,
            is_local: false,
            item: Some(PlayableItem::Track(Track {
                id: uri.rsplit(':').next().map(str::to_string),
                uri: uri.to_string(),
                name: name.to_string(),
                artists: vec![ArtistRef {
                    id: None,
                    name: artist.to_string(),
                    uri: None,
                }],
                album: Some(Album {
                    id: "alb1".to_string(),
                    name: "Test Album".to_string(),
                    uri: "spotify:album:alb1".to_string(),
                    ..Default::default()
                }),
                duration_ms,
                ..Default::default()
            })),
            track: None,
        }
    }

    #[test]
    fn export_formats_m3u8_csv_and_json() {
        let items = vec![playlist_track(
            "spotify:track:123",
            "Hello, \"World\"",
            "Artist A",
            195_000,
        )];
        let rows = export_rows_from_playlist_items(&items, 0);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].url, "https://open.spotify.com/track/123");

        let m3u8 = format_playlist_export("My Mix", &rows, PlaylistExportFormat::M3u8);
        assert!(m3u8.contains("#EXTM3U"));
        assert!(m3u8.contains("#EXTINF:195,Artist A - Hello, \"World\""));
        assert!(m3u8.contains("https://open.spotify.com/track/123"));

        let csv = format_playlist_export("My Mix", &rows, PlaylistExportFormat::Csv);
        assert!(csv.contains("\"Hello, \"\"World\"\"\""));

        let json = format_playlist_export("My Mix", &rows, PlaylistExportFormat::Json);
        assert!(json.contains("\"name\": \"My Mix\""));
        assert!(json.contains("\"count\": 1"));
    }

    #[test]
    fn find_duplicates_separates_exact_and_similar() {
        let items = vec![
            playlist_track("spotify:track:aaa", "Midnight", "Nova", 200_000),
            playlist_track("spotify:track:bbb", "Sunrise", "Solar", 180_000),
            playlist_track("spotify:track:aaa", "Midnight", "Nova", 200_000),
            playlist_track("spotify:track:ccc", "Sunrise", "Solar", 181_500),
        ];

        let report = find_duplicates(
            "pl1".to_string(),
            "Roadtrip".to_string(),
            true,
            &items,
            0,
            true,
        );
        assert_eq!(report.exact_count, 1);
        assert_eq!(report.similar_count, 1);
        assert_eq!(report.groups.len(), 2);
        assert_eq!(report.exact_removals.len(), 1);
        assert_eq!(report.exact_removals[0].uri, "spotify:track:aaa");
        assert_eq!(report.exact_removals[0].position, 2);
        assert_eq!(report.exact_removals[0].copy, 1);
    }

    #[test]
    fn sanitize_export_filename_replaces_windows_reserved_chars() {
        assert_eq!(sanitize_export_filename("Top: 2026 / Hits?"), "Top_ 2026 _ Hits_");
        assert_eq!(sanitize_export_filename("   ...  "), "playlist");
    }
}
