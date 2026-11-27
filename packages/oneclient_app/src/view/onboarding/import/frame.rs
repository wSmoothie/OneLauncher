//! What every screen of the step shares: the column it sits in, the
//! breadcrumb for the source being brought over, and Back/Next

use freya::prelude::*;
use oneclient_core::ExternalLauncher;

use super::plan::{ImportPlan, Stage};
use super::sources::launcher_logo;
use crate::components::{Button, Icon, IconType, ScrollArea};
use crate::i18n::t;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::onboarding::{onboarding_dense, step_heading};

/// Wide windows keep the step in a comfortable column instead of
/// stretching cards across the screen
pub(crate) const STAGE_MAX_WIDTH: f32 = 1080.;

/// How a screen's body sits in the column
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyFit {
    /// In the middle of the height when there is room, scrolling otherwise
    Centre { fits: bool },
    /// Fills the height; the body scrolls itself
    Fill,
}

/// Heading, body and an optional note in one column, capped in width
pub(crate) fn stage_frame(
    key: String,
    crumbs: Option<Element>,
    title: &str,
    subtitle: &str,
    body: Element,
    note: Option<Element>,
    fit: BodyFit,
) -> Element {
    let centre = matches!(fit, BodyFit::Centre { fits: true }) && !onboarding_dense();
    let body = match fit {
        BodyFit::Centre { .. } if !centre => ScrollArea::new()
            .width(Size::fill())
            .height(Size::fill())
            .child(
                // A gutter keeps the scrollbar off the cards
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(0., 16., 4., 0.))
                    .child(body),
            )
            .into_element(),
        _ => body,
    };
    let dense = onboarding_dense();

    let mut column = rect()
        .vertical()
        .width(Size::fill())
        .max_width(Size::px(STAGE_MAX_WIDTH))
        .height(Size::fill())
        .content(Content::Flex)
        .spacing(if dense { 14. } else { 20. });
    if centre {
        column = column.child(rect().height(Size::flex(1.)));
    }
    column = column
        .maybe_child(crumbs)
        .child(heading(title, subtitle))
        .child(if centre {
            rect().width(Size::fill()).child(body).into_element()
        } else {
            rect()
                .vertical()
                .width(Size::fill())
                .height(Size::flex(1.0))
                .child(body)
                .into_element()
        })
        .maybe_child(note);
    if centre {
        // A little more room below than above reads as centred
        column = column.child(rect().height(Size::flex(1.3)));
    }

    rect()
        .key(key)
        .horizontal()
        .width(Size::fill())
        .height(Size::fill())
        .main_align(Alignment::Center)
        .padding(if dense {
            Gaps::new(16., 28., 8., 28.)
        } else {
            Gaps::new(32., 48., 12., 48.)
        })
        .child(column)
        .into_element()
}

fn heading(title: &str, subtitle: &str) -> Element {
    if !onboarding_dense() {
        return step_heading(title, subtitle).into_element();
    }
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(4.)
        .child(
            label()
                .text(title.to_string())
                .font_size(text_size(26.))
                .font_weight(FontWeight::BOLD)
                .max_lines(1)
                .text_overflow(TextOverflow::Ellipsis)
                .width(Size::fill())
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(subtitle.to_string())
                .font_size(text_size(13.))
                .max_lines(2)
                .width(Size::fill())
                .color(colors::fg_secondary()),
        )
        .into_element()
}

/// A quiet line under the body: an icon and a sentence
pub(crate) fn note_line(icon: IconType, text: String, accent: Option<Color>) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(8.)
        .child(
            Icon::new(icon)
                .size(14.)
                .color(accent.unwrap_or_else(colors::fg_secondary)),
        )
        .child(
            label()
                .text(text)
                .font_size(text_size(12.5))
                .width(Size::flex(1.))
                .color(colors::fg_secondary()),
        )
        .into_element()
}

/// Back and the step's way onward, whose words change with the screen
pub(crate) fn import_nav(
    next_enabled: bool,
    next_label: String,
    on_back: impl FnMut() + 'static,
    on_next: impl FnMut() + 'static,
) -> Element {
    let mut on_back = on_back;
    let mut on_next = on_next;
    let dense = onboarding_dense();
    rect()
        .horizontal()
        .width(Size::fill())
        .main_align(Alignment::End)
        .cross_align(Alignment::Center)
        .spacing(12.)
        .padding(if dense {
            Gaps::new(0., 28., 20., 28.)
        } else {
            Gaps::new(0., 40., 32., 40.)
        })
        .child(
            Button::new()
                .secondary()
                .width(Size::px(128.))
                .on_press(move |_| on_back())
                .text(t("oneclient.common.back")),
        )
        .child(
            Button::new()
                .primary()
                .min_width(Size::px(140.))
                .enabled(next_enabled)
                .on_press(move |_| on_next())
                .text(next_label)
                .child(Icon::new(IconType::ArrowRight).size(16.)),
        )
        .into_element()
}

/// Where the player is with the source being brought over: the source,
/// then its three screens. Screens already seen can be gone back to
pub(crate) fn crumbs(
    launcher: ExternalLauncher,
    source: &str,
    current: Stage,
    picked_on: Stage,
    mut plan: State<ImportPlan>,
    mut direction: State<Option<f32>>,
) -> Option<Element> {
    // Small windows keep their height for the page itself; titles name the
    // source where it matters
    if onboarding_dense() {
        return None;
    }
    let steps: [(Stage, String); 4] = [
        (picked_on, launcher.display_name().to_string()),
        (
            Stage::Instances,
            t("oneclient.onboarding.import.steps.instances").to_string(),
        ),
        (
            Stage::Bring,
            t("oneclient.onboarding.import.steps.bring").to_string(),
        ),
        (
            Stage::Another,
            t("oneclient.onboarding.import.steps.more").to_string(),
        ),
    ];
    let at = match current {
        Stage::Instances => 1,
        Stage::Bring => 2,
        Stage::Another => 3,
        Stage::Source | Stage::More => 0,
    };

    let mut row = rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .content(Content::wrap_spacing(6.))
        .spacing(8.);
    for (i, (target, text)) in steps.into_iter().enumerate() {
        if i > 0 {
            row = row.child(
                rect().center().height(Size::px(24.)).child(
                    Icon::new(IconType::ChevronRight)
                        .size(14.)
                        .color(colors::fg_secondary()),
                ),
            );
        }
        let done = i < at;
        let here = i == at;
        let mark: Element = if done {
            rect()
                .center()
                .width(Size::px(18.))
                .height(Size::px(18.))
                .corner_radius(rounded(999.))
                .background(colors::brand())
                .child(
                    Icon::new(IconType::Check)
                        .size(11.)
                        .color(colors::on_brand()),
                )
                .into_element()
        } else {
            rect()
                .center()
                .width(Size::px(18.))
                .height(Size::px(18.))
                .corner_radius(rounded(999.))
                .border(border_all_color(
                    1.5,
                    if here {
                        colors::brand()
                    } else {
                        colors::control_border()
                    },
                ))
                .child(
                    label()
                        .text((i + 1).to_string())
                        .font_size(text_size(10.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .color(if here {
                            colors::fg_primary()
                        } else {
                            colors::fg_secondary()
                        }),
                )
                .into_element()
        };
        let mut crumb = rect()
            .horizontal()
            .cross_align(Alignment::Center)
            .spacing(6.)
            .padding(Gaps::new_symmetric(3., 6.))
            .corner_radius(rounded(999.))
            .child(mark)
            .maybe_child((i == 0).then(|| launcher_logo(launcher, 16.)))
            .child(
                label()
                    .text(text)
                    .font_size(text_size(12.5))
                    .font_weight(if here {
                        FontWeight::SEMI_BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .max_lines(1)
                    .color(if here || done {
                        colors::fg_primary()
                    } else {
                        colors::fg_secondary()
                    }),
            );
        if done {
            let source = source.to_string();
            crumb = crumb
                .a11y_role(AccessibilityRole::Button)
                .cursor(CursorIcon::Pointer)
                .on_press(move |_| {
                    direction.set(Some(-1.));
                    plan.write().back_to(target, Some(&source));
                });
        }
        row = row.child(crumb);
    }
    Some(row.into_element())
}
