//! Customizable in-app shortcuts and Windows global hotkeys (working even in-game).

use std::sync::{Arc, Mutex};

use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, pgettext};

/// A serializable keyboard shortcut combination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl Default for KeyBinding {
    fn default() -> Self {
        Self {
            ctrl: false,
            alt: false,
            shift: false,
            key: String::new(),
        }
    }
}

impl KeyBinding {
    pub fn new(ctrl: bool, alt: bool, shift: bool, key: &str) -> Self {
        Self {
            ctrl,
            alt,
            shift,
            key: key.to_string(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.key.trim().is_empty()
    }

    pub fn to_egui(&self) -> Option<(Modifiers, Key)> {
        let key = parse_egui_key(&self.key)?;
        let mut mods = Modifiers::NONE;
        if self.ctrl {
            mods |= Modifiers::COMMAND;
        }
        if self.alt {
            mods |= Modifiers::ALT;
        }
        if self.shift {
            mods |= Modifiers::SHIFT;
        }
        Some((mods, key))
    }

    pub fn from_egui(modifiers: Modifiers, key: Key) -> Option<Self> {
        let name = egui_key_name(key)?;
        Some(Self {
            ctrl: modifiers.command || modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            key: name.to_string(),
        })
    }

    pub fn modifier_count(&self) -> u8 {
        self.ctrl as u8 + self.alt as u8 + self.shift as u8
    }

    pub fn display(&self, locale: Locale) -> String {
        if self.is_empty() {
            return String::from("—");
        }
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" });
        }
        if self.alt {
            parts.push(if cfg!(target_os = "macos") { "Option" } else { "Alt" });
        }
        if self.shift {
            parts.push("Shift");
        }
        let key = match self.key.as_str() {
            "Space" => pgettext(locale, "key", "Space"),
            key => pretty_key_name(key).into(),
        };
        parts.push(&key);
        parts.join("+")
    }

    #[cfg(windows)]
    pub fn to_win32(&self) -> Option<(u32, u32)> {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
        };
        let vk = win32_vk(&self.key)?;
        let mut mods = MOD_NOREPEAT;
        if self.ctrl {
            mods |= MOD_CONTROL;
        }
        if self.alt {
            mods |= MOD_ALT;
        }
        if self.shift {
            mods |= MOD_SHIFT;
        }
        self.allowed_globally().then_some((mods, vk))
    }

    /// Whether the whole system can give this combination up: a plain or
    /// shifted letter would be stolen from everything typed.
    pub fn allowed_globally(&self) -> bool {
        self.ctrl || self.alt || is_function_or_media_key(&self.key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutSlot {
    PlayPause,
    Previous,
    Next,
    SeekBack,
    SeekForward,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    Repeat,
    Lyrics,
    FullscreenLyrics,
    Queue,
    LikeTrack,
}

impl ShortcutSlot {
    pub const ALL: [Self; 14] = [
        Self::PlayPause,
        Self::Previous,
        Self::Next,
        Self::SeekBack,
        Self::SeekForward,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::Shuffle,
        Self::Repeat,
        Self::Lyrics,
        Self::FullscreenLyrics,
        Self::Queue,
        Self::LikeTrack,
    ];
}

/// Customizable in-app shortcuts, defaulting to Spotilite's standard bindings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutsConfig {
    pub play_pause: KeyBinding,
    pub previous: KeyBinding,
    pub next: KeyBinding,
    pub seek_back: KeyBinding,
    pub seek_forward: KeyBinding,
    pub volume_up: KeyBinding,
    pub volume_down: KeyBinding,
    pub mute: KeyBinding,
    pub shuffle: KeyBinding,
    pub repeat: KeyBinding,
    pub lyrics: KeyBinding,
    pub fullscreen_lyrics: KeyBinding,
    pub queue: KeyBinding,
    pub like_track: KeyBinding,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            play_pause: KeyBinding::new(false, false, false, "Space"),
            previous: KeyBinding::new(true, false, false, "ArrowLeft"),
            next: KeyBinding::new(true, false, false, "ArrowRight"),
            seek_back: KeyBinding::new(false, false, true, "ArrowLeft"),
            seek_forward: KeyBinding::new(false, false, true, "ArrowRight"),
            volume_up: KeyBinding::new(true, false, false, "ArrowUp"),
            volume_down: KeyBinding::new(true, false, false, "ArrowDown"),
            mute: KeyBinding::new(false, false, false, "M"),
            shuffle: KeyBinding::new(false, false, false, "S"),
            repeat: KeyBinding::new(false, false, false, "R"),
            lyrics: KeyBinding::new(false, false, false, "L"),
            fullscreen_lyrics: KeyBinding::new(false, false, false, "F"),
            queue: KeyBinding::new(false, false, false, "Q"),
            like_track: KeyBinding::new(false, false, false, "B"),
        }
    }
}

impl ShortcutsConfig {
    pub fn get(&self, slot: ShortcutSlot) -> &KeyBinding {
        match slot {
            ShortcutSlot::PlayPause => &self.play_pause,
            ShortcutSlot::Previous => &self.previous,
            ShortcutSlot::Next => &self.next,
            ShortcutSlot::SeekBack => &self.seek_back,
            ShortcutSlot::SeekForward => &self.seek_forward,
            ShortcutSlot::VolumeUp => &self.volume_up,
            ShortcutSlot::VolumeDown => &self.volume_down,
            ShortcutSlot::Mute => &self.mute,
            ShortcutSlot::Shuffle => &self.shuffle,
            ShortcutSlot::Repeat => &self.repeat,
            ShortcutSlot::Lyrics => &self.lyrics,
            ShortcutSlot::FullscreenLyrics => &self.fullscreen_lyrics,
            ShortcutSlot::Queue => &self.queue,
            ShortcutSlot::LikeTrack => &self.like_track,
        }
    }

    /// Gives `slot` this binding and takes it from any slot that had it.
    pub fn assign(&mut self, slot: ShortcutSlot, binding: KeyBinding) {
        for other in ShortcutSlot::ALL {
            if *self.get(other) == binding {
                self.set(other, KeyBinding::default());
            }
        }
        self.set(slot, binding);
    }

    fn set(&mut self, slot: ShortcutSlot, binding: KeyBinding) {
        let target = match slot {
            ShortcutSlot::PlayPause => &mut self.play_pause,
            ShortcutSlot::Previous => &mut self.previous,
            ShortcutSlot::Next => &mut self.next,
            ShortcutSlot::SeekBack => &mut self.seek_back,
            ShortcutSlot::SeekForward => &mut self.seek_forward,
            ShortcutSlot::VolumeUp => &mut self.volume_up,
            ShortcutSlot::VolumeDown => &mut self.volume_down,
            ShortcutSlot::Mute => &mut self.mute,
            ShortcutSlot::Shuffle => &mut self.shuffle,
            ShortcutSlot::Repeat => &mut self.repeat,
            ShortcutSlot::Lyrics => &mut self.lyrics,
            ShortcutSlot::FullscreenLyrics => &mut self.fullscreen_lyrics,
            ShortcutSlot::Queue => &mut self.queue,
            ShortcutSlot::LikeTrack => &mut self.like_track,
        };
        *target = binding;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalHotkeySlot {
    PlayPause,
    Previous,
    Next,
    VolumeUp,
    VolumeDown,
    Mute,
    LikeTrack,
    SeekBack,
    SeekForward,
}

impl GlobalHotkeySlot {
    pub const ALL: [Self; 9] = [
        Self::PlayPause,
        Self::Previous,
        Self::Next,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::LikeTrack,
        Self::SeekBack,
        Self::SeekForward,
    ];

    pub fn id(self) -> i32 {
        match self {
            Self::PlayPause => 1,
            Self::Previous => 2,
            Self::Next => 3,
            Self::VolumeUp => 4,
            Self::VolumeDown => 5,
            Self::Mute => 6,
            Self::LikeTrack => 7,
            Self::SeekBack => 8,
            Self::SeekForward => 9,
        }
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.id() == id)
    }
}

/// System-wide Windows global hotkeys (designed to work even inside fullscreen/borderless games).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalHotkeysConfig {
    pub enabled: bool,
    pub play_pause: Option<KeyBinding>,
    pub previous: Option<KeyBinding>,
    pub next: Option<KeyBinding>,
    pub volume_up: Option<KeyBinding>,
    pub volume_down: Option<KeyBinding>,
    pub mute: Option<KeyBinding>,
    /// These three start without keys, so an update takes none from a game.
    pub like_track: Option<KeyBinding>,
    pub seek_back: Option<KeyBinding>,
    pub seek_forward: Option<KeyBinding>,
}

impl Default for GlobalHotkeysConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            play_pause: Some(KeyBinding::new(true, true, false, "Space")),
            previous: Some(KeyBinding::new(true, true, false, "ArrowLeft")),
            next: Some(KeyBinding::new(true, true, false, "ArrowRight")),
            volume_up: Some(KeyBinding::new(true, true, false, "ArrowUp")),
            volume_down: Some(KeyBinding::new(true, true, false, "ArrowDown")),
            mute: Some(KeyBinding::new(true, true, false, "M")),
            like_track: None,
            seek_back: None,
            seek_forward: None,
        }
    }
}

impl GlobalHotkeysConfig {
    pub fn get(&self, slot: GlobalHotkeySlot) -> Option<&KeyBinding> {
        match slot {
            GlobalHotkeySlot::PlayPause => self.play_pause.as_ref(),
            GlobalHotkeySlot::Previous => self.previous.as_ref(),
            GlobalHotkeySlot::Next => self.next.as_ref(),
            GlobalHotkeySlot::VolumeUp => self.volume_up.as_ref(),
            GlobalHotkeySlot::VolumeDown => self.volume_down.as_ref(),
            GlobalHotkeySlot::Mute => self.mute.as_ref(),
            GlobalHotkeySlot::LikeTrack => self.like_track.as_ref(),
            GlobalHotkeySlot::SeekBack => self.seek_back.as_ref(),
            GlobalHotkeySlot::SeekForward => self.seek_forward.as_ref(),
        }
    }

    /// Gives `slot` this binding and takes it from any slot that had it.
    pub fn assign(&mut self, slot: GlobalHotkeySlot, binding: Option<KeyBinding>) {
        for other in GlobalHotkeySlot::ALL {
            if self.get(other).is_some() && self.get(other) == binding.as_ref() {
                self.set(other, None);
            }
        }
        self.set(slot, binding);
    }

    fn set(&mut self, slot: GlobalHotkeySlot, binding: Option<KeyBinding>) {
        let target = match slot {
            GlobalHotkeySlot::PlayPause => &mut self.play_pause,
            GlobalHotkeySlot::Previous => &mut self.previous,
            GlobalHotkeySlot::Next => &mut self.next,
            GlobalHotkeySlot::VolumeUp => &mut self.volume_up,
            GlobalHotkeySlot::VolumeDown => &mut self.volume_down,
            GlobalHotkeySlot::Mute => &mut self.mute,
            GlobalHotkeySlot::LikeTrack => &mut self.like_track,
            GlobalHotkeySlot::SeekBack => &mut self.seek_back,
            GlobalHotkeySlot::SeekForward => &mut self.seek_forward,
        };
        *target = binding.filter(|b| !b.is_empty());
    }
}

/// Which shortcut row is currently listening for a key press in `Dialog::Shortcuts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingTarget {
    InApp(ShortcutSlot),
    Global(GlobalHotkeySlot),
}

fn pretty_key_name(key: &str) -> &str {
    match key {
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "Slash" => "/",
        "Comma" => ",",
        "Period" => ".",
        "Minus" => "-",
        "Equals" => "=",
        "OpenBracket" => "[",
        "CloseBracket" => "]",
        other => other,
    }
}

fn is_function_or_media_key(key: &str) -> bool {
    matches!(
        key,
        "F1" | "F2"
            | "F3"
            | "F4"
            | "F5"
            | "F6"
            | "F7"
            | "F8"
            | "F9"
            | "F10"
            | "F11"
            | "F12"
            | "Insert"
            | "Delete"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
    )
}

pub fn parse_egui_key(name: &str) -> Option<Key> {
    Some(match name {
        "Space" => Key::Space,
        "Enter" => Key::Enter,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Insert" => Key::Insert,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        "Slash" => Key::Slash,
        "Comma" => Key::Comma,
        "Period" => Key::Period,
        "Minus" => Key::Minus,
        "Equals" => Key::Equals,
        "OpenBracket" => Key::OpenBracket,
        "CloseBracket" => Key::CloseBracket,
        "A" => Key::A,
        "B" => Key::B,
        "C" => Key::C,
        "D" => Key::D,
        "E" => Key::E,
        "F" => Key::F,
        "G" => Key::G,
        "H" => Key::H,
        "I" => Key::I,
        "J" => Key::J,
        "K" => Key::K,
        "L" => Key::L,
        "M" => Key::M,
        "N" => Key::N,
        "O" => Key::O,
        "P" => Key::P,
        "Q" => Key::Q,
        "R" => Key::R,
        "S" => Key::S,
        "T" => Key::T,
        "U" => Key::U,
        "V" => Key::V,
        "W" => Key::W,
        "X" => Key::X,
        "Y" => Key::Y,
        "Z" => Key::Z,
        "0" => Key::Num0,
        "1" => Key::Num1,
        "2" => Key::Num2,
        "3" => Key::Num3,
        "4" => Key::Num4,
        "5" => Key::Num5,
        "6" => Key::Num6,
        "7" => Key::Num7,
        "8" => Key::Num8,
        "9" => Key::Num9,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        _ => return None,
    })
}

pub fn egui_key_name(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Space => "Space",
        Key::Enter => "Enter",
        Key::Tab => "Tab",
        Key::Backspace => "Backspace",
        Key::Delete => "Delete",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::Slash => "Slash",
        Key::Comma => "Comma",
        Key::Period => "Period",
        Key::Minus => "Minus",
        Key::Equals => "Equals",
        Key::OpenBracket => "OpenBracket",
        Key::CloseBracket => "CloseBracket",
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        _ => return None,
    })
}

#[cfg(windows)]
fn win32_vk(name: &str) -> Option<u32> {
    if name.len() == 1 {
        let ch = name.as_bytes()[0];
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(u32::from(ch));
        }
    }
    Some(match name {
        "Space" => 0x20,
        "Enter" => 0x0D,
        "Tab" => 0x09,
        "Backspace" => 0x08,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Comma" => 0xBC,
        "Minus" => 0xBD,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Equals" => 0xBB,
        "OpenBracket" => 0xDB,
        "CloseBracket" => 0xDD,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        _ => return None,
    })
}

/// Manages system-wide global hotkey registration and event delivery.
pub struct GlobalHotkeys {
    events: Arc<Mutex<Vec<GlobalHotkeySlot>>>,
    applied: Option<(bool, GlobalHotkeysConfig)>,
    #[cfg(windows)]
    worker: Option<win::HotkeyWorker>,
}

impl GlobalHotkeys {
    pub fn disabled() -> Self {
        Self {
            events: Arc::new(Mutex::new(Vec::new())),
            applied: None,
            #[cfg(windows)]
            worker: None,
        }
    }

    pub fn start(
        initial: &GlobalHotkeysConfig,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        #[cfg(windows)]
        let worker = Some(win::HotkeyWorker::spawn(
            initial.clone(),
            Arc::clone(&events),
            Arc::new(wake),
        ));
        #[cfg(not(windows))]
        let _ = wake;
        Self {
            events,
            applied: Some((true, initial.clone())),
            #[cfg(windows)]
            worker,
        }
    }

    pub fn sync(&mut self, config: &GlobalHotkeysConfig, paused: bool) {
        let Some((was_active, prev)) = &self.applied else {
            return;
        };
        let active = !paused && config.enabled;
        if *was_active == active && prev == config {
            return;
        }
        self.applied = Some((active, config.clone()));
        #[cfg(windows)]
        if let Some(worker) = &self.worker {
            worker.update(config.clone(), paused);
        }
    }

    pub fn drain(&self) -> Vec<GlobalHotkeySlot> {
        let mut guard = self.events.lock().unwrap_or_else(|p| p.into_inner());
        std::mem::take(&mut *guard)
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, GWLP_USERDATA, HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage,
        RegisterClassW, SetWindowLongPtrW, TranslateMessage, WM_APP, WM_HOTKEY, WM_NCDESTROY,
        WNDCLASSW,
    };

    use super::{GlobalHotkeySlot, GlobalHotkeysConfig};

    const WM_REBIND: u32 = WM_APP + 1;
    const WM_STOP: u32 = WM_APP + 2;

    struct SharedState {
        desired: Mutex<(GlobalHotkeysConfig, bool)>,
        events: Arc<Mutex<Vec<GlobalHotkeySlot>>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    pub struct HotkeyWorker {
        shared: Arc<SharedState>,
        hwnd: Arc<AtomicIsize>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl HotkeyWorker {
        pub fn spawn(
            initial: GlobalHotkeysConfig,
            events: Arc<Mutex<Vec<GlobalHotkeySlot>>>,
            wake: Arc<dyn Fn() + Send + Sync>,
        ) -> Self {
            let shared = Arc::new(SharedState {
                desired: Mutex::new((initial, false)),
                events,
                wake,
            });
            let hwnd = Arc::new(AtomicIsize::new(0));
            let shared_thread = Arc::clone(&shared);
            let hwnd_thread = Arc::clone(&hwnd);
            let thread = std::thread::Builder::new()
                .name("spotilite-hotkeys".into())
                .spawn(move || run_loop(shared_thread, hwnd_thread))
                .ok();
            Self {
                shared,
                hwnd,
                thread,
            }
        }

        pub fn update(&self, config: GlobalHotkeysConfig, paused: bool) {
            *self
                .shared
                .desired
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = (config, paused);
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    PostMessageW(raw as HWND, WM_REBIND, 0, 0);
                }
            }
        }
    }

    impl Drop for HotkeyWorker {
        fn drop(&mut self) {
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    PostMessageW(raw as HWND, WM_STOP, 0, 0);
                }
            }
            // Without its window yet the thread cannot be told to stop, and
            // the process ending ends it.
            if raw != 0
                && let Some(handle) = self.thread.take()
            {
                let _ = handle.join();
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const SharedState;
        match msg {
            WM_HOTKEY => {
                if !ptr.is_null() {
                    let shared = unsafe { &*ptr };
                    if let Some(slot) = GlobalHotkeySlot::from_id(wparam as i32) {
                        if let Ok(mut guard) = shared.events.lock() {
                            guard.push(slot);
                        }
                        (shared.wake)();
                    }
                }
                0
            }
            WM_REBIND => {
                if !ptr.is_null() {
                    let shared = unsafe { &*ptr };
                    apply_bindings(hwnd, shared);
                }
                0
            }
            WM_STOP => {
                unsafe {
                    unregister_all(hwnd);
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_NCDESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    unsafe fn unregister_all(hwnd: HWND) {
        for slot in GlobalHotkeySlot::ALL {
            unsafe {
                UnregisterHotKey(hwnd, slot.id());
            }
        }
    }

    fn apply_bindings(hwnd: HWND, shared: &SharedState) {
        let (config, paused) = shared
            .desired
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        unsafe { unregister_all(hwnd) };
        if paused || !config.enabled {
            return;
        }
        for slot in GlobalHotkeySlot::ALL {
            let Some(binding) = config.get(slot) else {
                continue;
            };
            let Some((mods, vk)) = binding.to_win32() else {
                continue;
            };
            let ok = unsafe { RegisterHotKey(hwnd, slot.id(), mods, vk) };
            if ok == 0 {
                log::debug!(
                    "Global hotkey {} ({}) could not be registered (already in use?)",
                    binding.key,
                    slot.id()
                );
            }
        }
    }

    fn run_loop(shared: Arc<SharedState>, hwnd_out: Arc<AtomicIsize>) {
        let class_name: Vec<u16> = "SpotiliteGlobalHotkeys\0".encode_utf16().collect();
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        unsafe { RegisterClassW(&wc) };
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null::<c_void>(),
            )
        };
        if hwnd.is_null() {
            return;
        }
        let shared_ptr = Arc::into_raw(shared);
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, shared_ptr as isize);
            apply_bindings(hwnd, &*shared_ptr);
        }
        hwnd_out.store(hwnd as isize, Ordering::Release);

        let mut msg = MSG::default();
        while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        hwnd_out.store(0, Ordering::Release);
        unsafe {
            drop(Arc::from_raw(shared_ptr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_binding_round_trips_egui_and_win32() {
        let binding = KeyBinding::new(true, true, false, "Space");
        assert_eq!(binding.display(Locale::English), if cfg!(target_os = "macos") { "Cmd+Option+Space" } else { "Ctrl+Alt+Space" });
        let (mods, key) = binding.to_egui().unwrap();
        assert_eq!(key, Key::Space);
        assert!(mods.command && mods.alt && !mods.shift);

        let parsed = KeyBinding::from_egui(mods, key).unwrap();
        assert_eq!(parsed, binding);

        #[cfg(windows)]
        {
            let (_win_mods, vk) = binding.to_win32().unwrap();
            assert_eq!(vk, 0x20);
            // Unmodified regular keys are rejected for global hotkeys so typing stays safe.
            assert!(KeyBinding::new(false, false, false, "Space").to_win32().is_none());
            assert!(KeyBinding::new(false, false, true, "A").to_win32().is_none());
            // Unmodified F-keys work globally (e.g. in-game).
            assert!(KeyBinding::new(false, false, false, "F9").to_win32().is_some());
        }
    }

    #[test]
    fn every_global_slot_has_its_own_id_and_place() {
        let mut cfg = GlobalHotkeysConfig::default();
        for (index, slot) in GlobalHotkeySlot::ALL.into_iter().enumerate() {
            assert_eq!(GlobalHotkeySlot::from_id(slot.id()), Some(slot));
            let binding = KeyBinding::new(true, true, true, &index.to_string());
            cfg.assign(slot, Some(binding));
        }
        for (index, slot) in GlobalHotkeySlot::ALL.into_iter().enumerate() {
            assert_eq!(cfg.get(slot).unwrap().key, index.to_string());
        }
        assert_eq!(GlobalHotkeySlot::from_id(0), None);
    }

    /// A settings file from before these slots keeps its keys and gains none.
    #[test]
    fn new_global_slots_start_without_keys() {
        let older: GlobalHotkeysConfig =
            serde_json::from_str(r#"{"enabled":true,"mute":null}"#).unwrap();
        assert_eq!(older.mute, None);
        assert_eq!(older.like_track, None);
        assert_eq!(older.seek_back, None);
        assert_eq!(older.seek_forward, None);
        assert!(older.play_pause.is_some());
    }

    #[test]
    fn a_reused_binding_leaves_its_old_slot() {
        let mut cfg = ShortcutsConfig::default();
        cfg.assign(ShortcutSlot::Shuffle, cfg.mute.clone());
        assert_eq!(cfg.shuffle.key, "M");
        assert!(cfg.mute.is_empty());
    }

    #[test]
    fn default_shortcuts_match_legacy_spotifast_defaults() {
        let cfg = ShortcutsConfig::default();
        assert_eq!(cfg.play_pause.to_egui(), Some((Modifiers::NONE, Key::Space)));
        assert_eq!(cfg.previous.to_egui(), Some((Modifiers::COMMAND, Key::ArrowLeft)));
        assert_eq!(cfg.seek_back.to_egui(), Some((Modifiers::SHIFT, Key::ArrowLeft)));
        assert_eq!(cfg.mute.to_egui(), Some((Modifiers::NONE, Key::M)));
        assert_eq!(cfg.like_track.to_egui(), Some((Modifiers::NONE, Key::B)));
    }
}
