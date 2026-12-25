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
            (true, "coding_agents.actions.reconnect"),
        ],
        SettingsCodingAgentState::NotFound | SettingsCodingAgentState::Unreadable => &[],
    }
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
    SettingGroup::new().items(
        rows.into_iter()
            .chain([size, test])
            .map(|row| row.keywords(keywords.clone())),
    )
}

impl SettingsView {
    pub(super) fn read_coding_agents(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        self.request_coding_agents(async move { client.read_coding_agents().await }, cx);
    }

    pub(super) fn set_coding_agent_connected(
        &mut self,
        agent: SettingsCodingAgent,
        connected: bool,
        cx: &mut Context<Self>,
    ) {
        let client = self.client.clone();
        self.request_coding_agents(
            async move { client.set_coding_agent_connected(agent, connected).await },
            cx,
        );
    }

    fn request_coding_agents(
        &mut self,
        request: impl Future<Output = Result<Vec<SettingsCodingAgentStatus>, SettingsError>> + 'static,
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
                    Ok(statuses) => view.coding_agents = Some(statuses),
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
