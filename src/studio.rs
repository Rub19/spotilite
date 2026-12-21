//! The theme being made in the Theme Studio, and its file.
//!
//! The listener picks six colours; the shades between them follow. A file
//! names every colour, so it looks the same whatever the app's defaults are.

use std::path::Path;

use egui::Color32;

use crate::theme::{CustomTheme, Palette};

/// The largest theme file read, as the themes folder's own limit.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// The colours the studio offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Background,
    Panels,
    Cards,
    Text,
    SecondaryText,
    Accent,
}

impl Role {
    pub const ALL: [Self; 6] = [
        Self::Background,
        Self::Panels,
        Self::Cards,
        Self::Text,
        Self::SecondaryText,
        Self::Accent,
    ];

    pub fn get(self, palette: &Palette) -> Color32 {
        match self {
            Self::Background => palette.window,
            Self::Panels => palette.panel,
            Self::Cards => palette.surface,
            Self::Text => palette.text,
            Self::SecondaryText => palette.secondary,
            Self::Accent => palette.accent,
        }
    }

    /// Sets the colour and the shades that follow it.
    pub fn set(self, palette: &mut Palette, color: Color32) {
        match self {
            Self::Background => palette.window = color,
            Self::Panels => palette.panel = color,
            Self::Cards => palette.surface = color,
            Self::Text => palette.text = color,
            Self::SecondaryText => palette.secondary = color,
            Self::Accent => {
                palette.accent = color;
                let toward = if palette.dark {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                };
                palette.accent_hover = color.lerp_to_gamma(toward, 0.15);
                let ink = Color32::from_rgb(0x0a, 0x0c, 0x10);
                palette.on_accent = if contrast(ink, color) >= contrast(Color32::WHITE, color) {
                    ink
                } else {
                    Color32::WHITE
                };
            }
        }
        let Palette { text, surface, .. } = *palette;
        if matches!(self, Self::Cards | Self::Text) {
            palette.surface_hover = surface.lerp_to_gamma(text, 0.05);
            palette.surface_active = surface.lerp_to_gamma(text, 0.1);
            palette.outline = surface.lerp_to_gamma(text, 0.08);
        }
        if matches!(self, Self::Background | Self::Panels | Self::Text) {
            palette.overlay = if palette.dark {
                palette.window.lerp_to_gamma(text, 0.08)
            } else {
                palette.panel
            };
        }
        if matches!(self, Self::Background | Self::SecondaryText) {
            palette.dim = palette.secondary.lerp_to_gamma(palette.window, 0.35);
        }
    }
}

pub struct Studio {
    pub name: String,
    pub draft: Palette,
    /// What Reset goes back to.
    start: Palette,
    /// The listener's own file being edited, which Save may replace.
    source: Option<String>,
}

/// Whether `filename` is a user-created theme file in the themes folder
/// (never built-in presets or Omarchy).
pub fn is_user_theme(filename: &str) -> bool {
    filename != fastframe_theme::omarchy::FILENAME
        && !fastframe_theme::presets::contains(filename)
        && !filename.is_empty()
        && !filename.contains(['/', '\\'])
        && filename.ends_with(".json")
}

/// Deletes a user-created theme file from `directory`.
pub fn delete_theme_file(directory: &Path, filename: &str) -> Result<(), String> {
    if !is_user_theme(filename) {
        return Err("Built-in themes cannot be deleted.".into());
    }
    std::fs::remove_file(directory.join(filename)).map_err(|error| error.to_string())
}

/// Why a theme cannot be saved under its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Invalid,
    Taken,
}

impl Studio {
    /// Starts from the palette on screen. A shared or built-in one gets a new
    /// name, so it is never overwritten; the listener's own file is edited.
    pub fn new(palette: Palette, filename: Option<&str>, new_name: &str) -> Self {
        let own = filename.filter(|name| {
            *name != fastframe_theme::omarchy::FILENAME && !fastframe_theme::presets::contains(name)
        });
        Self {
            name: own.map_or(new_name, fastframe_theme::display_name).into(),
            draft: palette,
            start: palette,
            source: own.map(str::to_owned),
        }
    }

    pub fn reset(&mut self) {
        self.draft = self.start;
    }

    pub fn changed(&self) -> bool {
        self.draft != self.start
    }

    /// Swaps to the built-in dark or light shades, keeping the accent.
    pub fn set_dark(&mut self, dark: bool) {
        if self.draft.dark == dark {
            return;
        }
        let accent = self.draft.accent;
        self.draft = if dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        Role::Accent.set(&mut self.draft, accent);
    }

    pub fn filename(&self) -> String {
        format!("{}.json", self.name.trim())
    }

    /// Whether the name can be used, without replacing any file but the one
    /// being edited.
    pub fn name_problem(&self, directory: &Path) -> Option<NameProblem> {
        let name = self.name.trim();
        if name.is_empty() {
            return Some(NameProblem::Empty);
        }
        // Windows keeps device names for itself, whatever the extension.
        let device = name.split('.').next().unwrap_or(name).trim_end();
        let device = device.to_ascii_lowercase();
        let port = ["com", "lpt"].iter().any(|port| {
            device
                .strip_prefix(port)
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        });
        if port
            || ["con", "prn", "aux", "nul", "omarchy"].contains(&device.as_str())
            || name.starts_with('.')
            || name.chars().count() > 60
            || name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        {
            return Some(NameProblem::Invalid);
        }
        let filename = self.filename();
        // The file being edited, under another case, is still that file.
        let same = self
            .source
            .as_deref()
            .is_some_and(|source| source.eq_ignore_ascii_case(&filename));
        (!same && directory.join(&filename).exists()).then_some(NameProblem::Taken)
    }

    /// Writes the theme into the themes folder.
    pub fn save(&self, directory: &Path) -> std::io::Result<CustomTheme> {
        if self.name_problem(directory).is_some() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        std::fs::create_dir_all(directory)?;
        let filename = self.filename();
        // Written aside first: a full disk must not empty the old theme.
        let temporary = directory.join(format!("{filename}.tmp"));
        std::fs::write(&temporary, to_file(&self.draft))
            .and_then(|()| std::fs::rename(&temporary, directory.join(&filename)))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&temporary);
            })?;
        Ok(CustomTheme {
            filename,
            palette: self.draft,
        })
    }
}

/// `#rrggbb`, with the alpha appended when the colour is see-through.
pub fn hex(color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

/// Reads a typed opaque colour, with or without its `#`.
pub fn parse_hex(text: &str) -> Option<Color32> {
    let digits = text.trim().trim_start_matches('#');
    (digits.len() == 6)
        .then(|| fastframe_theme::parse_color(&format!("#{digits}")))
        .flatten()
}

/// The palette as a theme file.
pub fn to_file(palette: &Palette) -> String {
    let colors: std::collections::BTreeMap<_, _> = [
        ("window", palette.window),
        ("panel", palette.panel),
        ("surface", palette.surface),
        ("surface_hover", palette.surface_hover),
        ("surface_active", palette.surface_active),
        ("outline", palette.outline),
        ("text", palette.text),
        ("secondary", palette.secondary),
        ("dim", palette.dim),
        ("accent", palette.accent),
        ("accent_hover", palette.accent_hover),
        ("on_accent", palette.on_accent),
        ("danger", palette.danger),
        ("warning", palette.warning),
        ("overlay", palette.overlay),
        ("shadow", palette.shadow),
        ("tint", palette.tint),
    ]
    .into_iter()
    .map(|(name, color)| (name, hex(color)))
    .collect();
    let file = serde_json::json!({
        "base": if palette.dark { "dark" } else { "light" },
        "colors": colors,
    });
    format!("{file:#}\n")
}

/// Reads a theme file picked anywhere: its name and colours.
pub fn read(path: &Path) -> Result<(String, Palette), String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text))
        .map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err("theme exceeds the 64 KiB file limit".into());
    }
    let palette = fastframe_theme::parse_palette(text.trim_start_matches('\u{feff}'))?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok((name.into_owned(), palette))
}

/// The WCAG contrast ratio of two opaque colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |color: Color32| {
        let color = egui::Rgba::from(color);
        0.2126 * color.r() + 0.7152 * color.g() + 0.0722 * color.b()
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_file_reads_back_the_same() {
        for mut palette in [Palette::dark(), Palette::light()] {
            Role::Accent.set(&mut palette, Color32::from_rgb(140, 63, 165));
            Role::Background.set(&mut palette, Color32::from_rgb(20, 10, 30));
            assert_eq!(
                fastframe_theme::parse_palette::<Palette>(&to_file(&palette)),
                Ok(palette)
            );
        }
    }

    #[test]
    fn text_on_the_accent_stays_readable() {
        for accent in [Color32::YELLOW, Color32::DARK_BLUE, Color32::GRAY] {
            let mut palette = Palette::dark();
            Role::Accent.set(&mut palette, accent);
            assert!(contrast(palette.on_accent, accent) >= 4.5);
        }
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.1);
    }

    #[test]
    fn saving_replaces_only_the_theme_being_edited() {
        let directory =
            std::env::temp_dir().join(format!("spotilite-studio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let mut studio = Studio::new(Palette::dark(), None, "Night");
        let saved = studio.save(&directory).unwrap();
        assert_eq!(saved.filename, "Night.json");
        assert_eq!(studio.name_problem(&directory), Some(NameProblem::Taken));
        assert!(studio.save(&directory).is_err());

        let mut own = Studio::new(Palette::light(), Some("Night.json"), "x");
        assert_eq!(own.name, "Night");
        own.save(&directory).unwrap();
        assert_eq!(
            read(&directory.join("Night.json")).unwrap(),
            ("Night".into(), Palette::light())
        );
        for name in ["../up", "CON", "com1", "omarchy", ".x", "a:b"] {
            own.name = name.into();
            assert_eq!(
                own.name_problem(&directory),
                Some(NameProblem::Invalid),
                "{name}"
            );
        }
        // A shared palette is copied, never overwritten.
        let preset = Studio::new(Palette::dark(), Some("Nord.json"), "Mine");
        assert_eq!((preset.name.as_str(), &preset.source), ("Mine", &None));
        studio.name = " ".into();
        assert_eq!(studio.name_problem(&directory), Some(NameProblem::Empty));
        assert!(is_user_theme(&saved.filename));
        assert!(!is_user_theme(fastframe_theme::omarchy::FILENAME));
        delete_theme_file(&directory, &saved.filename).unwrap();
        assert!(!directory.join(&saved.filename).exists());
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
