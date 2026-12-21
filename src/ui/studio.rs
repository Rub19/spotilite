//! The Theme Studio: a small window over the app, which shows the theme
//! being made while it is made.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::Action;
use crate::studio::{self, NameProblem, Role};
use crate::theme::{self, Icon};

const WIDTH: f32 = 316.0;

pub fn show(app: &mut App, ctx: &egui::Context) {
    let palette = app.palette;
    let locale = app.locale;
    let directory = app.dirs.config.join("themes");
    let Some(studio) = &mut app.studio else {
        return;
    };
    let title = gettext(locale, "Theme Studio");
    let mut actions = Vec::new();
    let frame = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS + 4))
        .inner_margin(Margin::same(18))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 40,
            spread: 0,
            color: palette.shadow,
        });
    let screen = ctx.content_rect();
    egui::Window::new(title.as_ref())
        .id(egui::Id::unique("theme-studio"))
        .title_bar(false)
        .resizable(false)
        .auto_sized()
        .frame(frame)
        .default_pos(egui::pos2(
            screen.right() - WIDTH - 60.0,
            screen.top() + theme::TOP_BAR_HEIGHT + 12.0,
        ))
        .constrain(true)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.horizontal(|ui| {
                theme::text(ui, title.as_ref(), theme::bold(18.0), palette.text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::icon_button(
                        ui,
                        Icon::X,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close without saving"),
                    )
                    .clicked()
                    {
                        actions.push(Action::CloseThemeStudio);
                    }
                });
            });
            theme::subtle(
                ui,
                &palette,
                &gettext(locale, "The whole app shows your changes as you make them."),
            );
            ui.add_space(10.0);

            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let label = gettext(locale, "Theme name");
                    super::widgets::text_edit(
                        ui,
                        locale,
                        egui::TextEdit::singleline(&mut studio.name)
                            .id(egui::Id::unique("theme-studio-name"))
                            .hint_text(egui::RichText::new(label).color(palette.dim))
                            .font(theme::regular(14.0))
                            .frame(Frame::NONE)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.add_space(10.0);

            let (dark, light) = (
                pgettext(locale, "theme", "Dark"),
                pgettext(locale, "theme", "Light"),
            );
            if let Some(dark) = super::widgets::chips(
                ui,
                &palette,
                &[(true, dark.as_ref()), (false, light.as_ref())],
                studio.draft.dark,
            ) {
                studio.set_dark(dark);
            }
            ui.add_space(8.0);

            for role in Role::ALL {
                let label = match role {
                    Role::Background => gettext(locale, "Background"),
                    Role::Panels => gettext(locale, "Panels"),
                    Role::Cards => gettext(locale, "Cards and buttons"),
                    Role::Text => gettext(locale, "Text"),
                    Role::SecondaryText => gettext(locale, "Secondary text"),
                    Role::Accent => gettext(locale, "Accent"),
                };
                ui.horizontal(|ui| {
                    ui.set_min_height(32.0);
                    theme::text(ui, label.as_ref(), theme::regular(14.0), palette.text);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        color_field(ui, &palette, role, &label, &mut studio.draft);
                    });
                });
            }

            let weak = [
                studio.draft.window,
                studio.draft.panel,
                studio.draft.surface,
            ]
            .into_iter()
            .any(|behind| studio::contrast(studio.draft.text, behind) < 4.5);
            let problem = studio.name_problem(&directory);
            let note = match problem {
                Some(NameProblem::Empty) => Some(gettext(locale, "Give your theme a name.")),
                Some(NameProblem::Invalid) => Some(gettext(
                    locale,
                    "This name can't be used for a file. Try letters, numbers and spaces.",
                )),
                Some(NameProblem::Taken) => Some(gettext(
                    locale,
                    "A theme with this name already exists. Choose another name.",
                )),
                None => weak.then(|| {
                    gettext(
                        locale,
                        "The text is hard to read on these backgrounds. More contrast would help.",
                    )
                }),
            };
            if let Some(note) = note {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(note)
                            .font(theme::regular(13.0))
                            .color(palette.warning),
                    )
                    .wrap(),
                );
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (label, action) in [
                    (gettext(locale, "Import…"), Action::ImportTheme),
                    (gettext(locale, "Export…"), Action::ExportTheme),
                ] {
                    if theme::soft_button(ui, &palette, None, &label, false).clicked() {
                        actions.push(action);
                    }
                }
                let reset = gettext(locale, "Reset");
                if studio.changed()
                    && theme::soft_button(ui, &palette, None, &reset, false).clicked()
                {
                    studio.reset();
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(problem.is_none(), |ui| {
                        let save = gettext(locale, "Save theme");
                        if theme::pill_button(ui, &palette, &save, true).clicked() {
                            actions.push(Action::SaveTheme);
                        }
                    });
                    let cancel = gettext(locale, "Cancel");
                    if theme::pill_button(ui, &palette, &cancel, false).clicked() {
                        actions.push(Action::CloseThemeStudio);
                    }
                });
            });
        });
    app.actions.extend(actions);
}

/// The swatch that opens a colour picker, and the colour as text to type or
/// paste over.
fn color_field(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    role: Role,
    label: &str,
    draft: &mut theme::Palette,
) {
    let mut color = role.get(draft);
    let before = color;
    let swatch = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut color,
        egui::color_picker::Alpha::Opaque,
    );
    let enabled = ui.is_enabled();
    swatch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, enabled, label));

    // Half-typed text is kept while the field has the focus.
    let id = egui::Id::unique(("theme-studio-hex", role as u8));
    let typing = ui.memory(|memory| memory.has_focus(id));
    let mut text = ui
        .data(|data| data.get_temp::<String>(id))
        .filter(|_| typing)
        .unwrap_or_else(|| studio::hex(color));
    let field = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .font(theme::regular(13.0))
            .text_color(palette.secondary)
            .char_limit(9)
            .desired_width(96.0),
    );
    if field.changed()
        && let Some(typed) = studio::parse_hex(&text)
    {
        color = typed;
    }
    ui.data_mut(|data| data.insert_temp(id, text));
    if color != before {
        role.set(draft, color);
    }
}
