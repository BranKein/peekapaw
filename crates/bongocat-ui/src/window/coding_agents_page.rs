//! The page that connects Claude Code and Codex to the cat (ADR-0103).
//!
//! Connecting writes into the agent's own configuration, so each row names the
//! file before the user presses the button. The service does the file work; the
//! page only shows what it answered.

use super::*;
use gpui_kit::component::Sizable as _;

const fn agent_name(agent: SettingsCodingAgent) -> &'static str {
    match agent {
        SettingsCodingAgent::Claude => "Claude Code",
        SettingsCodingAgent::Codex => "Codex",
    }
}

fn description(status: &SettingsCodingAgentStatus, language: SettingsLanguage) -> String {
    let locale = language.catalog_locale();
    let state = bongocat_i18n::format_text(
        locale,
        match status.state {
            SettingsCodingAgentState::Connected => "coding_agents.status.connected",
            SettingsCodingAgentState::NotConnected => "coding_agents.status.not_connected",
            SettingsCodingAgentState::Outdated => "coding_agents.status.outdated",
            SettingsCodingAgentState::Elsewhere => "coding_agents.status.elsewhere",
            SettingsCodingAgentState::NotFound => "coding_agents.status.not_found",
            SettingsCodingAgentState::Unreadable => "coding_agents.status.unreadable",
        },
        &[
            ("file", status.config_file.clone()),
            ("name", agent_name(status.agent).to_owned()),
        ],
    );
    if status.agent == SettingsCodingAgent::Codex
        && status.state == SettingsCodingAgentState::Connected
    {
        format!(
            "{state}\n{}",
            bongocat_i18n::text(locale, "coding_agents.codex_trust")
        )
    } else {
        state
    }
}

/// The buttons a state offers: what each does, and its label.
fn actions(state: SettingsCodingAgentState) -> &'static [(bool, &'static str)] {
    match state {
        SettingsCodingAgentState::Connected => &[(false, "coding_agents.actions.disconnect")],
        SettingsCodingAgentState::NotConnected => &[(true, "coding_agents.actions.connect")],
        SettingsCodingAgentState::Outdated => &[
            (false, "coding_agents.actions.disconnect"),
            (true, "coding_agents.actions.update"),
        ],
        SettingsCodingAgentState::Elsewhere => &[
            (false, "coding_agents.actions.disconnect"),
            (true, "coding_agents.actions.reconnect"),
        ],
        SettingsCodingAgentState::NotFound | SettingsCodingAgentState::Unreadable => &[],
    }
}

/// Each with the name it has in the catalog.
pub(super) const NOTICE_DESIGNS: [(&str, SettingsNoticeDesign); 4] = [
    (
        "coding_agents.notice_design.options.bubble",
        SettingsNoticeDesign::Bubble,
    ),
    (
        "coding_agents.notice_design.options.pill",
        SettingsNoticeDesign::Pill,
    ),
    (
        "coding_agents.notice_design.options.note",
        SettingsNoticeDesign::Note,
    ),
    (
        "coding_agents.notice_design.options.paws",
        SettingsNoticeDesign::Paws,
    ),
];

pub(super) const WORK_DISPLAYS: [(&str, SettingsWorkDisplay); 4] = [
    (
        "coding_agents.work_display.options.mice",
        SettingsWorkDisplay::Mice,
    ),
    (
        "coding_agents.work_display.options.paper",
        SettingsWorkDisplay::Paper,
    ),
    (
        "coding_agents.work_display.options.yarn",
        SettingsWorkDisplay::Yarn,
    ),
    (
        "coding_agents.work_display.options.none",
        SettingsWorkDisplay::None,
    ),
];

/// A row with a menu for one of the cat's settings.
fn choice<T: Copy + PartialEq + 'static, const N: usize>(
    view: &Entity<SettingsView>,
    locale: &str,
    label: &str,
    options: [(&'static str, T); N],
    field: fn(&mut SettingsCat) -> &mut T,
) -> SettingItem {
    let labels = options
        .iter()
        .map(|(name, _)| ((*name).into(), bongocat_i18n::text(locale, name).into()))
        .collect();
    let (shown, changed) = (view.clone(), view.clone());
    SettingItem::new(
        bongocat_i18n::text(locale, label),
        SettingField::dropdown(
            labels,
            move |app| {
                let snapshot = shown.read(app).snapshot.as_ref();
                let mut cat = snapshot.map_or_else(SettingsCat::default, |s| s.cat);
                let now = *field(&mut cat);
                let option = options.iter().find(|(_, value)| *value == now);
                option.map_or("", |(name, _)| name).into()
            },
            move |name, app| {
                let option = options.iter().find(|(option, _)| *option == name.as_ref());
                changed.update(app, |view, cx| {
                    if let Some((_, value)) = option
                        && let Some(mut cat) = view.snapshot.as_ref().map(|snapshot| snapshot.cat)
                    {
                        *field(&mut cat) = *value;
                        view.set_cat(cat, cx);
                    }
                });
            },
        ),
    )
}

pub(super) fn group(
    view: &Entity<SettingsView>,
    statuses: Option<&[SettingsCodingAgentStatus]>,
    busy: bool,
    language: SettingsLanguage,
) -> SettingGroup {
    let locale = language.catalog_locale();
    let keywords =
        SettingsNavigationPage::CodingAgents.search_keywords(language, std::iter::empty());
    let rows = SettingsCodingAgent::ALL.map(|agent| {
        let status = statuses
            .and_then(|statuses| statuses.iter().find(|status| status.agent == agent))
            .cloned();
        let view = view.clone();
        let text = status
            .as_ref()
            .map(|status| description(status, language))
            .unwrap_or_default();
        let actions = status.map_or(&[][..], |status| actions(status.state));
        SettingItem::new(
            agent_name(agent),
            SettingField::element(
                move |options: &RenderOptions, _: &mut Window, _: &mut App| {
                    let size = options.size();
                    div()
                        .flex()
                        .gap_2()
                        .children(actions.iter().map(|(connect, label)| {
                            let view = view.clone();
                            Button::new(SharedString::from(format!("{agent:?}-{label}")))
                                .label(bongocat_i18n::text(locale, label))
                                .with_size(size)
                                .when(*connect, |button| button.primary())
                                .disabled(busy)
                                .on_click(move |_, _, app| {
                                    view.update(app, |view, cx| {
                                        view.set_coding_agent_connected(agent, *connect, cx);
                                    });
                                })
                        }))
                        .into_any_element()
                },
            ),
        )
        .description(text)
    });
    let test = SettingItem::new(
        bongocat_i18n::text(locale, "coding_agents.test.label"),
        SettingField::element({
            let view = view.clone();
            move |options: &RenderOptions, _: &mut Window, _: &mut App| {
                let view = view.clone();
                Button::new("coding-agents-test")
                    .label(bongocat_i18n::text(locale, "coding_agents.actions.test"))
                    .with_size(options.size())
                    .on_click(move |_, _, app| {
                        view.update(app, |view, cx| view.test_coding_agent_reaction(cx));
                    })
                    .into_any_element()
            }
        }),
    )
    .description(bongocat_i18n::text(
        locale,
        "coding_agents.test.description",
    ));
    let size = SettingItem::new(
        bongocat_i18n::text(locale, "coding_agents.notice_scale.label"),
        SettingField::number_input(
            NumberFieldOptions {
                min: 50.0,
                max: 200.0,
                step: 25.0,
            },
            {
                let view = view.clone();
                move |app| {
                    let snapshot = view.read(app).snapshot.as_ref();
                    snapshot.map_or(100.0, |s| f64::from(s.cat.notice_scale_percent))
                }
            },
            {
                let view = view.clone();
                move |value, app| {
                    view.update(app, |view, cx| view.set_notice_scale_value(value, cx));
                }
            },
        ),
    )
    .description(bongocat_i18n::text(
        locale,
        "coding_agents.notice_scale.description",
    ));
    let design = choice(
        view,
        locale,
        "coding_agents.notice_design.label",
        NOTICE_DESIGNS,
        |cat| &mut cat.notice_design,
    );
    let work = choice(
        view,
        locale,
        "coding_agents.work_display.label",
        WORK_DISPLAYS,
        |cat| &mut cat.work_display,
    );
    SettingGroup::new().items(
        rows.into_iter()
            .chain([design, size, work, test])
            .map(|row| row.keywords(keywords.clone())),
    )
}

/// How the agents are now, and those whose file could not be changed.
type Changed = (Vec<SettingsCodingAgentStatus>, Vec<SettingsCodingAgent>);

/// Each agent has a file of its own, so one that fails stops no other.
async fn change(
    client: &SettingsClient,
    agents: &[SettingsCodingAgent],
    connected: bool,
) -> Result<Changed, SettingsError> {
    let mut failed = Vec::new();
    for agent in agents {
        let result = client.set_coding_agent_connected(*agent, connected).await;
        if result.is_err() {
            failed.push(*agent);
        }
    }
    Ok((client.read_coding_agents().await?, failed))
}

/// Which agents' files could not be changed.
pub(super) fn change_failed(
    failed: &[SettingsCodingAgent],
    statuses: &[SettingsCodingAgentStatus],
    language: SettingsLanguage,
) -> String {
    let named: Vec<String> = statuses
        .iter()
        .filter(|status| failed.contains(&status.agent))
        .map(|status| format!("{} ({})", agent_name(status.agent), status.config_file))
        .collect();
    bongocat_i18n::format_text(
        language.catalog_locale(),
        "coding_agents.change_failed",
        &[("agents", named.join(", "))],
    )
}

/// What an update changes, one line for each agent.
fn update_text(agents: &[SettingsCodingAgentStatus], language: SettingsLanguage) -> Vec<String> {
    let locale = language.catalog_locale();
    let text = |key| bongocat_i18n::text(locale, key).to_owned();
    let mut lines = vec![text("coding_agents.update.description")];
    lines.extend(
        agents
            .iter()
            .map(|status| format!("{}: {}", agent_name(status.agent), status.config_file)),
    );
    if agents
        .iter()
        .any(|status| status.agent == SettingsCodingAgent::Codex)
    {
        lines.push(text("coding_agents.update.codex_trust"));
    }
    lines
}

impl SettingsView {
    /// Ask whether to update the hooks of `agents`. Nothing changes without a yes.
    pub fn offer_coding_agent_update(
        &mut self,
        agents: Vec<SettingsCodingAgentStatus>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Never on top of another dialog; the page offers the same until the next start.
        if window.has_active_dialog(cx) {
            return;
        }
        let language = self.display_language();
        let locale = language.catalog_locale();
        let lines = update_text(&agents, language);
        let agents: Rc<[_]> = agents.iter().map(|status| status.agent).collect();
        let view = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let answer = |update: bool| {
                let (view, agents) = (view.clone(), Rc::clone(&agents));
                move |cx: &mut App| {
                    let _ = view.update(cx, |view, cx| {
                        view.answer_coding_agent_update(&agents, update, cx);
                    });
                }
            };
            let button = |id, key, update| {
                let answer = answer(update);
                Button::new(id)
                    .label(bongocat_i18n::text(locale, key))
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        answer(cx);
                    })
            };
            let lines = lines.clone();
            let later = answer(false);
            dialog
                .title(bongocat_i18n::text(locale, "coding_agents.update.title"))
                .w(px(460.))
                .button_props(
                    DialogButtonProps::default()
                        // Somebody who still types must not agree with the Enter key.
                        .on_ok(|_, _, _| false)
                        // Escape, the close button and a click beside the dialog.
                        .on_cancel(move |_, _, cx| {
                            later(cx);
                            true
                        }),
                )
                .content(move |content, _, _| {
                    content.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(lines.iter().map(|line| div().child(line.clone()))),
                    )
                })
                .footer(
                    div()
                        .flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(button(
                            "coding-agent-update-later",
                            "coding_agents.update.later",
                            false,
                        ))
                        .child(
                            button(
                                "coding-agent-update-now",
                                "coding_agents.actions.update",
                                true,
                            )
                            .primary(),
                        ),
                )
        });
    }

    pub(super) fn answer_coding_agent_update(
        &mut self,
        agents: &[SettingsCodingAgent],
        update: bool,
        cx: &mut Context<Self>,
    ) {
        let client = self.client.clone();
        let agents = agents.to_vec();
        self.request_coding_agents(
            async move {
                if update {
                    return change(&client, &agents, true).await;
                }
                client.decline_coding_agent_update().await?;
                change(&client, &[], true).await
            },
            cx,
        );
    }

    pub(super) fn read_coding_agents(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        self.request_coding_agents(async move { change(&client, &[], true).await }, cx);
    }

    pub(super) fn set_coding_agent_connected(
        &mut self,
        agent: SettingsCodingAgent,
        connected: bool,
        cx: &mut Context<Self>,
    ) {
        let client = self.client.clone();
        self.request_coding_agents(
            async move { change(&client, &[agent], connected).await },
            cx,
        );
    }

    fn request_coding_agents(
        &mut self,
        request: impl Future<Output = Result<Changed, SettingsError>> + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.coding_agents_busy {
            return;
        }
        self.coding_agents_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                view.coding_agents_busy = false;
                match result {
                    Ok((statuses, failed)) => {
                        view.coding_agents_failed = failed;
                        view.coding_agents = Some(statuses);
                    }
                    Err(error) => {
                        // The rows keep their last answer; an empty one stops
                        // the page from asking again on every frame.
                        view.coding_agents.get_or_insert_default();
                        view.pending_notification = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn test_coding_agent_reaction(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            if let Err(error) = client.test_coding_agent_reaction().await {
                let _ = this.update(cx, |view, cx| {
                    view.pending_notification = Some(error);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
