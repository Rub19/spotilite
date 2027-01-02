//! The cover that was clicked grows into the cover heading the page it opens.
//! Paint only: the page is laid out, and answers clicks, as it does without.

use std::sync::Arc;

use egui::{Id, LayerId, Order, Rect, Response, Ui, UiBuilder};

/// How long the cover is on its way.
const FLIGHT_SECONDS: f32 = 0.26;

/// How long after the click its page may still take the cover up: a page that
/// was not ready by then simply appears.
const LONGEST_WAIT: f64 = 0.5;

/// How much of the page's own cover is painted under the flying one: next to
/// nothing, yet enough that its artwork is made meanwhile.
const UNDER_FLIGHT: f32 = 0.01;

/// A cover where it was clicked, or on its way.
#[derive(Clone)]
pub(super) struct Cover {
    pub rect: Rect,
    pub radius: f32,
    pub url: Option<Arc<str>>,
}

#[derive(Clone)]
struct Flight {
    from: Cover,
    clicked: f64,
    /// The heading it lands on and when it set off, once one took it up.
    landing: Option<(Id, f64)>,
}

fn flight_id() -> Id {
    Id::unique("cover-flight")
}

/// Call where a cover that opens a page is painted: a click on `response`
/// sends the cover to the page's heading.
pub(super) fn leave(ui: &Ui, response: &Response, rect: Rect, radius: f32, url: Option<&str>) {
    if !response.clicked() || crate::motion::reduced(ui.ctx()) {
        return;
    }
    let flight = Flight {
        from: Cover {
            rect,
            radius,
            url: url.map(Arc::from),
        },
        clicked: ui.input(|input| input.time),
        landing: None,
    };
    ui.ctx()
        .data_mut(|data| data.insert_temp(flight_id(), flight));
}

/// The cover on its way to `heading`, whose own is at `to` with corners of
/// `radius`, as it is now. `None` when none is.
pub(super) fn arriving(ui: &Ui, heading: &str, to: Rect, radius: f32) -> Option<Cover> {
    let ctx = ui.ctx();
    let flight = ctx.data(|data| data.get_temp::<Flight>(flight_id()))?;
    let heading = Id::unique(("cover-flight-heading", heading));
    let now = ctx.input(|input| input.time);
    let started = match flight.landing {
        Some((to, started)) if to == heading => Some(started),
        None if now - flight.clicked <= LONGEST_WAIT => {
            let started = crate::motion::clock(ctx);
            let landing = Some((heading, started));
            ctx.data_mut(|data| {
                data.insert_temp(
                    flight_id(),
                    Flight {
                        landing,
                        ..flight.clone()
                    },
                )
            });
            Some(started)
        }
        _ => None,
    };
    let come = started.map_or(1.0, |started| {
        crate::motion::progress(ctx, started, FLIGHT_SECONDS)
    });
    if come >= 1.0 {
        ctx.data_mut(|data| data.remove::<Flight>(flight_id()));
        return None;
    }
    let come = egui::emath::easing::cubic_out(come);
    let from = flight.from;
    let at = Cover {
        rect: from.rect.lerp_towards(&to, come),
        radius: egui::lerp(from.radius..=radius, come),
        url: from.url,
    };
    Some(at)
}

/// A Ui for the page's own cover while another flies to it.
pub(super) fn under(ui: &mut Ui) -> Ui {
    let mut under = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
    under.multiply_opacity(UNDER_FLIGHT);
    under
}

/// A Ui over the page to paint the flying cover in, whole while the page is
/// still fading in.
pub(super) fn above(ui: &mut Ui) -> Ui {
    let window = ui.ctx().content_rect();
    let mut above = ui.new_child(
        UiBuilder::new()
            .layer_id(LayerId::new(Order::Foreground, flight_id()))
            .max_rect(window),
    );
    above.set_clip_rect(window);
    above.set_opacity(1.0);
    above
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    const CARD: Rect = Rect {
        min: pos2(300.0, 400.0),
        max: pos2(340.0, 440.0),
    };
    const HERO: Rect = Rect {
        min: pos2(20.0, 60.0),
        max: pos2(220.0, 260.0),
    };

    /// Clicks a cover, opens its page `wait` seconds later, and answers
    /// where the cover is on each of the page's first frames, 50 ms apart.
    fn fly(reduced: bool, wait: f64) -> Vec<Option<Rect>> {
        let ctx = egui::Context::default();
        crate::motion::apply(&ctx, reduced);
        let button = |pressed| egui::Event::PointerButton {
            pos: CARD.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let frame = |time: f64, events: Vec<egui::Event>, draw: &mut dyn FnMut(&mut Ui)| {
            ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                    ..Default::default()
                },
                |ui| draw(ui),
            )
            .textures_delta
            .clear();
        };
        let mut card = |ui: &mut Ui| {
            let response = ui.interact(CARD, Id::unique("card"), egui::Sense::click());
            leave(ui, &response, CARD, 4.0, Some("small"));
        };
        frame(0.0, vec![egui::Event::PointerMoved(CARD.center())], &mut card);
        frame(0.05, vec![button(true)], &mut card);
        frame(0.1, vec![button(false)], &mut card);
        let mut seen = Vec::new();
        for step in 0..10 {
            frame(0.1 + wait + f64::from(step) * 0.05, vec![], &mut |ui| {
                seen.push(arriving(ui, "Migration", HERO, 6.0).map(|at| at.rect));
            });
        }
        seen
    }

    #[test]
    fn a_clicked_cover_grows_into_its_pages_cover_once() {
        let seen = fly(false, 0.05);
        assert_eq!(seen[0], Some(CARD), "it sets off from the card");
        let widths: Vec<f32> = seen.iter().flatten().map(|rect| rect.width()).collect();
        assert!(widths.len() >= 4, "{widths:?}");
        assert!(widths.is_sorted(), "{widths:?}");
        assert!(widths.iter().all(|width| *width < HERO.width()));
        assert_eq!(seen.last(), Some(&None), "it lands");
    }

    #[test]
    fn a_late_page_or_less_motion_shows_no_flight() {
        assert!(fly(false, 1.0).iter().all(Option::is_none));
        assert!(fly(true, 0.05).iter().all(Option::is_none));
    }
}
