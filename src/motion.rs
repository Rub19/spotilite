//! Whether the desktop asks for less motion: Windows' "Animation effects",
//! macOS's "Reduce motion" and GNOME's "Animations". When it does, the
//! interface shows where each animation ends at once: egui's own easing and
//! scrolling to a place, the reveal of a new theme, the fades that follow
//! the song, the lyrics, and rows making room for a drag.

use std::time::{Duration, Instant};

/// How long an answer is trusted before the system is asked again.
const RECHECK: Duration = Duration::from_secs(1);

/// egui's easing time for hover, expansion and similar state changes.
pub const ANIMATION_TIME: f32 = 0.12;

/// The most one frame moves an animation on: a page that is slow to draw
/// first would otherwise use up its own entrance before it is seen.
const LONGEST_STEP: f64 = 0.05;

/// The system's preference, asked at most once a second.
#[derive(Default)]
pub struct Motion {
    reduced: bool,
    /// Eco mode asks for less motion whatever the system says.
    eco: bool,
    checked: Option<Instant>,
    /// What the Linux desktop portal said at the last check.
    desktop: Option<bool>,
}

impl Motion {
    /// Whether less motion is asked for, as of the last check.
    pub fn reduced(&self) -> bool {
        self.reduced || self.eco
    }

    /// Follows eco mode, and answers whether what is shown changed.
    pub fn set_eco(&mut self, eco: bool) -> bool {
        let before = self.reduced();
        self.eco = eco;
        self.reduced() != before
    }

    /// Asks the system again when the last answer is a second old, and
    /// answers whether the preference changed. `desktop_animations` is what
    /// the Linux desktop portal last said about animations, if anything.
    /// The portal wakes the app when that changes, and nothing asks again
    /// a second later, so a new answer from it applies at once.
    pub fn refresh(&mut self, now: Instant, desktop_animations: Option<bool>) -> bool {
        if desktop_animations == self.desktop
            && self
                .checked
                .is_some_and(|checked| now.duration_since(checked) < RECHECK)
        {
            return false;
        }
        self.checked = Some(now);
        self.desktop = desktop_animations;
        self.set(system_reduced(desktop_animations))
    }

    /// Takes `reduced` as the preference, and answers whether it changed.
    pub fn set(&mut self, reduced: bool) -> bool {
        let changed = self.reduced != reduced;
        self.reduced = reduced;
        changed
    }
}

/// Sets egui's easing and scrolling for `reduced`, none when less motion is
/// asked for, and keeps it for the views' own animations to read.
pub fn apply(ctx: &egui::Context, reduced: bool) {
    let time = if reduced { 0.0 } else { ANIMATION_TIME };
    let scroll = if reduced {
        egui::style::ScrollAnimation::none()
    } else {
        egui::style::ScrollAnimation::default()
    };
    ctx.all_styles_mut(|style| {
        style.animation_time = time;
        style.scroll_animation = scroll;
    });
    ctx.data_mut(|data| data.insert_temp(reduced_id(), reduced));
}

fn reduced_id() -> egui::Id {
    egui::Id::unique("spotifast-reduced-motion")
}

/// Whether less motion is asked for, as last applied to `ctx`.
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(reduced_id()))
        .unwrap_or(false)
}

/// How long an animation of `seconds` takes: none when less motion is asked
/// for, so it shows where it ends at once.
pub fn seconds(ctx: &egui::Context, seconds: f32) -> f32 {
    if reduced(ctx) { 0.0 } else { seconds }
}

/// The time animations run on: the input time, less what slow frames and
/// pauses between frames took beyond [`LONGEST_STEP`].
pub fn clock(ctx: &egui::Context) -> f64 {
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        let (last, clock) =
            data.get_temp_mut_or_insert_with(egui::Id::unique("motion-clock"), || (now, now));
        *clock += (now - *last).clamp(0.0, LONGEST_STEP);
        *last = now;
        *clock
    })
}

/// Keeps how much the window may draw, for [`looping`].
pub fn set_budget(ctx: &egui::Context, budget: crate::power::Budget) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("motion-budget"), budget));
}

/// The time for a movement that goes on until something else ends it, such
/// as a spinner, asking for its next frame at `fps` (0 is the display's own
/// rate; out of focus half of it, or 30). `None`, holding still, when less
/// motion is asked for; no frames while nobody can see the window.
pub fn looping(ctx: &egui::Context, fps: u32) -> Option<f64> {
    if reduced(ctx) {
        return None;
    }
    let budget = ctx
        .data(|data| data.get_temp(egui::Id::unique("motion-budget")))
        .unwrap_or(crate::power::Budget::Normal);
    // Each frame is news to a screen reader: as fastframe-ui, ten at most.
    let fps = if fastframe_ui::motion::screen_reader_attached(ctx) {
        10
    } else {
        fps
    };
    let rate = crate::power::visualiser_fps(budget, Default::default(), fps);
    crate::theme::visualiser_frame(ctx, rate);
    Some(ctx.input(|input| input.time))
}

/// How far an animation of `length` seconds begun at the [`clock`]'s time
/// `started` has come, from 0 to 1. Asks for the next frame until it is over,
/// and is over at once when less motion is asked for.
pub fn progress(ctx: &egui::Context, started: f64, length: f32) -> f32 {
    let length = f64::from(seconds(ctx, length));
    let elapsed = clock(ctx) - started;
    if elapsed >= length {
        return 1.0;
    }
    ctx.request_repaint();
    (elapsed / length).max(0.0) as f32
}

/// How far the change to `what` in the place `id` has come, from 0 to 1,
/// over `length` seconds. The first thing a place shows is not a change.
pub fn change(ctx: &egui::Context, id: egui::Id, what: &str, length: f32) -> f32 {
    let what = egui::Id::unique(("motion-change", what));
    let started = match ctx.data(|data| data.get_temp::<(egui::Id, f64)>(id)) {
        Some((shown, started)) if shown == what => started,
        last => {
            let started = if last.is_some() {
                clock(ctx)
            } else {
                f64::NEG_INFINITY
            };
            ctx.data_mut(|data| data.insert_temp(id, (what, started)));
            started
        }
    };
    progress(ctx, started, length)
}

/// A scroll to a place over `seconds`, or at once when less motion is asked
/// for.
pub fn scroll(ctx: &egui::Context, seconds: f32) -> egui::style::ScrollAnimation {
    if reduced(ctx) {
        egui::style::ScrollAnimation::none()
    } else {
        egui::style::ScrollAnimation::duration(seconds)
    }
}

#[cfg(windows)]
fn system_reduced(_desktop_animations: Option<bool>) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled: windows_sys::core::BOOL = 1;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut windows_sys::core::BOOL).cast(),
            0,
        )
    };
    read != 0 && enabled == 0
}

#[cfg(target_os = "macos")]
fn system_reduced(_desktop_animations: Option<bool>) -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_reduced(desktop_animations: Option<bool>) -> bool {
    desktop_animations == Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_is_asked_at_most_once_a_second() {
        let mut motion = Motion::default();
        let start = Instant::now();
        motion.refresh(start, None);
        motion.set(true);
        assert!(!motion.refresh(start + Duration::from_millis(500), None));
        assert!(motion.reduced(), "a fresh answer is kept");
    }

    #[test]
    fn a_change_is_reported_once() {
        let mut motion = Motion::default();
        assert!(motion.set(true));
        assert!(!motion.set(true));
        assert!(motion.set(false));
    }

    #[test]
    fn eco_mode_reduces_motion_over_the_systems_answer() {
        let mut motion = Motion::default();
        assert!(motion.set_eco(true));
        assert!(motion.reduced());
        assert!(!motion.set_eco(true), "nothing new");
        motion.set(true);
        assert!(!motion.set_eco(false), "the system still asks for it");
        motion.set(false);
        assert!(!motion.reduced());
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_follows_the_desktops_animations_setting() {
        assert!(system_reduced(Some(false)));
        assert!(!system_reduced(Some(true)));
        assert!(!system_reduced(None));
    }

    /// The portal wakes the app once when its switch changes; that answer
    /// applies then, even within a second of the last check.
    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn a_portal_change_applies_within_the_second() {
        let mut motion = Motion::default();
        let start = Instant::now();
        assert!(!motion.refresh(start, Some(true)));
        assert!(motion.refresh(start + Duration::from_millis(100), Some(false)));
        assert!(motion.reduced());
        assert!(
            !motion.refresh(start + Duration::from_millis(200), Some(false)),
            "an unchanged answer waits out the second"
        );
        assert!(motion.refresh(start + Duration::from_millis(300), Some(true)));
        assert!(!motion.reduced());
    }

    #[test]
    fn reduced_motion_turns_egui_easing_off() {
        let ctx = egui::Context::default();
        apply(&ctx, true);
        assert_eq!(ctx.global_style().animation_time, 0.0);
        assert_eq!(
            ctx.global_style().scroll_animation,
            egui::style::ScrollAnimation::none()
        );
        apply(&ctx, false);
        assert_eq!(ctx.global_style().animation_time, ANIMATION_TIME);
        assert_eq!(
            ctx.global_style().scroll_animation,
            egui::style::ScrollAnimation::default()
        );
    }

    /// Only a change moves: not the first thing shown, not the same thing
    /// again. It ends, asks for no frame after that, and is over at once
    /// with less motion.
    #[test]
    fn a_change_moves_once_and_then_rests() {
        let ctx = egui::Context::default();
        let frame = |time: f64, what: &str| {
            let mut come = f32::NAN;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ui| come = change(ui.ctx(), egui::Id::unique("place"), what, 0.2),
            );
            output.textures_delta.clear();
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            (come, delay)
        };
        assert_eq!(frame(1.0, "home").0, 1.0, "the first page is just there");
        assert_eq!(frame(2.0, "album").0, 0.0);
        frame(2.05, "album");
        let (come, delay) = frame(2.1, "album");
        assert!(come > 0.4 && come < 0.6, "{come}");
        assert_eq!(delay, Duration::ZERO);
        let (come, _) = frame(2.4, "album");
        assert!(come < 0.8, "a slow frame does not skip the rest: {come}");
        for time in [2.45, 2.5, 2.55] {
            frame(time, "album");
        }
        assert_eq!(frame(2.6, "album").0, 1.0);
        assert!(frame(2.7, "album").1 > Duration::from_millis(100), "at rest");
        apply(&ctx, true);
        assert_eq!(frame(3.0, "home").0, 1.0);
    }

    /// The views' own animations read the same preference: none with less
    /// motion, their own length otherwise.
    #[test]
    fn the_views_own_animations_follow_the_preference() {
        let ctx = egui::Context::default();
        assert_eq!(seconds(&ctx, 0.3), 0.3, "motion until told otherwise");
        apply(&ctx, true);
        assert_eq!(seconds(&ctx, 0.3), 0.0);
        assert_eq!(scroll(&ctx, 0.45), egui::style::ScrollAnimation::none());
        apply(&ctx, false);
        assert_eq!(seconds(&ctx, 0.3), 0.3);
        assert_eq!(
            scroll(&ctx, 0.45),
            egui::style::ScrollAnimation::duration(0.45)
        );
    }
}
