//! The recent playlists Windows lists when the taskbar icon is right-clicked.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use windows::core::{HSTRING, Interface, Result};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Lets this run write the list, which tests and demos must leave alone.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

/// Shows these playlists, each a URI and a name, under `title`. Writing the
/// list touches the disk, so it happens on a thread of its own.
pub fn show(title: String, playlists: Vec<(String, String)>) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("jump-list".into())
        .spawn(move || {
            // SAFETY: this thread owns the apartment and every object in it,
            // and `write` has dropped them all when it returns.
            unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                    return;
                }
                if let Err(error) = write(&title, &playlists) {
                    log::warn!("cannot list the playlists in the taskbar: {error}");
                }
                CoUninitialize();
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot list the playlists in the taskbar: {error}");
    }
}

/// What the taskbar runs for a playlist; `None` for anything that is not a
/// plain Spotify URI and could be read as more arguments.
fn arguments(uri: &str) -> Option<String> {
    let plain = uri.starts_with("spotify:playlist:")
        && uri.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == ':');
    plain.then(|| format!("--play-or-open {uri}"))
}

unsafe fn write(title: &str, playlists: &[(String, String)]) -> Result<()> {
    unsafe {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if playlists.is_empty() {
            return list.DeleteList(None);
        }
        let program = HSTRING::from(std::env::current_exe().unwrap_or_default().as_path());
        let mut slots = 0;
        // Windows refuses a list that puts back what the user just removed.
        let removed: IObjectArray = list.BeginList(&raw mut slots)?;
        let removed: Vec<String> = (0..removed.GetCount()?)
            .filter_map(|index| removed.GetAt::<IShellLinkW>(index).ok())
            .filter_map(|link| {
                let mut text = [0_u16; 1024];
                link.GetArguments(&mut text).ok()?;
                let end = text.iter().position(|unit| *unit == 0)?;
                Some(String::from_utf16_lossy(&text[..end]))
            })
            .collect();
        let items: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (uri, name) in playlists {
            let Some(arguments) = arguments(uri).filter(|item| !removed.contains(item)) else {
                continue;
            };
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&program)?;
            link.SetArguments(&HSTRING::from(arguments))?;
            link.SetIconLocation(&program, 0)?;
            let properties: IPropertyStore = link.cast()?;
            properties.SetValue(&PKEY_Title, &PROPVARIANT::from(name.as_str()))?;
            properties.Commit()?;
            items.AddObject(&link)?;
        }
        if items.GetCount()? > 0 {
            list.AppendCategory(&HSTRING::from(title), &items)?;
        }
        list.CommitList()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_playlist_uri_reaches_the_command_line() {
        assert_eq!(
            arguments("spotify:playlist:37i9dQZF1DX").as_deref(),
            Some("--play-or-open spotify:playlist:37i9dQZF1DX")
        );
        for uri in [
            "spotify:playlist:x --verbose",
            "spotify:playlist:x\"",
            "file:///c",
        ] {
            assert_eq!(arguments(uri), None);
        }
    }
}
