//! Modal dialogs (Actions, Rename, Close Confirmation, Agent Prompt/Spawn) and action dispatch.

use super::App;
use crate::actions::{
    ExecOutcome, actions_for_item, batch_hunk_diff_command, execute_action, execute_batch_default,
};
use crate::config::LaunchTarget;
use crate::model::{ActionKind, ItemPayload, LauncherItem, TabId};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RenameTarget {
    Workspace,
    Tab,
    Pane,
}

#[derive(Clone, Debug)]
pub(super) struct RenameState {
    target_id: String,
    target: RenameTarget,
    input: String,
}

#[derive(Clone, Debug)]
pub(super) struct CloseConfirm {
    target_id: String,
    is_tab: bool,
    label: String,
}


#[derive(Clone, Debug)]
pub(super) enum InputModal {
    AgentPrompt {
        title: String,
        hint: String,
        pane_ids: Vec<String>,
        input: String,
    },
    SpawnAgent {
        title: String,
        hint: String,
        cwd: std::path::PathBuf,
        target: LaunchTarget,
        workspace_id: Option<String>,
        input: String,
    },
}

impl InputModal {
    pub(super) fn as_ui_tuple(&self) -> (&str, &str, &str) {
        match self {
            InputModal::AgentPrompt {
                title, hint, input, ..
            }
            | InputModal::SpawnAgent {
                title, hint, input, ..
            } => (title.as_str(), hint.as_str(), input.as_str()),
        }
    }
}


impl App {
    pub(super) fn active_footer_prompt(&self) -> Option<String> {
        if let Some(ren) = &self.rename_state {
            return Some(format!(
                "Rename: {}▏   [Enter] save · [Esc] cancel",
                ren.input
            ));
        }
        if let Some(cc) = &self.close_confirm {
            return Some(format!(
                "Close '{}'?   [Enter / y] confirm · [Esc / n] cancel",
                cc.label
            ));
        }
        None
    }


    pub(super) fn open_actions_modal(&mut self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        self.all_actions = actions_for_item(item, &self.ctx.config, &self.ctx.tools);
        self.action_query.clear();
        self.action_submenu = None;
        self.filtered_actions = self.all_actions.clone();
        self.action_selected = 0;
        self.actions_open = true;
    }

    pub(super) fn filter_actions(&mut self) {
        let q = self.action_query.trim().to_ascii_lowercase();
        if let Some((_, children, _)) = &self.action_submenu {
            if q.is_empty() {
                self.filtered_actions = children.clone();
            } else {
                self.filtered_actions = children
                    .iter()
                    .filter(|a| a.label.to_ascii_lowercase().contains(&q))
                    .cloned()
                    .collect();
            }
        } else if q.is_empty() {
            self.filtered_actions = self.all_actions.clone();
        } else {
            // Flatten submenu groups while searching so typing e.g. "tab" or "popup" finds leaf targets directly.
            let mut matches = Vec::new();
            for act in &self.all_actions {
                if act.is_group() {
                    for child in &act.children {
                        let combined = format!("{} — {}", act.label, child.label);
                        if combined.to_ascii_lowercase().contains(&q) {
                            let mut leaf = child.clone();
                            leaf.label = combined;
                            matches.push(leaf);
                        }
                    }
                } else if act.label.to_ascii_lowercase().contains(&q) {
                    matches.push(act.clone());
                }
            }
            self.filtered_actions = matches;
        }
        self.action_selected = 0;
    }

    pub(super) fn activate_selected_action_entry(&mut self) {
        let Some(act) = self.filtered_actions.get(self.action_selected).cloned() else {
            return;
        };
        if act.is_group() {
            self.action_submenu = Some((act.label, act.children.clone(), self.action_selected));
            self.action_query.clear();
            self.filtered_actions = act.children;
            self.action_selected = 0;
        } else {
            self.actions_open = false;
            self.action_submenu = None;
            self.run_specific_action(act.kind);
        }
    }

    pub(super) fn pop_action_submenu(&mut self) -> bool {
        if let Some((_, _, parent_sel)) = self.action_submenu.take() {
            self.action_query.clear();
            self.filtered_actions = self.all_actions.clone();
            self.action_selected = parent_sel.min(self.filtered_actions.len().saturating_sub(1));
            true
        } else {
            false
        }
    }

    pub(super) fn run_default_action(&mut self) {
        if !self.marked_ids.is_empty() {
            let marked: Vec<&LauncherItem> = self
                .items
                .iter()
                .filter(|i| self.marked_ids.contains(&i.id))
                .collect();
            if !marked.is_empty() {
                if self.active_tab == TabId::Git
                    && let Some(cmd) = batch_hunk_diff_command(&self.ctx, &marked)
                {
                    self.pending_terminal_cmd = Some(cmd);
                    self.should_quit = true;
                    return;
                }
                match execute_batch_default(&self.ctx, &marked) {
                    Ok(ExecOutcome::CloseLauncher) => self.should_quit = true,
                    Ok(ExecOutcome::RunInCurrentTerminal(cmd)) => {
                        self.pending_terminal_cmd = Some(cmd);
                        self.should_quit = true;
                    }
                    Ok(ExecOutcome::StayOpen) => {
                        self.marked_ids.clear();
                        self.cache.remove(&self.current_cache_key());
                        self.activate_current_tab();
                    }
                    Ok(ExecOutcome::PivotCwd(dir)) => {
                        self.pivot_cwd(&dir);
                    }
                    Err(err) => {
                        self.status_message = Some(format!("Error: {err}"));
                    }
                }
                return;
            }
        }

        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let default_kind = actions_for_item(&item, &self.ctx.config, &self.ctx.tools)
            .into_iter()
            .find(|a| a.is_default)
            .map(|a| a.kind);
        if let Some(kind) = default_kind {
            self.run_specific_action(kind);
        }
    }

    pub(super) fn jump_to_next_blocked_agent(&mut self) {
        if self.visible.is_empty() {
            return;
        }
        let len = self.visible.len();
        for offset in 1..=len {
            let idx = (self.selected + offset) % len;
            let item = &self.items[self.visible[idx].item_idx];
            if item.status_tone == crate::model::StatusTone::Blocked {
                self.selected = idx;
                self.trigger_preview();
                return;
            }
        }
        self.status_message = Some("No blocked agents right now".to_string());
    }

    pub(super) fn open_send_pane_output_modal(&mut self, source_item: &LauncherItem) {
        let ItemPayload::Pane { pane_id, .. } = &source_item.payload else {
            return;
        };
        let raw = self.ctx.client.pane_read(pane_id, 35).unwrap_or_default();
        let clean: Vec<String> = crate::ansi::parse_ansi_lines(&raw)
            .into_iter()
            .map(|l| l.to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        let snippet = clean
            .iter()
            .rev()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        let target_panes: Vec<String> = if let Some(caller) = &self.ctx.caller_pane_id
            && caller != pane_id
        {
            vec![caller.clone()]
        } else {
            vec![pane_id.clone()]
        };
        self.input_modal = Some(InputModal::AgentPrompt {
            title: format!("Send output ({pane_id})"),
            hint: "Enter send · Esc cancel".to_string(),
            pane_ids: target_panes,
            input: format!("Fix/inspect output from {pane_id}: {snippet}"),
        });
    }

    pub(super) fn open_prompt_modal(&mut self) {
        let mut pane_ids: Vec<String> = if self.marked_ids.is_empty() {
            Vec::new()
        } else {
            self.items
                .iter()
                .filter(|it| self.marked_ids.contains(&it.id))
                .filter_map(|it| match &it.payload {
                    ItemPayload::Pane { pane_id, .. } => Some(pane_id.clone()),
                    _ => None,
                })
                .collect()
        };
        if pane_ids.is_empty()
            && let Some(item) = self.selected_item()
            && let ItemPayload::Pane { pane_id, .. } = &item.payload
        {
            pane_ids.push(pane_id.clone());
        }
        if pane_ids.is_empty() {
            self.status_message = Some("Select or mark pane(s) to send a prompt".to_string());
            return;
        }
        let title = if pane_ids.len() == 1 {
            format!("Prompt pane {}", pane_ids[0])
        } else {
            format!("Broadcast prompt to {} panes", pane_ids.len())
        };
        self.input_modal = Some(InputModal::AgentPrompt {
            title,
            hint: "Enter send · Esc cancel".to_string(),
            pane_ids,
            input: String::new(),
        });
    }

    fn open_spawn_agent_modal(&mut self, item: &LauncherItem, target: LaunchTarget) {
        let (cwd, workspace_id) = match &item.payload {
            ItemPayload::Dir { path, .. } | ItemPayload::GitWorktree { path, .. } => {
                (path.clone(), None)
            }
            ItemPayload::Workspace { workspace_id, cwd } => {
                (cwd.clone(), Some(workspace_id.clone()))
            }
            ItemPayload::Tab {
                workspace_id, cwd, ..
            } => (
                cwd.clone().unwrap_or_else(|| self.ctx.cwd.clone()),
                Some(workspace_id.clone()),
            ),
            _ => (self.ctx.cwd.clone(), None),
        };
        let where_label = match target {
            LaunchTarget::Tab => "new tab",
            LaunchTarget::Pane | LaunchTarget::Popup => "new pane",
        };
        self.input_modal = Some(InputModal::SpawnAgent {
            title: format!("Spawn agent ({where_label})"),
            hint: "<kind> [name] · e.g. claude, codex, gemini".to_string(),
            cwd,
            target,
            workspace_id,
            input: self.ctx.tools.default_agent.clone(),
        });
    }

    pub(super) fn handle_input_modal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.input_modal = None;
            }
            KeyCode::Backspace => {
                if let Some(
                    InputModal::AgentPrompt { input, .. } | InputModal::SpawnAgent { input, .. },
                ) = &mut self.input_modal
                {
                    input.pop();
                }
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_modal = None;
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if let Some(
                    InputModal::AgentPrompt { input, .. } | InputModal::SpawnAgent { input, .. },
                ) = &mut self.input_modal
                {
                    input.push(c);
                }
            }
            KeyCode::Enter => {
                let Some(modal) = self.input_modal.take() else {
                    return;
                };
                match modal {
                    InputModal::AgentPrompt {
                        pane_ids, input, ..
                    } => {
                        let trimmed = input.trim();
                        if trimmed.is_empty() {
                            return;
                        }
                        let mut sent = 0usize;
                        for pid in &pane_ids {
                            if self.ctx.client.send_prompt_to_pane(pid, trimmed).is_ok() {
                                sent += 1;
                            }
                        }
                        self.marked_ids.clear();
                        self.status_message = Some(format!("Sent prompt to {sent} pane(s)"));
                    }
                    InputModal::SpawnAgent {
                        cwd,
                        target,
                        workspace_id,
                        input,
                        ..
                    } => {
                        match crate::actions::spawn_agent_at(
                            &self.ctx,
                            target,
                            &cwd,
                            workspace_id.as_deref(),
                            &input,
                        ) {
                            Ok(()) => {
                                self.should_quit = true;
                            }
                            Err(e) => {
                                self.status_message = Some(format!("Spawn failed: {e}"));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn run_quick_action(&mut self, kind: ActionKind) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let resolved = match (kind, &item.payload) {
            (
                ActionKind::CreateTabInDir,
                ItemPayload::File { .. } | ItemPayload::SearchMatch { .. },
            ) => ActionKind::OpenEditorIn(LaunchTarget::Tab),
            (ActionKind::CreateTabInDir, ItemPayload::GitFile { .. }) => {
                ActionKind::OpenHunkFileDiffIn(LaunchTarget::Tab)
            }
            (ActionKind::CreateTabInDir, ItemPayload::GitBranch { .. }) => {
                ActionKind::CompareWithHunkIn(LaunchTarget::Tab)
            }
            (ActionKind::CreateTabInDir, ItemPayload::GitCommit { .. }) => {
                ActionKind::OpenHunkCommitShowIn(LaunchTarget::Tab)
            }
            (ActionKind::OpenEditorIn(_), ItemPayload::Dir { .. }) => {
                ActionKind::OpenBrowserIn(self.ctx.config.launch.browser.default_target())
            }
            (ActionKind::OpenEditorIn(_), ItemPayload::Command { .. }) => {
                ActionKind::RunCommandInNewPane
            }
            _ => kind,
        };
        self.run_specific_action(resolved);
    }

    pub(super) fn run_specific_action(&mut self, kind: ActionKind) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        if kind == ActionKind::ToggleCollapse {
            if let Some(key) = item.tree_key {
                if !self.collapsed_keys.remove(&key) {
                    self.collapsed_keys.insert(key);
                }
                self.refilter_preserving_selection();
            }
            return;
        }
        if kind == ActionKind::PromptAgent {
            self.open_prompt_modal();
            return;
        }
        if kind == ActionKind::SendPaneOutputToAgent {
            self.open_send_pane_output_modal(&item);
            return;
        }
        if let ActionKind::SpawnAgent(target) = kind {
            self.open_spawn_agent_modal(&item, target);
            return;
        }
        if kind == ActionKind::RunCommand
            && let Some(target) = rename_target_for_command(&item.id)
        {
            self.start_command_rename(target);
            return;
        }
        if kind == ActionKind::CloseTarget {
            match &item.payload {
                ItemPayload::Tab { tab_id, .. } => {
                    self.close_confirm = Some(CloseConfirm {
                        target_id: tab_id.clone(),
                        is_tab: true,
                        label: item.title.clone(),
                    });
                    return;
                }
                ItemPayload::Pane { pane_id, .. } => {
                    self.close_confirm = Some(CloseConfirm {
                        target_id: pane_id.clone(),
                        is_tab: false,
                        label: item.title.clone(),
                    });
                    return;
                }
                _ => {}
            }
        }
        if self.ctx.config.features.mru_ranking {
            self.mru.record(&item.id);
        }
        match execute_action(&self.ctx, &item, kind) {
            Ok(ExecOutcome::CloseLauncher) => self.should_quit = true,
            Ok(ExecOutcome::RunInCurrentTerminal(cmd)) => {
                self.pending_terminal_cmd = Some(cmd);
                self.should_quit = true;
            }
            Ok(ExecOutcome::StayOpen) => {
                self.cache.remove(&self.current_cache_key());
                self.activate_current_tab();
            }
            Ok(ExecOutcome::PivotCwd(dir)) => {
                self.pivot_cwd(&dir);
            }
            Err(err) => {
                self.status_message = Some(format!("Error: {err}"));
            }
        }
    }

    pub(super) fn start_inline_rename(&mut self) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        match &item.payload {
            ItemPayload::Workspace { workspace_id, .. } => {
                self.rename_state = Some(RenameState {
                    target_id: workspace_id.clone(),
                    target: RenameTarget::Workspace,
                    input: item.title,
                });
            }
            ItemPayload::Tab { tab_id, .. } => {
                self.rename_state = Some(RenameState {
                    target_id: tab_id.clone(),
                    target: RenameTarget::Tab,
                    input: item.title,
                });
            }
            ItemPayload::Pane { pane_id, .. } => {
                self.rename_state = Some(RenameState {
                    target_id: pane_id.clone(),
                    target: RenameTarget::Pane,
                    input: item.title,
                });
            }
            _ => {}
        }
    }

    fn start_command_rename(&mut self, target: RenameTarget) {
        let snap = self.ctx.client.session_snapshot().ok();
        let (target_id, current_name) = match target {
            RenameTarget::Workspace => {
                let id = self
                    .ctx
                    .caller_workspace_id
                    .clone()
                    .or_else(|| snap.as_ref().and_then(|s| s.focused_workspace_id.clone()));
                let name = id
                    .as_deref()
                    .and_then(|wid| {
                        snap.as_ref()?
                            .workspaces
                            .iter()
                            .find(|w| w.workspace_id == wid)
                            .map(|w| w.display_name().to_string())
                    })
                    .unwrap_or_default();
                (id, name)
            }
            RenameTarget::Tab => {
                let id = snap
                    .as_ref()
                    .and_then(|s| s.focused_tab_id.clone())
                    .or_else(|| {
                        let pid = self.ctx.caller_pane_id.as_deref()?;
                        snap.as_ref()?
                            .all_panes()
                            .find(|p| p.pane_id == pid)
                            .map(|p| p.tab_id.clone())
                    });
                let name = id
                    .as_deref()
                    .and_then(|tid| {
                        let s = snap.as_ref()?;
                        s.tabs
                            .iter()
                            .chain(s.workspaces.iter().flat_map(|w| w.tabs.iter()))
                            .find(|t| t.tab_id == tid)
                            .map(crate::herdr::TabInfo::display_name)
                    })
                    .unwrap_or_default();
                (id, name)
            }
            RenameTarget::Pane => {
                let id = self
                    .ctx
                    .caller_pane_id
                    .clone()
                    .or_else(|| snap.as_ref().and_then(|s| s.focused_pane_id.clone()));
                let name = id
                    .as_deref()
                    .and_then(|pid| {
                        snap.as_ref()?
                            .all_panes()
                            .find(|p| p.pane_id == pid)
                            .map(crate::herdr::PaneInfo::display_title)
                    })
                    .unwrap_or_default();
                (id, name)
            }
        };
        let Some(target_id) = target_id.filter(|id| !id.is_empty()) else {
            self.status_message = Some("No active Herdr target to rename".to_string());
            return;
        };
        self.rename_state = Some(RenameState {
            target_id,
            target,
            input: current_name,
        });
    }

    pub(super) fn handle_rename_key(&mut self, key: KeyEvent) {
        let Some(mut ren) = self.rename_state.take() else {
            return;
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                let name = ren.input.trim();
                if !name.is_empty() {
                    let res = match ren.target {
                        RenameTarget::Workspace => {
                            self.ctx.client.workspace_rename(&ren.target_id, name)
                        }
                        RenameTarget::Tab => self.ctx.client.tab_rename(&ren.target_id, name),
                        RenameTarget::Pane => self.ctx.client.pane_rename(&ren.target_id, name),
                    };
                    if let Err(err) = res {
                        self.status_message = Some(format!("Rename error: {err}"));
                    } else {
                        self.status_message = Some(format!("Renamed to '{name}'"));
                        self.cache.remove(&self.current_cache_key());
                        self.activate_current_tab();
                    }
                }
            }
            KeyCode::Backspace => {
                ren.input.pop();
                self.rename_state = Some(ren);
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {}
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                ren.input.push(c);
                self.rename_state = Some(ren);
            }
            _ => {
                self.rename_state = Some(ren);
            }
        }
    }

    pub(super) fn handle_close_confirm_key(&mut self, key: KeyEvent) {
        let Some(cc) = self.close_confirm.take() else {
            return;
        };
        match key.code {
            KeyCode::Enter | KeyCode::Char('y' | 'Y') => {
                let res = if cc.is_tab {
                    self.ctx.client.tab_close(&cc.target_id)
                } else {
                    self.ctx.client.pane_close(&cc.target_id)
                };
                if let Err(err) = res {
                    self.status_message = Some(format!("Close error: {err}"));
                } else {
                    self.cache.remove(&self.current_cache_key());
                    self.activate_current_tab();
                }
            }
            KeyCode::Esc | KeyCode::Char('n' | 'N') => {}
            _ => {
                self.close_confirm = Some(cc);
            }
        }
    }
}

fn rename_target_for_command(id: &str) -> Option<RenameTarget> {
    match id {
        "herdr_action:rename_workspace" => Some(RenameTarget::Workspace),
        "herdr_action:rename_tab" => Some(RenameTarget::Tab),
        "herdr_action:rename_pane" => Some(RenameTarget::Pane),
        _ => None,
    }
}
