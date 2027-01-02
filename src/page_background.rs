//! What lies behind the pages: nothing, the playing song's cover blurred, or
//! a picture of the person's own.
//!
//! Their picture is copied, no larger than a window needs, next to the
//! settings, so it stays when the original moves and the app never holds a
//! full-size photograph. The original is only read.

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The longest side kept of a picture: sharp enough dimmed behind a page, and
/// at most 6.5 MB on the graphics card.
const SIDE: u32 = 1280;
/// The largest file read, well past any photograph.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// How much of the blurred cover and of a picture shows through the window's
/// own colour. Text has to read over the brightest of them.
pub const COVER_SHOWN: f32 = 0.28;
pub const PICTURE_SHOWN: f32 = 0.24;

/// Copies the picture at `from` to `to`, upright and reduced.
pub fn import(from: &Path, to: &Path) -> Result<(), String> {
    use image::ImageDecoder;
    let told = |error: &dyn std::fmt::Display| error.to_string();
    let file = std::fs::File::open(from).map_err(|e| told(&e))?;
    if file.metadata().map_err(|e| told(&e))?.len() > MAX_BYTES {
        return Err("the file is larger than 64 MB".to_string());
    }
    let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| told(&e))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(400 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| told(&e))?;
    // A phone stores its photographs sideways and says so.
    let turned = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder).map_err(|e| told(&e))?;
    if picture.width().max(picture.height()) > SIDE {
        picture = picture.thumbnail(SIDE, SIDE);
    }
    picture.apply_orientation(turned);
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 88)
        .encode_image(&picture.to_rgb8())
        .map_err(|e| told(&e))?;
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|e| told(&e))?;
    }
    // Written beside it first, so a full disk leaves the last one whole.
    let draft = to.with_extension("tmp");
    std::fs::write(&draft, bytes)
        .and_then(|()| std::fs::rename(&draft, to))
        .map_err(|e| {
            let _ = std::fs::remove_file(&draft);
            told(&e)
        })
}

fn read(path: &Path) -> Option<egui::ColorImage> {
    let picture = image::open(path).ok()?.to_rgb8();
    Some(egui::ColorImage::from_rgb(
        [picture.width() as usize, picture.height() as usize],
        picture.as_raw(),
    ))
}

/// The person's picture on the graphics card. Dropping it frees it.
#[derive(Default)]
pub struct Picture {
    asked: bool,
    pending: Option<Receiver<Option<egui::ColorImage>>>,
    texture: Option<egui::TextureHandle>,
}

impl Picture {
    /// The picture at `path`, read once, away from the window's thread.
    /// `None` until it is there, and for good when there is none.
    pub fn texture(&mut self, ctx: &egui::Context, path: &Path) -> Option<&egui::TextureHandle> {
        if !self.asked {
            self.asked = true;
            let (tx, rx) = channel();
            self.pending = Some(rx);
            let (ctx, path) = (ctx.clone(), path.to_path_buf());
            std::thread::spawn(move || {
                let _ = tx.send(read(&path));
                ctx.request_repaint();
            });
        }
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(image) => {
                    self.texture = image.map(|image| {
                        ctx.load_texture("page-picture", image, egui::TextureOptions::LINEAR)
                    });
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => self.pending = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        self.texture.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("spotilite-picture-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_picture_is_copied_reduced_and_the_original_stays() {
        let folder = folder("reduced");
        let (from, to) = (folder.join("mine.png"), folder.join("kept/background.jpg"));
        image::RgbImage::from_pixel(2560, 1000, image::Rgb([200, 30, 30])).save(&from).unwrap();
        let before = std::fs::read(&from).unwrap();

        import(&from, &to).unwrap();

        assert_eq!(image::image_dimensions(&to).unwrap(), (1280, 500));
        assert_eq!(std::fs::read(&from).unwrap(), before);
        assert!(!to.with_extension("tmp").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_is_no_picture_leaves_the_last_one() {
        let folder = folder("broken");
        let (from, to) = (folder.join("notes.png"), folder.join("background.jpg"));
        std::fs::write(&from, b"not a picture").unwrap();
        std::fs::write(&to, b"the last one").unwrap();

        assert!(import(&from, &to).is_err());

        assert_eq!(std::fs::read(&to).unwrap(), b"the last one");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
