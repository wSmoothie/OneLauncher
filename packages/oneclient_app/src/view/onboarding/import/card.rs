//! One instance on the "Which instances?" screen: its picture, what it is,
//! and once picked, where it goes and whether OneClient's features come
//! with it

use freya::animation::{
    AnimNum, Ease, Function, OnChange, OnCreation, use_animation, use_animation_with_dependencies,
};
use freya::prelude::*;
use oneclient_common::domain::{GameLoader, ProviderId};
use oneclient_core::clusters::features::{FeatureSupport, UnsupportedReason};
use oneclient_core::{ExternalInstance, ExternalLauncher};

use super::Toast;
use super::frame::keyboard_ring;
use super::plan::{ImportKey, ImportPlan, InstancePick, SourceId, features_possible};
use super::sources::{details_line, launcher_logo, loader_chip, played_ago};
use crate::components::{
    ART_PREVIEW_EDGE, DynamicArt, Icon, IconType, TooltipPlacement, toggle_controlled,
    use_tooltip_anchor,
};
use crate::hooks::{
    loaded_image, package_meta_batch, use_cached_image, use_onboarding_selection,
    use_package_meta_batch,
};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::{border_all_color, entrance_motion_layer, window_logical_size};
use crate::view::onboarding::onboarding_dense;

pub(crate) const BANNER_H: f32 = 104.;
pub(crate) const BODY_H: f32 = 86.;
pub(crate) const FOOTER_H: f32 = 44.;
pub(crate) const DENSE_H: f32 = 62.;
pub(crate) const DENSE_FOOTER_H: f32 = 36.;
const AVATAR: f32 = 44.;
/// Cards after this many arrive with the grid instead of one by one
const STAGGERED: usize = 12;

/// How tall a row of cards is, so every card in it lines up
pub(crate) fn row_height(any_selected: bool) -> f32 {
    if onboarding_dense() {
        DENSE_H + if any_selected { DENSE_FOOTER_H } else { 0. }
    } else {
        BANNER_H + BODY_H + if any_selected { FOOTER_H } else { 0. }
    }
}

#[derive(PartialEq)]
pub(crate) struct InstanceCard {
    pub(crate) instance: ExternalInstance,
    pub(crate) source: SourceId,
    pub(crate) key: ImportKey,
    pub(crate) pick: InstancePick,
    /// The OneClient version it can be the main one of: `(id, version)`
    pub(crate) target: Option<(i64, String)>,
    /// Who has that version now, when it is someone else
    pub(crate) claimed_by: Option<String>,
    pub(crate) support: Option<FeatureSupport>,
    pub(crate) plan: State<ImportPlan>,
    /// The card whose destination menu is open
    pub(crate) menu: State<Option<ImportKey>>,
    /// A short note under the grid
    pub(crate) toast: State<Option<Toast>>,
    /// Names by import key, for saying who lost a version
    pub(crate) names: Vec<(ImportKey, String)>,
    pub(crate) index: usize,
}

impl Component for InstanceCard {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let a11y_id = use_a11y();
        let focus = use_focus(a11y_id);
        let reduce_motion = *use_onboarding_selection().reduce_motion.read();
        let instance = &self.instance;
        let unsupported = instance.unsupported_loader.is_some();
        let selected = self.pick.selected && !unsupported;
        let hovered = *hovering.read() && !unsupported;
        let dense = onboarding_dense();

        let (bg, border) = if selected {
            (
                colors::brand().with_a(if hovered { 50 } else { 36 }),
                colors::brand(),
            )
        } else if hovered {
            (
                colors::component_bg_hover(),
                colors::component_border_hover(),
            )
        } else {
            (colors::component_bg(), colors::component_border())
        };

        // One after another as the screen comes in
        let delay = self.index.min(STAGGERED) as f32 * 20.;
        let total = 220. + delay;
        let entrance = use_animation(move |conf| {
            conf.on_creation(OnCreation::Run);
            AnimNum::new(0., 1.)
                .time(total as u64)
                .function(Function::Linear)
        });
        let t_ms = entrance.get().value() * total;
        let p = ((t_ms - delay) / 220.).clamp(0., 1.);
        let p = if reduce_motion || self.index > STAGGERED {
            1.
        } else {
            1. - (1. - p).powi(3)
        };

        // In with the row as it grows, and out with it as it shrinks, so a
        // card put back fades its footer rather than dropping it
        let footer_in = use_animation_with_dependencies(&selected, |conf, on| {
            conf.on_change(OnChange::Rerun);
            conf.on_creation(OnCreation::Finish);
            let (from, to) = if *on { (0., 1.) } else { (1., 0.) };
            AnimNum::new(from, to)
                .time(160)
                .ease(Ease::Out)
                .function(Function::Cubic)
        });
        let footer_p = match (reduce_motion, selected) {
            (true, true) => 1.,
            (true, false) => 0.,
            _ => footer_in.get().value(),
        };

        let plan = self.plan;
        let source = self.source.clone();
        let key = self.key.clone();
        let mut card = rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .corner_radius(rounded(14.))
            .overflow(Overflow::Clip)
            .background(bg)
            .border(border_all_color(1.5, border).alignment(BorderAlignment::Inner))
            .border(keyboard_ring(focus()))
            .a11y_id(a11y_id)
            .a11y_focusable(!unsupported)
            .a11y_role(AccessibilityRole::CheckBox);
        if unsupported {
            card = card.opacity(0.5).cursor(CursorIcon::NotAllowed);
        } else {
            card = card
                .cursor(CursorIcon::Pointer)
                .on_pointer_enter(move |_| hovering.set(true))
                .on_pointer_leave(move |_| hovering.set(false))
                .on_press(move |_| {
                    let mut plan = plan;
                    let on = !selected;
                    plan.write().set_selected(&source, &key, on);
                });
        }

        // Opens and closes with its row, clipped, so while it goes it never
        // sits over the card's text
        let footer_h = if dense { DENSE_FOOTER_H } else { FOOTER_H };
        let footer = (selected || footer_p > 0.01).then(|| {
            rect()
                .width(Size::fill())
                .height(Size::px(footer_h * footer_p))
                .overflow(Overflow::Clip)
                .opacity(footer_p)
                // Leaving: seen, not used
                .interactive(selected)
                .child(self.footer(dense))
                .into_element()
        });

        let content = if dense {
            card.child(self.dense_row(selected))
                .maybe_child(footer)
                .into_element()
        } else {
            card.child(self.banner(selected))
                .child(self.body())
                .child(rect().height(Size::flex(1.)))
                .maybe_child(footer)
                .into_element()
        };

        rect()
            .width(Size::fill())
            .height(Size::fill())
            .child(entrance_motion_layer(0., (1. - p) * 8., p, content))
    }
}

impl InstanceCard {
    fn banner(&self, selected: bool) -> Element {
        let instance = &self.instance;
        let art = match &instance.hints.banner {
            Some(banner) => version_art(&instance.mc_version)
                .picked_cover(Some(banner.clone()))
                .into_element(),
            None => version_art(&instance.mc_version).into_element(),
        };
        let unsupported = instance.unsupported_loader.is_some();

        rect()
            .width(Size::fill())
            .height(Size::px(BANNER_H))
            .child(art)
            .maybe_child((!unsupported).then(|| {
                rect()
                    .position(Position::new_absolute().left(10.).top(10.))
                    .layer(Layer::Relative(2))
                    .padding(Gaps::new_all(4.))
                    .corner_radius(rounded(8.))
                    .background(colors::page().with_a(170))
                    .child(check_box(selected))
                    .into_element()
            }))
            .maybe_child(loader_chip(instance).map(|chip| {
                rect()
                    .position(Position::new_absolute().right(10.).top(10.))
                    .layer(Layer::Relative(2))
                    .padding(Gaps::new_symmetric(3., 9.))
                    .corner_radius(rounded(999.))
                    .background(colors::page().with_a(180))
                    .child(
                        label()
                            .text(chip)
                            .font_size(text_size(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .color(colors::fg_primary()),
                    )
                    .into_element()
            }))
            .into_element()
    }

    fn body(&self) -> Element {
        let instance = &self.instance;
        let avatar = Avatar {
            instance: instance.clone(),
            size: AVATAR,
        };
        let has_avatar = avatar.has_picture();

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::px(BODY_H))
            .padding(Gaps::new(0., 14., 0., 14.))
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .height(Size::px(32.))
                    .content(Content::Flex)
                    .cross_align(Alignment::End)
                    .spacing(10.)
                    .maybe_child(has_avatar.then(|| {
                        // Half over the picture, ringed in the page colour
                        // The offset sits on a plain wrapper: a clip on the
                        // moved rect itself would cut off the part that moved
                        rect()
                            .width(Size::px(AVATAR))
                            .height(Size::px(AVATAR))
                            .offset_y(-18.)
                            .layer(Layer::Relative(3))
                            .child(
                                rect()
                                    .width(Size::fill())
                                    .height(Size::fill())
                                    .corner_radius(rounded(12.))
                                    .background(colors::page())
                                    .border(
                                        border_all_color(2., colors::page())
                                            .alignment(BorderAlignment::Outer),
                                    )
                                    .overflow(Overflow::Clip)
                                    .child(avatar),
                            )
                            .into_element()
                    }))
                    .child(
                        label()
                            .text(instance.name.clone())
                            .font_size(text_size(14.5))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::flex(1.))
                            .color(colors::fg_primary()),
                    ),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .spacing(3.)
                    .padding(Gaps::new(8., 0., 0., 0.))
                    .child(meta_line(instance))
                    .child(detail_label(status_text(instance))),
            )
            .into_element()
    }

    fn dense_row(&self, selected: bool) -> Element {
        let instance = &self.instance;
        let unsupported = instance.unsupported_loader.is_some();
        let avatar = Avatar {
            instance: instance.clone(),
            size: 36.,
        };
        let thumb: Element = if avatar.has_picture() {
            avatar.into_element()
        } else {
            version_art(&instance.mc_version).into_element()
        };
        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(DENSE_H))
            .content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_symmetric(0., 12.))
            .maybe_child((!unsupported).then(|| check_box(selected)))
            .child(
                rect()
                    .width(Size::px(36.))
                    .height(Size::px(36.))
                    .corner_radius(rounded(9.))
                    .overflow(Overflow::Clip)
                    .child(thumb),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.))
                    .spacing(2.)
                    .child(
                        label()
                            .text(instance.name.clone())
                            .font_size(text_size(13.5))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::fill())
                            .color(colors::fg_primary()),
                    )
                    .child(detail_label(
                        if unsupported || instance.hints.not_installed {
                            status_text(instance)
                        } else {
                            details_line(instance)
                        },
                    )),
            )
            .into_element()
    }

    fn footer(&self, dense: bool) -> Element {
        rect()
            .vertical()
            .width(Size::fill())
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(1.))
                    .background(colors::brand().with_a(60)),
            )
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .height(Size::px(if dense { DENSE_FOOTER_H } else { FOOTER_H } - 1.))
                    .content(Content::Flex)
                    .cross_align(Alignment::Center)
                    .spacing(8.)
                    .padding(Gaps::new(0., 10., 0., 6.))
                    .child(rect().width(Size::flex(1.)).child(Destination {
                        instance: self.instance.clone(),
                        source: self.source.clone(),
                        key: self.key.clone(),
                        main: self.pick.main,
                        target: self.target.clone(),
                        claimed_by: self.claimed_by.clone(),
                        plan: self.plan,
                        menu: self.menu,
                        toast: self.toast,
                        names: self.names.clone(),
                    }))
                    .child(FeaturesControl {
                        instance: self.instance.clone(),
                        source: self.source.clone(),
                        key: self.key.clone(),
                        main: self.pick.main.is_some(),
                        on: self.pick.features,
                        support: self.support.clone(),
                        plan: self.plan,
                    }),
            )
            .into_element()
    }
}

fn version_art(version: &str) -> DynamicArt {
    match oneclient_common::parse_mc_version(version) {
        Some(parsed) => DynamicArt::for_version(parsed.major, parsed.key(), None),
        None => DynamicArt::fallback(),
    }
    .max_edge(ART_PREVIEW_EDGE)
}

/// What it is: version, loader or client, mods and worlds; a Lunar-run
/// Badlion or vanilla profile leads with that client's logo
fn meta_line(instance: &ExternalInstance) -> Element {
    let badge = instance
        .hints
        .badge
        .filter(|b| *b != instance.launcher && *b != ExternalLauncher::MinecraftLauncher);
    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .content(Content::Flex)
        .spacing(5.)
        .maybe_child(badge.map(|b| launcher_logo(b, 14.)))
        .child(detail_label(details_line(instance)))
        .into_element()
}

/// The last line: when it was played, or why it can't come
pub(crate) fn status_text(instance: &ExternalInstance) -> String {
    match &instance.unsupported_loader {
        Some(loader) => tf("oneclient.onboarding.import.unsupported", &[&loader]),
        None if instance.hints.not_installed => {
            t("oneclient.onboarding.import.card.not_installed").to_string()
        }
        None => played_ago(instance.hints.last_played)
            .unwrap_or_else(|| t("oneclient.onboarding.import.card.never_played").to_string()),
    }
}

pub(crate) fn detail_label(text: String) -> Element {
    label()
        .text(text)
        .font_size(text_size(12.))
        .max_lines(1)
        .text_overflow(TextOverflow::Ellipsis)
        .width(Size::flex(1.))
        .color(colors::fg_secondary_readable())
        .into_element()
}

pub(crate) fn check_box(checked: bool) -> Element {
    // An empty box is the only sign it can be ticked: a firm outline
    let (bg, border) = if checked {
        (colors::brand(), colors::brand())
    } else {
        (colors::component_bg(), colors::control_outline())
    };
    rect()
        .center()
        .width(Size::px(18.))
        .height(Size::px(18.))
        .corner_radius(rounded(5.))
        .background(bg)
        .border(border_all_color(1.5, border))
        .maybe_child(checked.then(|| {
            Icon::new(IconType::Check)
                .size(12.)
                .color(colors::on_brand())
                .into_element()
        }))
        .into_element()
}

/// A three-way check: everything, some, nothing
pub(crate) fn tri_check(all: bool, some: bool) -> Element {
    if all || !some {
        return check_box(all);
    }
    rect()
        .center()
        .width(Size::px(18.))
        .height(Size::px(18.))
        .corner_radius(rounded(5.))
        .background(colors::brand())
        .border(border_all_color(1.5, colors::brand()))
        .child(
            rect()
                .width(Size::px(8.))
                .height(Size::px(2.))
                .corner_radius(rounded(1.))
                .background(colors::on_brand()),
        )
        .into_element()
}

/// The instance's own picture: its icon from the other launcher or its
/// modpack's icon online. Nothing else stands in for it
#[derive(PartialEq)]
struct Avatar {
    instance: ExternalInstance,
    size: f32,
}

impl Avatar {
    fn remote_project(&self) -> Option<String> {
        if self.instance.icon.is_some() {
            return None;
        }
        self.instance
            .linked_pack
            .as_ref()
            .filter(|pack| pack.provider == ProviderId::Modrinth)
            .map(|pack| pack.project_id.clone())
    }

    fn has_picture(&self) -> bool {
        self.instance.icon.is_some() || self.remote_project().is_some()
    }
}

impl Component for Avatar {
    fn render(&self) -> impl IntoElement {
        let project = self.remote_project();
        let meta =
            use_package_meta_batch(ProviderId::Modrinth, project.clone().into_iter().collect());
        let url = project.as_ref().and_then(|id| {
            package_meta_batch(&meta)
                .get(id)
                .and_then(|meta| meta.icon_url.clone())
        });
        let icon_query = use_cached_image(url.clone(), 256);
        let local = use_hook({
            let icon = self.instance.icon.clone();
            move || {
                icon.and_then(|path| {
                    let bytes = std::fs::read(&path).ok()?;
                    let small = image_edge(&bytes).is_some_and(|edge| edge <= 64);
                    Some((path.display().to_string(), bytes::Bytes::from(bytes), small))
                })
            }
        });

        let picture: Element = match (&local, loaded_image(url.as_deref(), &icon_query)) {
            (Some((key, bytes, small)), _) => ImageViewer::new((key.clone(), bytes.clone()))
                .width(Size::fill())
                .height(Size::fill())
                .aspect_ratio(AspectRatio::Max)
                .image_cover(ImageCover::Center)
                // Prism's pixel icons stay crisp
                .sampling_mode(if *small {
                    SamplingMode::Nearest
                } else {
                    SamplingMode::default()
                })
                .into_element(),
            (None, Some((key, bytes))) => ImageViewer::new((key, bytes))
                .width(Size::fill())
                .height(Size::fill())
                .aspect_ratio(AspectRatio::Max)
                .image_cover(ImageCover::Center)
                .into_element(),
            (None, None) => rect()
                .width(Size::fill())
                .height(Size::fill())
                .background(colors::page_elevated())
                .into_element(),
        };
        rect()
            .width(Size::px(self.size))
            .height(Size::px(self.size))
            .corner_radius(rounded(self.size * 0.27))
            .overflow(Overflow::Clip)
            .background(colors::page_elevated())
            .child(picture)
    }
}

/// The width of a PNG, read from its header
fn image_edge(bytes: &[u8]) -> Option<u32> {
    let header = bytes.get(16..20)?;
    bytes
        .starts_with(b"\x89PNG")
        .then(|| u32::from_be_bytes([header[0], header[1], header[2], header[3]]))
}

/// "New instance ▾" or "Into OneClient 1.8.9 ▾", and its menu. Every
/// picked card has one, so the choice is never a dead label
#[derive(PartialEq)]
struct Destination {
    instance: ExternalInstance,
    source: SourceId,
    key: ImportKey,
    main: Option<i64>,
    target: Option<(i64, String)>,
    claimed_by: Option<String>,
    plan: State<ImportPlan>,
    menu: State<Option<ImportKey>>,
    toast: State<Option<Toast>>,
    names: Vec<(ImportKey, String)>,
}

/// What sits under the grid and must stay clear of the menu: the tally
/// and Back/Next
fn bottom_reserve() -> f32 {
    if onboarding_dense() { 104. } else { 128. }
}

impl Component for Destination {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let mut trigger_area = use_state(|| None::<Area>);
        let mut list_area = use_state(|| None::<Area>);
        let trigger_id = use_a11y();
        let trigger_focus = use_focus(trigger_id);
        let option_ids = [use_a11y(), use_a11y()];
        // Opened from the keyboard: focus goes into the menu
        let mut by_keyboard = use_state(|| false);
        let mut menu = self.menu;
        let open = menu.read().as_deref() == Some(self.key.as_str());
        if !open && list_area.peek().is_some() {
            list_area.set(None);
        }
        let current = match (&self.target, self.main) {
            (Some((_, version)), Some(_)) => {
                tf("oneclient.onboarding.import.card.into", &[version])
            }
            _ => t("oneclient.onboarding.import.card.new_instance").to_string(),
        };
        let key = self.key.clone();
        let sized_key = self.key.clone();
        let mut close_key = self.menu;
        let (_, _, main_possible) = self.main_option();

        // Below the card when it fits above the tally and Back/Next, else
        // above it; never past the window's sides
        let (offset_x, offset_y) = match (*trigger_area.read(), *list_area.read()) {
            (Some(trigger), Some(list)) => {
                let window = window_logical_size();
                let below = window.height - bottom_reserve() - trigger.max_y();
                let above = trigger.min_y() - 8.;
                let up =
                    list.height() + 4. > below && (list.height() + 4. <= above || above > below);
                let y = if up {
                    -(trigger.height() + list.height() + 8.)
                } else {
                    0.
                };
                let x = (window.width - 12. - (trigger.min_x() + list.width())).min(0.);
                (x, y)
            }
            _ => (0., 0.),
        };

        let trigger = rect()
            .horizontal()
            .height(Size::px(28.))
            .max_width(Size::fill())
            .cross_align(Alignment::Center)
            .spacing(4.)
            .padding(Gaps::new_symmetric(0., 8.))
            .corner_radius(rounded(7.))
            .background(if *hovering.read() || open {
                colors::component_bg_hover()
            } else {
                Color::TRANSPARENT
            })
            .border(keyboard_ring(trigger_focus()))
            .a11y_id(trigger_id)
            .a11y_focusable(true)
            .a11y_role(AccessibilityRole::Button)
            .cursor(CursorIcon::Pointer)
            .on_sized(move |e: Event<SizedEventData>| {
                // The card scrolled while its menu was open: the menu
                // closes rather than float away from it
                let moved = trigger_area
                    .peek()
                    .is_some_and(|was: Area| (was.min_y() - e.area.min_y()).abs() > 0.5);
                trigger_area.set_if_modified(Some(e.area));
                if moved && menu.peek().as_deref() == Some(sized_key.as_str()) {
                    menu.set(None);
                }
            })
            .on_pointer_enter(move |_| hovering.set(true))
            .on_pointer_leave(move |_| hovering.set(false))
            .on_press(move |e: Event<PressEventData>| {
                e.stop_propagation();
                let now = menu.peek().as_deref() == Some(key.as_str());
                by_keyboard.set(matches!(&*e, PressEventData::Keyboard(_)));
                menu.set(if now { None } else { Some(key.clone()) });
            })
            .child(
                label()
                    .text(current)
                    .font_size(text_size(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .color(colors::fg_primary()),
            )
            .child(
                Icon::new(IconType::ChevronDown)
                    .size(14.)
                    .color(colors::fg_secondary_readable()),
            );

        rect()
            .width(Size::fill())
            .on_global_key_down(move |e: Event<KeyboardEventData>| {
                if !open {
                    return;
                }
                match &e.key {
                    Key::Named(NamedKey::Escape) => {
                        close_key.set(None);
                        trigger_id.request_focus();
                    }
                    // Up and down move between the two choices; one that
                    // can't be picked is skipped
                    Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp) => {
                        let at = option_ids.iter().position(|id| id.is_focused());
                        let next = match at {
                            Some(0) if main_possible => 1,
                            Some(_) => 0,
                            None => 0,
                        };
                        option_ids[next].request_focus();
                    }
                    _ => {}
                }
            })
            .child(trigger)
            .maybe_child(open.then(|| {
                self.menu_list(
                    offset_x,
                    offset_y,
                    list_area,
                    trigger_id,
                    option_ids,
                    *by_keyboard.read(),
                )
            }))
    }
}

impl Destination {
    /// The second option's words: what using it as a main version does, or
    /// why it can't be one
    fn main_option(&self) -> (String, String, bool) {
        let Some((_, version)) = self.target.clone() else {
            let reason = if self.instance.hints.not_installed {
                t("oneclient.onboarding.import.card.main_not_installed").to_string()
            } else {
                tf(
                    "oneclient.onboarding.import.card.main_none",
                    &[&self.instance.mc_version],
                )
            };
            return (
                t("oneclient.onboarding.import.card.use_as_any").to_string(),
                reason,
                false,
            );
        };
        let mut notes: Vec<String> = Vec::new();
        match &self.claimed_by {
            Some(other) => {
                notes.push(tf(
                    "oneclient.onboarding.import.card.main_note",
                    &[&version],
                ));
                notes.push(tf("oneclient.onboarding.import.card.main_taken", &[other]));
            }
            None => notes.push(tf(
                "oneclient.onboarding.import.card.main_note",
                &[&version],
            )),
        }
        let mods = self.instance.hints.mods;
        if mods > 0 {
            notes.push(tf("oneclient.onboarding.import.card.main_mods", &[&mods]));
        }
        if self.instance.mc_version != version {
            notes.push(tf(
                "oneclient.onboarding.import.card.main_newer",
                &[&version],
            ));
        }
        (
            tf("oneclient.onboarding.import.card.use_as", &[&version]),
            notes.join(" "),
            true,
        )
    }

    fn menu_list(
        &self,
        offset_x: f32,
        offset_y: f32,
        mut list_area: State<Option<Area>>,
        trigger_id: AccessibilityId,
        option_ids: [AccessibilityId; 2],
        by_keyboard: bool,
    ) -> Element {
        let target = self.target.as_ref().map(|(id, _)| *id);
        let (main_label, main_note, main_possible) = self.main_option();
        let is_main = self.main.is_some() && self.main == target;

        let choose = |main: Option<i64>| {
            let mut plan = self.plan;
            let mut menu = self.menu;
            let mut toast = self.toast;
            let source = self.source.clone();
            let key = self.key.clone();
            let names = self.names.clone();
            move |e: Event<PressEventData>| {
                e.stop_propagation();
                let before = plan.peek().clone();
                let displaced = plan.write().set_main(&source, &key, main);
                if let Some(other) = displaced
                    && let Some((_, name)) = names.iter().find(|(k, _)| *k == other)
                {
                    toast.set(Some(Toast {
                        text: tf("oneclient.onboarding.import.card.now_separate", &[name]),
                        undo: before,
                    }));
                }
                menu.set(None);
                trigger_id.request_focus();
            }
        };
        let mut close = self.menu;

        rect()
            .width(Size::px(0.))
            .height(Size::px(0.))
            .child(
                rect()
                    .layer(Layer::Overlay)
                    .position(Position::new_global().top(0.).left(0.))
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .on_press(move |e: Event<PressEventData>| {
                        e.stop_propagation();
                        close.set(None);
                    }),
            )
            .child(
                // The offset goes on a plain layer around the panel, as the
                // shared dropdown does, so the panel moves as one piece
                rect()
                    .layer(Layer::Overlay)
                    .width(Size::px(310.))
                    .margin(Gaps::new(4., 0., 0., 0.))
                    .offset_x(offset_x)
                    .offset_y(offset_y)
                    .content(Content::Fit)
                    .on_sized(move |e: Event<SizedEventData>| {
                        list_area.set_if_modified(Some(e.area));
                    })
                    .child(
                        rect()
                            .vertical()
                            .width(Size::fill())
                            .padding(Gaps::new_all(4.))
                            .corner_radius(rounded(10.))
                            .border(border_all_color(1., colors::component_border_hover()))
                            .background(colors::page_elevated())
                            .shadow(Shadow::from((
                                0.,
                                6.,
                                18.,
                                0.,
                                Color::from_argb(70, 0, 0, 0),
                            )))
                            .spacing(2.)
                            .child(MenuOption {
                                text: t("oneclient.onboarding.import.card.new_instance")
                                    .to_string(),
                                note: Some(
                                    if self.instance.hints.mods > 0 {
                                        t("oneclient.onboarding.import.card.new_note")
                                    } else {
                                        t("oneclient.onboarding.import.card.new_note_plain")
                                    }
                                    .to_string(),
                                ),
                                on: self.main.is_none(),
                                disabled: false,
                                a11y_id: option_ids[0],
                                auto_focus: by_keyboard && !is_main,
                                on_press: EventHandler::new(choose(None)),
                            })
                            .child(MenuOption {
                                text: main_label,
                                note: Some(main_note),
                                on: is_main,
                                disabled: !main_possible,
                                a11y_id: option_ids[1],
                                auto_focus: by_keyboard && is_main,
                                on_press: EventHandler::new(choose(target)),
                            }),
                    ),
            )
            .into_element()
    }
}

#[derive(PartialEq)]
struct MenuOption {
    text: String,
    note: Option<String>,
    on: bool,
    /// Shown with its reason, not pickable
    disabled: bool,
    a11y_id: AccessibilityId,
    /// Takes focus as the menu opens (from the keyboard)
    auto_focus: bool,
    on_press: EventHandler<Event<PressEventData>>,
}

impl Component for MenuOption {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let focus = use_focus(self.a11y_id);
        let on_press = self.on_press.clone();
        let disabled = self.disabled;
        let lit = (*hovering.read() || focus().is_focused()) && !disabled;
        let mut option = rect()
            .horizontal()
            .width(Size::fill())
            .content(Content::Flex)
            .spacing(8.)
            .padding(Gaps::new(8., 10., 8., 10.))
            .corner_radius(rounded(7.))
            .background(if lit {
                colors::component_bg_hover()
            } else {
                Color::TRANSPARENT
            })
            .border(keyboard_ring(focus()).filter(|_| !disabled))
            .a11y_id(self.a11y_id)
            .a11y_focusable(!disabled)
            .a11y_auto_focus(self.auto_focus && !disabled)
            .a11y_role(AccessibilityRole::MenuItem);
        option = if disabled {
            option
                .cursor(CursorIcon::NotAllowed)
                .on_press(|e: Event<PressEventData>| e.stop_propagation())
        } else {
            option
                .cursor(CursorIcon::Pointer)
                .on_pointer_enter(move |_| hovering.set(true))
                .on_pointer_leave(move |_| hovering.set(false))
                .on_press(move |e| on_press.call(e))
        };
        option
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.))
                    .spacing(3.)
                    .child(
                        label()
                            .text(self.text.clone())
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .color(if disabled {
                                colors::fg_primary_disabled()
                            } else {
                                colors::fg_primary()
                            }),
                    )
                    .maybe_child(self.note.clone().map(|note| {
                        label()
                            .text(note)
                            .font_size(text_size(11.5))
                            .width(Size::fill())
                            .color(colors::fg_secondary_readable())
                            .into_element()
                    })),
            )
            .child(rect().width(Size::px(16.)).child(if self.on {
                Icon::new(IconType::Check)
                    .size(15.)
                    .color(colors::brand_text())
                    .into_element()
            } else {
                rect().into_element()
            }))
    }
}

/// OneClient's features for this instance: a switch; for OneClient's own
/// versions, that they are included; otherwise why it can't have them,
/// said on the card rather than only on hover
#[derive(PartialEq)]
struct FeaturesControl {
    instance: ExternalInstance,
    source: SourceId,
    key: ImportKey,
    main: bool,
    on: bool,
    support: Option<FeatureSupport>,
    plan: State<ImportPlan>,
}

impl Component for FeaturesControl {
    fn render(&self) -> impl IntoElement {
        let possible = features_possible(self.support.as_ref());
        let tip: String = if self.main {
            t("oneclient.onboarding.import.card.features.included_tip").to_string()
        } else if !possible {
            unsupported_text(&self.instance, self.support.as_ref())
        } else {
            match &self.support {
                None | Some(FeatureSupport::Unknown) => {
                    t("oneclient.cluster.settings.features.checking").to_string()
                }
                // Said before it happens, not after
                Some(FeatureSupport::SupportedWithLoaderSwitch(loader)) => format!(
                    "{} {}",
                    t("oneclient.onboarding.import.card.features.tip"),
                    tf(
                        "oneclient.cluster.settings.features.loader_switch",
                        &[&match loader {
                            GameLoader::Vanilla => {
                                t("oneclient.onboarding.import.vanilla").to_string()
                            }
                            loader => loader.to_string(),
                        }],
                    )
                ),
                _ => t("oneclient.onboarding.import.card.features.tip").to_string(),
            }
        };
        // Right-aligned to the switch at the card's right edge, so it never
        // reaches past the column
        let tooltip = use_tooltip_anchor(Some(tip.into()), TooltipPlacement::BottomEnd);

        let mut area = tooltip
            .attach(rect())
            .horizontal()
            .height(Size::px(28.))
            .cross_align(Alignment::Center)
            .spacing(6.)
            .on_press(|e: Event<PressEventData>| e.stop_propagation());

        if self.main {
            return area
                .child(
                    Icon::new(IconType::IconLogo)
                        .size(13.)
                        .color(colors::brand_text()),
                )
                .child(
                    label()
                        .text(t("oneclient.onboarding.import.card.features.included"))
                        .font_size(text_size(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .max_lines(1)
                        .color(colors::fg_primary()),
                );
        }

        if !possible {
            return area
                .child(
                    label()
                        .text(short_unsupported(&self.instance, self.support.as_ref()))
                        .font_size(text_size(12.5))
                        .max_lines(1)
                        .color(colors::fg_secondary_readable()),
                )
                .child(
                    Icon::new(IconType::InfoCircle)
                        .size(13.)
                        .color(colors::fg_secondary_readable()),
                );
        }

        let mut plan = self.plan;
        let source = self.source.clone();
        let key = self.key.clone();
        let on = self.on;
        // The mark and a short word, like "Features included", so the
        // destination beside it keeps its words
        area = area
            .child(
                Icon::new(IconType::IconLogo)
                    .size(13.)
                    .color(colors::brand_text()),
            )
            .child(
                label()
                    .text(t("oneclient.onboarding.import.card.features.label"))
                    .font_size(text_size(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .max_lines(1)
                    .color(colors::fg_primary()),
            );
        area.child(
            toggle_controlled(
                on,
                EventHandler::new(move |()| {
                    plan.write().set_features(&source, &key, !on);
                }),
            )
            .roomy(),
        )
    }
}

/// "Features need Fabric": what the card says when it can't have them,
/// in the words of what would be needed
fn short_unsupported(instance: &ExternalInstance, support: Option<&FeatureSupport>) -> String {
    match support {
        Some(FeatureSupport::Unsupported(UnsupportedReason::WrongLoader { supported })) => tf(
            "oneclient.onboarding.import.card.features.needs",
            &[&supported.to_string()],
        ),
        _ => tf(
            "oneclient.onboarding.import.card.features.not_yet",
            &[&instance.mc_version],
        ),
    }
}

/// Why an instance can't have OneClient's features
pub(crate) fn unsupported_text(
    instance: &ExternalInstance,
    support: Option<&FeatureSupport>,
) -> String {
    let loader = match instance.loader {
        GameLoader::Vanilla => t("oneclient.onboarding.import.vanilla").to_string(),
        loader => loader.to_string(),
    };
    match support {
        Some(FeatureSupport::Unsupported(UnsupportedReason::WrongLoader { supported })) => tf(
            "oneclient.onboarding.import.card.features.wrong_loader",
            &[&loader, &instance.mc_version, &supported.to_string()],
        ),
        _ => tf(
            "oneclient.onboarding.import.card.features.unavailable",
            &[&loader, &instance.mc_version],
        ),
    }
}
