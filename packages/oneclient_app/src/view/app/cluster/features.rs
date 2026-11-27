use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_common::domain::GameLoader;
use oneclient_core::clusters::features::{FeatureSupport, UnsupportedReason};
use oneclient_db::models::ClusterKind;

use crate::components::{
    Button, Icon, IconType, OverlayPopup, Spinner, TooltipPlacement, toggle_controlled,
    use_tooltip_anchor,
};
use crate::hooks::{
    ClusterAction, mutation_error, mutation_is_running, settled_or_loading, use_cluster_mutation,
    use_feature_loader_before, use_feature_support, use_game_snapshot, use_installs_snapshot,
    use_launcher,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::app::settings::settings_row;

#[derive(PartialEq)]
pub(super) struct FeaturesRow {
    pub id: i64,
    pub name: String,
    pub version: String,
    pub loader: GameLoader,
    pub kind: ClusterKind,
    pub on: bool,
}

impl Component for FeaturesRow {
    fn render(&self) -> impl IntoElement {
        let id = self.id;
        let launcher = use_launcher();
        let revision = crate::launcher::state().map_or(0, |state| state.bundles.catalog_revision());
        let query = use_feature_support(id, revision);
        let support = if self.kind == ClusterKind::OneClient {
            FeatureSupport::BuiltIn
        } else {
            settled_or_loading(&query).unwrap_or(FeatureSupport::Unknown)
        };
        let loader_query = use_feature_loader_before(id, self.on);
        let loader_before = settled_or_loading(&loader_query)
            .flatten()
            .map(loader_name);
        let on = self.on;
        let mutation = use_cluster_mutation();
        let pending = mutation_is_running(&mutation);
        // What the last attempt tried to do, so a failure can say which and
        // try that again
        let mut attempted = use_state(|| None::<bool>);
        let failed = mutation_error(&mutation)
            .is_some()
            .then(|| *attempted.read())
            .flatten();
        let game = use_game_snapshot();
        let installs = use_installs_snapshot();
        let busy = if game.is_active(id) || game.is_launch_pending(id) {
            Some(Busy::Game)
        } else if game.any_update_check()
            || installs.cluster_installing(id)
            || installs.is_modpack_job(id)
            || launcher.syncing_bundles
        {
            Some(Busy::Content)
        } else {
            None
        };
        let mut confirming = use_state(|| false);
        let enable_mutation = mutation;
        let press = move |()| {
            if on {
                confirming.set(true);
            } else {
                attempted.set(Some(true));
                enable_mutation.mutate(ClusterAction::SetFeatures {
                    cluster_id: id,
                    on: true,
                });
            }
        };
        let retry_mutation = mutation;
        let retry = move |()| {
            let target = attempted.peek().unwrap_or(!on);
            retry_mutation.mutate(ClusterAction::SetFeatures {
                cluster_id: id,
                on: target,
            });
        };
        let confirm = move |()| {
            confirming.set(false);
            if busy.is_none() && !pending {
                attempted.set(Some(false));
                mutation.mutate(ClusterAction::SetFeatures {
                    cluster_id: id,
                    on: false,
                });
            }
        };

        FeaturesView {
            name: self.name.clone(),
            version: self.version.clone(),
            loader: loader_name(self.loader),
            support,
            on,
            pending,
            busy,
            failed,
            confirming: *confirming.read(),
            loader_before,
            on_press: press.into(),
            on_retry: retry.into(),
            on_cancel: (move |()| confirming.set(false)).into(),
            on_confirm: confirm.into(),
        }
    }
}

fn loader_name(loader: GameLoader) -> String {
    match loader {
        GameLoader::Vanilla => t("oneclient.onboarding.import.vanilla").to_string(),
        loader => loader.to_string(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    Game,
    Content,
}

#[derive(PartialEq)]
struct FeaturesView {
    name: String,
    version: String,
    loader: String,
    support: FeatureSupport,
    on: bool,
    pending: bool,
    busy: Option<Busy>,
    /// The last change failed: `true` when it was turning them on
    failed: Option<bool>,
    confirming: bool,
    /// What turning them off switches the instance back to
    loader_before: Option<String>,
    on_press: EventHandler<()>,
    on_retry: EventHandler<()>,
    on_cancel: EventHandler<()>,
    on_confirm: EventHandler<()>,
}

impl FeaturesView {
    /// The row's second line: what the switch does, or why it can't be
    /// used right now, never only in a tooltip
    fn description(&self) -> String {
        if self.support == FeatureSupport::BuiltIn {
            return t("oneclient.cluster.settings.features.builtin").to_owned();
        }
        if self.pending {
            return if self.on {
                t("oneclient.cluster.settings.features.disabling").to_owned()
            } else {
                t("oneclient.cluster.settings.features.enabling").to_owned()
            };
        }
        if let Some(enabling) = self.failed {
            return if enabling {
                t("oneclient.cluster.settings.features.retry").to_owned()
            } else {
                t("oneclient.cluster.settings.features.retry_disable").to_owned()
            };
        }
        match self.busy {
            Some(Busy::Game) => {
                return tf("oneclient.cluster.settings.features.close_game", &[&self.name]);
            }
            Some(Busy::Content) => {
                return t("oneclient.cluster.settings.features.wait_content").to_owned();
            }
            None => {}
        }
        if self.on {
            return t("oneclient.cluster.settings.features.description").to_owned();
        }
        match &self.support {
            FeatureSupport::Unknown => t("oneclient.cluster.settings.features.checking").to_owned(),
            FeatureSupport::Unsupported(UnsupportedReason::NoBundlesForVersion) => tf(
                "oneclient.cluster.settings.features.no_bundles",
                &[&self.version],
            ),
            FeatureSupport::Unsupported(UnsupportedReason::WrongLoader { supported }) => tf(
                "oneclient.cluster.settings.features.wrong_loader",
                &[&self.loader, &self.version, supported],
            ),
            FeatureSupport::SupportedWithLoaderSwitch(loader) => format!(
                "{} {}",
                t("oneclient.cluster.settings.features.description"),
                tf(
                    "oneclient.cluster.settings.features.loader_switch",
                    &[&loader_name(*loader)]
                )
            ),
            _ => t("oneclient.cluster.settings.features.description").to_owned(),
        }
    }
}

impl Component for FeaturesView {
    fn render(&self) -> impl IntoElement {
        let built_in = self.support == FeatureSupport::BuiltIn;
        let unavailable = !self.on && matches!(self.support, FeatureSupport::Unsupported(_));
        let available = self.on
            || matches!(
                self.support,
                FeatureSupport::Supported | FeatureSupport::SupportedWithLoaderSwitch(_)
            );
        let disabled = !available || self.busy.is_some() || self.pending;
        let tooltip = if built_in || self.pending {
            None
        } else {
            self.busy.map(|busy| match busy {
                Busy::Game => tf("oneclient.cluster.settings.features.close_game", &[&self.name])
                    .into_boxed_str(),
                Busy::Content => t("oneclient.cluster.settings.features.wait_content").into(),
            })
        };
        let anchor = use_tooltip_anchor(tooltip, TooltipPlacement::Bottom);

        let control: Element = if built_in {
            // On, and staying on: the accent, a lock, and the words
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(8.)
                .child(
                    Icon::new(IconType::Lock01)
                        .size(12.)
                        .color(colors::fg_secondary_readable()),
                )
                .child(
                    label()
                        .text(t("oneclient.cluster.settings.features.always_on"))
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary_readable()),
                )
                .child(static_switch(true, 0.5))
                .into_element()
        } else if unavailable {
            label()
                .text(t("oneclient.cluster.settings.features.unavailable"))
                .font_size(text_size(12.5))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_secondary_readable())
                .into_element()
        } else if self.pending {
            // Where it is going, while it gets there
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(8.)
                .child(Spinner::new(12.))
                .child(static_switch(!self.on, 0.6))
                .into_element()
        } else {
            let retry = self.on_retry.clone();
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(10.)
                .maybe_child(self.failed.map(|_| {
                    Button::new()
                        .small()
                        .secondary()
                        .enabled(self.busy.is_none())
                        .on_press(move |_| retry.call(()))
                        .text(t("oneclient.common.try_again"))
                        .into_element()
                }))
                .child(
                    anchor.attach(
                        rect()
                            .min_width(Size::px(44.))
                            .min_height(Size::px(32.))
                            .main_align(Alignment::Center)
                            .cross_align(Alignment::End)
                            .child(
                                toggle_controlled(self.on, self.on_press.clone())
                                    .disabled(disabled),
                            ),
                    ),
                )
                .into_element()
        };

        rect()
            .vertical()
            .width(Size::fill())
            .child(settings_row(
                IconType::IconLogo,
                t("oneclient.cluster.settings.features.title"),
                self.description(),
                control,
            ))
            .maybe_child(self.confirming.then(|| self.confirm_dialog()))
    }
}

/// A switch drawn in a state it can't be moved out of right now
fn static_switch(on: bool, opacity: f32) -> Element {
    rect()
        .width(Size::px(40.))
        .height(Size::px(22.))
        .corner_radius(rounded(11.))
        .padding(Gaps::new_all(3.))
        .main_align(if on { Alignment::End } else { Alignment::Start })
        .cross_align(Alignment::Center)
        .horizontal()
        .background(if on {
            colors::brand().with_a((255. * opacity) as u8)
        } else {
            colors::control_off()
        })
        .border(border_all_color(
            1.,
            if on {
                Color::TRANSPARENT
            } else {
                colors::control_border()
            },
        ))
        .child(
            rect()
                .width(Size::px(16.))
                .height(Size::px(16.))
                .corner_radius(rounded(8.))
                .background(if on {
                    colors::on_brand_strong()
                } else {
                    colors::fg_secondary()
                }),
        )
        .into_element()
}

impl FeaturesView {
    fn confirm_dialog(&self) -> Element {
        let close = self.on_cancel.clone();
        let cancel = self.on_cancel.clone();
        let confirm = self.on_confirm.clone();
        // The instance's name stands out in the sentence
        let body = t("oneclient.cluster.settings.features.confirm.body");
        let (before, after) = body.split_once("%s").unwrap_or((body, ""));
        let mut text = paragraph()
            .width(Size::fill())
            .font_size(text_size(13.))
            .color(colors::fg_secondary_readable())
            .span(Span::new(before.to_string()))
            .span(
                Span::new(self.name.clone())
                    .font_weight(FontWeight::SEMI_BOLD)
                    .color(colors::fg_primary()),
            )
            .span(Span::new(after.to_string()));
        if let Some(loader) = &self.loader_before {
            text = text.span(Span::new(format!(
                " {}",
                tf("oneclient.cluster.settings.features.loader_back", &[loader])
            )));
        }
        OverlayPopup::new()
            .on_close(move |()| close.call(()))
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(420.))
                            .max_width(Size::window_percent(92.))
                            .spacing(16.)
                            .padding(Gaps::new_all(20.))
                            .corner_radius(rounded(16.))
                            .background(colors::page_elevated())
                            .border(border_all_color(1., colors::component_border()))
                            .child(
                                label()
                                    .text(t("oneclient.cluster.settings.features.confirm.title"))
                                    .font_size(text_size(18.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(text)
                            .maybe_child(self.busy.map(|busy| {
                                label()
                                    .text(match busy {
                                        Busy::Game => tf(
                                            "oneclient.cluster.settings.features.close_game",
                                            &[&self.name],
                                        ),
                                        Busy::Content => {
                                            t("oneclient.cluster.settings.features.wait_content")
                                                .to_owned()
                                        }
                                    })
                                    .font_size(text_size(12.5))
                                    .color(colors::code_warn())
                                    .into_element()
                            }))
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .main_align(Alignment::End)
                                    .spacing(8.)
                                    .child(
                                        Button::new()
                                            .secondary()
                                            .min_height(Size::px(36.))
                                            .on_press(move |_| cancel.call(()))
                                            .text(t("oneclient.common.cancel")),
                                    )
                                    .child(
                                        Button::new()
                                            .danger()
                                            .min_height(Size::px(36.))
                                            .enabled(self.busy.is_none())
                                            .on_press(move |_| confirm.call(()))
                                            .text(t(
                                                "oneclient.cluster.settings.features.confirm.button",
                                            )),
                                    ),
                            ),
                    ),
            )
            .into_element()
    }
}

/// "OneClient features" beside an instance's name while they are on: the
/// same mark as everywhere else, and a way to the switch
pub(crate) fn features_chip(cluster_id: i64) -> Element {
    Button::new()
        .small()
        .secondary()
        .tooltip(t("oneclient.cluster.settings.features.chip_tip"))
        .tooltip_placement(TooltipPlacement::Bottom)
        .child(
            Icon::new(IconType::IconLogo)
                .size(13.)
                .color(colors::fg_primary()),
        )
        .text(t("oneclient.cluster.settings.features.title"))
        .on_press(move |_| {
            let _ = RouterContext::get().push(Route::ClusterSettings { cluster_id });
        })
        .into_element()
}
