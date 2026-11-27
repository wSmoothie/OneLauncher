//! "Any other launchers to bring over?": what is already coming, and the
//! other installs on this PC

use freya::prelude::*;
use oneclient_core::{ExternalDetection, Part, PartSet};

use super::ImportCtx;
use super::bring::part_label;
use super::plan::{Screen, SourcePlan, Stage};
use super::source::{
    GRID_GAP, PickCard, PickLogo, Trailing, card_rows, folder_card, logo_tile, pick_launcher_folder,
};
use super::sources::{instances_text, launcher_logo, newest_of, played_ago, source_id};
use crate::components::IconType;
use crate::hooks::Actions;
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::onboarding::onboarding_dense;

/// The installs not brought over yet
pub(crate) fn remaining<'a>(ctx: &'a ImportCtx) -> Vec<&'a ExternalDetection> {
    let plan = ctx.plan.read();
    ctx.sources
        .iter()
        .filter(|d| {
            d.problem.is_none()
                && plan
                    .source(&source_id(d))
                    .is_none_or(|s| !s.done || plan.first.is_none())
        })
        .collect()
}

/// `3 instances · everything` / `· Screenshots and Replays left out`
fn summary(source: &SourcePlan) -> String {
    let n = source.selected_count();
    if n == 0 {
        return t("oneclient.onboarding.import.another.skipped").to_string();
    }
    let off: Vec<Part> = Part::ALL
        .into_iter()
        .filter(|p| !source.parts.contains(*p))
        .collect();
    let what = if source.parts == PartSet::all() || off.is_empty() {
        t("oneclient.onboarding.import.another.everything").to_string()
    } else if off.len() <= 2 {
        let names: Vec<String> = off
            .iter()
            .map(|p| part_label(*p, source.launcher))
            .collect();
        tf(
            "oneclient.onboarding.import.another.left_out",
            &[&names.join(&format!(
                " {} ",
                t("oneclient.onboarding.import.another.and")
            ))],
        )
    } else {
        tf(
            "oneclient.onboarding.import.another.kinds_left_out",
            &[&off.len()],
        )
    };
    format!("{} · {what}", instances_text(n))
}

pub(crate) fn another_body(ctx: &ImportCtx, dispatch: Actions) -> Element {
    let plan = ctx.plan.read();
    let done: Vec<SourcePlan> = plan.finished().cloned().collect();
    drop(plan);

    let rows: Vec<Element> = done
        .iter()
        .enumerate()
        .map(|(i, source)| {
            let mut plan = ctx.plan;
            let mut direction = ctx.direction;
            let id = source.id.clone();
            DoneRow {
                first: i == 0,
                skipped: source.selected_count() == 0,
                launcher: source.launcher,
                summary: summary(source),
                on_edit: EventHandler::new(move |()| {
                    direction.set(Some(1.));
                    plan.write()
                        .go(Screen::new(Stage::Instances, Some(id.clone())));
                }),
            }
            .into_element()
        })
        .collect();

    let left = remaining(ctx);
    let mut cards: Vec<Element> = left
        .iter()
        .map(|d| {
            let starter = ctx.starter();
            let detection = (*d).clone();
            let mut meta = instances_text(d.instances.len());
            if let Some(played) = played_ago(newest_of(d)) {
                meta = format!("{meta}  ·  {played}");
            }
            PickCard {
                logo: PickLogo::Launcher(d.launcher),
                title: d.launcher.display_name().to_string(),
                meta,
                trailing: Trailing::Chevron,
                badge: None,
                ghost: false,
                disabled: false,
                on_press: EventHandler::new(move |()| starter.start(&detection, Stage::Another)),
            }
            .into_element()
        })
        .collect();
    let pick_folder: EventHandler<()> = {
        let listed = ctx.sources.clone();
        let extra = ctx.extra;
        let starter = ctx.starter();
        EventHandler::new(move |()| {
            pick_launcher_folder(
                dispatch.clone(),
                extra,
                listed.clone(),
                starter.clone(),
                Stage::Another,
            );
        })
    };
    cards.push(folder_card(pick_folder));

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .maybe_child((!rows.is_empty()).then(|| {
            rect()
                .vertical()
                .width(Size::fill())
                .corner_radius(rounded(14.))
                .background(colors::component_bg())
                .border(
                    border_all_color(1., colors::component_border())
                        .alignment(BorderAlignment::Inner),
                )
                .overflow(Overflow::Clip)
                .children(rows)
                .into_element()
        }))
        .child(
            label()
                .text(if left.is_empty() {
                    t("oneclient.onboarding.import.another.not_listed")
                } else {
                    t("oneclient.onboarding.import.another.also_here")
                })
                .font_size(text_size(14.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_primary())
                .margin(Gaps::new(8., 0., 0., 2.)),
        )
        .children(card_rows(cards, true))
        .into_element()
}

#[derive(PartialEq)]
struct DoneRow {
    /// Rows after the first are ruled off from the one above
    first: bool,
    /// Gone through with nothing picked
    skipped: bool,
    launcher: oneclient_core::ExternalLauncher,
    summary: String,
    on_edit: EventHandler<()>,
}

impl Component for DoneRow {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let on_edit = self.on_edit.clone();
        let dense = onboarding_dense();
        let mut row = rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(if dense { 52. } else { 60. }));
        if !self.first {
            row = row.border(
                Border::new()
                    .fill(colors::component_border())
                    .width(BorderWidth {
                        top: 1.,
                        right: 0.,
                        bottom: 0.,
                        left: 0.,
                    })
                    .alignment(BorderAlignment::Inner),
            );
        }
        row.content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_symmetric(0., 16.))
            .child(
                rect()
                    .center()
                    .width(Size::px(20.))
                    .height(Size::px(20.))
                    .corner_radius(rounded(999.))
                    .background(if self.skipped {
                        colors::component_bg_hover()
                    } else {
                        colors::brand()
                    })
                    .child(
                        crate::components::Icon::new(if self.skipped {
                            IconType::Minus
                        } else {
                            IconType::Check
                        })
                        .size(12.)
                        .color(if self.skipped {
                            colors::fg_secondary()
                        } else {
                            colors::on_brand()
                        }),
                    ),
            )
            .child(logo_tile(launcher_logo(self.launcher, 22.), 34.))
            .child(
                label()
                    .text(self.launcher.display_name())
                    .font_size(text_size(14.5))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .max_lines(1)
                    .color(colors::fg_primary()),
            )
            .child(
                label()
                    .text(self.summary.clone())
                    .font_size(text_size(12.5))
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .width(Size::flex(1.))
                    .color(colors::fg_secondary()),
            )
            .child(
                rect()
                    .padding(Gaps::new_symmetric(5., 10.))
                    .corner_radius(rounded(7.))
                    .background(if *hovering.read() {
                        colors::component_bg_hover()
                    } else {
                        Color::TRANSPARENT
                    })
                    .a11y_role(AccessibilityRole::Button)
                    .cursor(CursorIcon::Pointer)
                    .on_pointer_enter(move |_| hovering.set(true))
                    .on_pointer_leave(move |_| hovering.set(false))
                    .on_press(move |_| on_edit.call(()))
                    .child(
                        label()
                            .text(t("oneclient.onboarding.import.another.edit"))
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .color(colors::brand()),
                    ),
            )
    }
}
