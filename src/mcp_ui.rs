use crate::app::{filter_pill, seg_button};
use crate::catalog::AgentSpec;
use crate::config::AppConfig;
use crate::detector::AgentStatus;
use crate::i18n::{Language, Strings};
use crate::mcp_registry::{
    McpCatalogEntry, McpEnvField, McpSearchResult, McpServerConfig, McpSource, McpTransport,
    curated_catalog, format_args_line, is_secret_key, parse_args_line, sanitize_mcp_id,
    search_remote,
};
use crate::mcp_sync::{
    AgentMcpReport, MCP_SUPPORTED_AGENT_IDS, remove_agent_mcp, scan_all_mcps, upsert_agent_mcp,
};
use crate::theme::Palette;
use crate::ui_icons::{self, Icon};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Key, Layout, Margin, RichText, Stroke, Vec2,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpSubTab {
    Installed,
    Discover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpSourceFilter {
    All,
    Curated,
    Registry,
    Npm,
}

#[derive(Debug, Clone)]
struct McpKvRow {
    key: String,
    value: String,
    description: String,
    is_secret: bool,
    is_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum McpEditorMode {
    Install,
    Edit,
    Manual,
}

struct McpEditorModal {
    mode: McpEditorMode,
    original_name: Option<String>,
    name: String,
    transport: McpTransport,
    command: String,
    args_line: String,
    url: String,
    env_rows: Vec<McpKvRow>,
    header_rows: Vec<McpKvRow>,
    targets: HashSet<String>,
    initial_targets: HashSet<String>,
    show_secrets: bool,
    error: Option<String>,
}

struct McpConfirmRemove {
    agent_id: String,
    agent_name: String,
    server_name: String,
}

pub struct McpState {
    pub sub_tab: McpSubTab,
    pub agent_filter: Option<String>,
    source_filter: McpSourceFilter,
    reports: HashMap<String, AgentMcpReport>,
    scan_rx: Option<Receiver<Vec<AgentMcpReport>>>,
    pub scanning: bool,
    search_query: String,
    pub focus_search: bool,
    curated: Vec<McpCatalogEntry>,
    remote_results: Vec<McpCatalogEntry>,
    search_rx: Option<Receiver<McpSearchResult>>,
    pub searching: bool,
    searched_once: bool,
    last_remote_warning: Option<String>,
    editor: Option<McpEditorModal>,
    confirm_remove: Option<McpConfirmRemove>,
    revealed_cards: HashSet<String>,
}

impl Default for McpState {
    fn default() -> Self {
        Self {
            sub_tab: McpSubTab::Installed,
            agent_filter: None,
            source_filter: McpSourceFilter::All,
            reports: HashMap::new(),
            scan_rx: None,
            scanning: false,
            search_query: String::new(),
            focus_search: false,
            curated: curated_catalog(),
            remote_results: Vec::new(),
            search_rx: None,
            searching: false,
            searched_once: false,
            last_remote_warning: None,
            editor: None,
            confirm_remove: None,
            revealed_cards: HashSet::new(),
        }
    }
}

impl McpState {
    pub fn count_for_agent(&self, agent_id: &str) -> usize {
        self.reports
            .get(agent_id)
            .map(|r| r.servers.len())
            .unwrap_or(0)
    }

    pub fn total_installed(&self) -> usize {
        self.reports.values().map(|r| r.servers.len()).sum()
    }

    pub fn agents_with_server(&self, server_name: &str) -> Vec<String> {
        let needle = server_name.to_ascii_lowercase();
        MCP_SUPPORTED_AGENT_IDS
            .iter()
            .filter_map(|&id| {
                let has = self.reports.get(id).is_some_and(|r| {
                    r.servers
                        .iter()
                        .any(|s| s.name.to_ascii_lowercase() == needle)
                });
                has.then(|| id.to_string())
            })
            .collect()
    }

    pub fn handle_escape(&mut self) -> bool {
        if self.confirm_remove.is_some() {
            self.confirm_remove = None;
            return true;
        }
        if self.editor.is_some() {
            self.editor = None;
            return true;
        }
        if !self.search_query.is_empty() {
            self.search_query.clear();
            return true;
        }
        false
    }

    pub fn start_scan(&mut self, lang: Language) {
        if self.scanning {
            return;
        }
        let ids: Vec<String> = MCP_SUPPORTED_AGENT_IDS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.scanning = true;
        thread::spawn(move || {
            let results = scan_all_mcps(&ids, lang);
            let _ = tx.send(results);
        });
    }

    pub fn start_remote_search(&mut self, include_npm: bool, force: bool) {
        let query = self.search_query.trim().to_string();
        let (tx, rx) = mpsc::channel();
        self.search_rx = Some(rx);
        self.searching = true;
        self.searched_once = true;
        thread::spawn(move || {
            let res = search_remote(&query, include_npm, force);
            let _ = tx.send(res);
        });
    }

    pub fn poll(&mut self, ctx: &egui::Context, lang: Language) -> Option<(String, bool)> {
        let mut feedback = None;
        let s = Strings::new(lang);

        if self.scanning
            && let Some(rx) = &self.scan_rx
        {
            match rx.try_recv() {
                Ok(results) => {
                    self.reports = results
                        .into_iter()
                        .map(|r| (r.agent_id.clone(), r))
                        .collect();
                    self.scanning = false;
                    self.scan_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scanning = false;
                    self.scan_rx = None;
                }
            }
        }

        if self.searching
            && let Some(rx) = &self.search_rx
        {
            match rx.try_recv() {
                Ok(res) => {
                    let count = res.entries.len();
                    let has_warn = !res.warnings.is_empty();
                    self.remote_results = res.entries;
                    self.last_remote_warning = if res.warnings.is_empty() {
                        None
                    } else {
                        Some(res.warnings.join(" | "))
                    };
                    self.searching = false;
                    self.search_rx = None;
                    feedback = Some((
                        s.mcp_search_done(count, &res.warnings),
                        has_warn && count == 0,
                    ));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.searching = false;
                    self.search_rx = None;
                }
            }
        }

        feedback
    }

    pub fn open_install_modal(
        &mut self,
        entry: &McpCatalogEntry,
        statuses: &HashMap<String, AgentStatus>,
    ) {
        let existing_agents = self.agents_with_server(&entry.id);
        let base_cfg = if let Some(first_agent) = existing_agents.first()
            && let Some(existing) = self.reports.get(first_agent).and_then(|r| {
                r.servers
                    .iter()
                    .find(|sv| sv.name.eq_ignore_ascii_case(&entry.id))
            }) {
            existing.clone()
        } else {
            entry.to_server_config()
        };

        let env_rows = build_kv_rows(&entry.env_fields, &base_cfg.env);
        let header_rows = build_kv_rows(&entry.header_fields, &base_cfg.headers);

        let initial_targets: HashSet<String> = existing_agents.into_iter().collect();
        let targets = if !initial_targets.is_empty() {
            initial_targets.clone()
        } else if let Some(ref f) = self.agent_filter {
            std::iter::once(f.clone()).collect()
        } else {
            default_target_agents(statuses)
        };

        self.editor = Some(McpEditorModal {
            mode: if initial_targets.is_empty() {
                McpEditorMode::Install
            } else {
                McpEditorMode::Edit
            },
            original_name: (!initial_targets.is_empty()).then(|| base_cfg.name.clone()),
            name: base_cfg.name,
            transport: base_cfg.transport,
            command: base_cfg.command,
            args_line: format_args_line(&base_cfg.args),
            url: base_cfg.url,
            env_rows,
            header_rows,
            targets,
            initial_targets,
            show_secrets: false,
            error: None,
        });
    }

    pub fn open_edit_modal(&mut self, server: &McpServerConfig) {
        let initial_targets: HashSet<String> =
            self.agents_with_server(&server.name).into_iter().collect();
        let env_rows = server
            .env
            .iter()
            .map(|(k, v)| McpKvRow {
                key: k.clone(),
                value: v.clone(),
                description: String::new(),
                is_secret: is_secret_key(k),
                is_required: false,
            })
            .collect();
        let header_rows = server
            .headers
            .iter()
            .map(|(k, v)| McpKvRow {
                key: k.clone(),
                value: v.clone(),
                description: String::new(),
                is_secret: is_secret_key(k),
                is_required: false,
            })
            .collect();

        self.editor = Some(McpEditorModal {
            mode: McpEditorMode::Edit,
            original_name: Some(server.name.clone()),
            name: server.name.clone(),
            transport: server.transport,
            command: server.command.clone(),
            args_line: format_args_line(&server.args),
            url: server.url.clone(),
            env_rows,
            header_rows,
            targets: initial_targets.clone(),
            initial_targets,
            show_secrets: false,
            error: None,
        });
    }

    pub fn open_manual_modal(&mut self, statuses: &HashMap<String, AgentStatus>) {
        let targets = if let Some(ref f) = self.agent_filter {
            std::iter::once(f.clone()).collect()
        } else {
            default_target_agents(statuses)
        };
        self.editor = Some(McpEditorModal {
            mode: McpEditorMode::Manual,
            original_name: None,
            name: String::new(),
            transport: McpTransport::Stdio,
            command: "npx".to_string(),
            args_line: "-y ".to_string(),
            url: String::new(),
            env_rows: Vec::new(),
            header_rows: Vec::new(),
            targets,
            initial_targets: HashSet::new(),
            show_secrets: false,
            error: None,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_view(
        &mut self,
        ui: &mut egui::Ui,
        catalog: &[AgentSpec],
        statuses: &HashMap<String, AgentStatus>,
        config: &mut AppConfig,
        config_dirty: &mut bool,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        let s = Strings::new(lang);
        let mut feedback: Option<(String, bool)> = None;

        // Sub-barra minimalista: tabs subrayadas Instalados | Buscar + Manual
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

            let total_installed = self.total_installed();
            let inst_label = format!("{}  {total_installed}", s.mcp_sub_installed());
            if seg_button(ui, &inst_label, self.sub_tab == McpSubTab::Installed, p).clicked() {
                self.sub_tab = McpSubTab::Installed;
            }
            if seg_button(
                ui,
                s.mcp_sub_discover(),
                self.sub_tab == McpSubTab::Discover,
                p,
            )
            .clicked()
            {
                self.sub_tab = McpSubTab::Discover;
                if !self.searched_once && !self.searching {
                    self.start_remote_search(config.mcp_include_npm, false);
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                if filter_pill(
                    ui,
                    s.mcp_manual_btn(),
                    true,
                    p.active_neutral_bg,
                    p.active_neutral_fg,
                    p,
                )
                .on_hover_text(s.mcp_tip_manual())
                .clicked()
                {
                    self.open_manual_modal(statuses);
                }
            });
        });

        let line_y = ui.cursor().top();
        let full_rect = ui.max_rect();
        ui.painter().line_segment(
            [
                egui::Pos2::new(full_rect.left(), line_y),
                egui::Pos2::new(full_rect.right(), line_y),
            ],
            Stroke::new(1.0_f32, p.bar_border),
        );
        ui.add_space(10.0);

        match self.sub_tab {
            McpSubTab::Installed => {
                if let Some(fb) = self.render_installed_tab(ui, catalog, statuses, config, lang, p)
                {
                    feedback = Some(fb);
                }
            }
            McpSubTab::Discover => {
                if let Some(fb) =
                    self.render_discover_tab(ui, catalog, statuses, config, config_dirty, lang, p)
                {
                    feedback = Some(fb);
                }
            }
        }

        feedback
    }

    fn render_installed_tab(
        &mut self,
        ui: &mut egui::Ui,
        catalog: &[AgentSpec],
        statuses: &HashMap<String, AgentStatus>,
        config: &AppConfig,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        let s = Strings::new(lang);
        let mut feedback: Option<(String, bool)> = None;

        // Pills de filtro por agente
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            if filter_pill(
                ui,
                &format!("{} {}", s.mcp_filter_all(), self.total_installed()),
                self.agent_filter.is_none(),
                p.active_neutral_bg,
                p.active_neutral_fg,
                p,
            )
            .clicked()
            {
                self.agent_filter = None;
            }
            for &aid in MCP_SUPPORTED_AGENT_IDS {
                let count = self.count_for_agent(aid);
                let active = self.agent_filter.as_deref() == Some(aid);
                let detected = statuses.get(aid).is_some_and(|st| st.installed);
                let label = if count > 0 {
                    format!("{} {count}", short_agent_name(aid, catalog))
                } else {
                    short_agent_name(aid, catalog).to_string()
                };
                let (bg, fg) = if detected {
                    (p.active_neutral_bg, p.active_neutral_fg)
                } else {
                    (p.surface_hover, p.text_secondary)
                };
                let resp = filter_pill(ui, &label, active, bg, fg, p);
                if detected && !active {
                    let dot_pos = egui::Pos2::new(resp.rect.left() + 4.0, resp.rect.top() + 5.0);
                    ui.painter().circle_filled(dot_pos, 2.0, p.accent_green_dot);
                }
                if resp.clicked() {
                    self.agent_filter = Some(aid.to_string());
                }
            }
        });

        ui.add_space(6.0);

        let target_ids: Vec<String> = match &self.agent_filter {
            Some(id) => vec![id.clone()],
            None => MCP_SUPPORTED_AGENT_IDS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        };

        let mut edit_target: Option<McpServerConfig> = None;
        let mut remove_target: Option<McpConfirmRemove> = None;
        let mut add_for_agent: Option<String> = None;
        let mut open_path: Option<String> = None;
        let mut copy_text: Option<String> = None;
        let mut toggle_reveal: Option<String> = None;
        let mut shown_any_server = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for aid in &target_ids {
                    let report = self.reports.get(aid);
                    let server_count = report.map(|r| r.servers.len()).unwrap_or(0);
                    let has_err = report.is_some_and(|r| r.error.is_some());
                    let is_agent_installed = statuses.get(aid).is_some_and(|st| st.installed);

                    // En vista "Todos", muestra los agentes que tienen MCPs, errores o están instalados en el PC.
                    if self.agent_filter.is_none()
                        && server_count == 0
                        && !has_err
                        && !is_agent_installed
                    {
                        continue;
                    }

                    let agent_name = agent_display_name(aid, catalog);
                    let path_display = report
                        .map(|r| r.config_path.display().to_string())
                        .unwrap_or_default();
                    let exists = report.is_some_and(|r| r.exists);

                    egui::Frame::new()
                        .fill(p.card_bg)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if has_err {
                                p.warning_border
                            } else {
                                p.card_border
                            },
                        ))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.set_min_width((ui.available_width() - 4.0).max(240.0));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                let (dot_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                ui.painter().circle_filled(
                                    dot_rect.center(),
                                    3.2,
                                    if is_agent_installed {
                                        p.accent_green_dot
                                    } else {
                                        p.dot_missing
                                    },
                                );
                                ui.label(
                                    RichText::new(&agent_name)
                                        .size(12.8)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(format!("({server_count})"))
                                        .size(10.5)
                                        .monospace()
                                        .color(p.text_secondary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if filter_pill(
                                        ui,
                                        s.mcp_add_here(),
                                        false,
                                        p.accent_blue,
                                        Color32::WHITE,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        add_for_agent = Some(aid.clone());
                                    }
                                    if !path_display.is_empty()
                                        && exists
                                        && ui_icons::icon_button(
                                            ui,
                                            Icon::Folder,
                                            21.0,
                                            p.icon_fg,
                                            None,
                                            true,
                                            p,
                                        )
                                        .on_hover_text(format!(
                                            "{}\n{path_display}",
                                            s.mcp_tip_open_config()
                                        ))
                                        .clicked()
                                    {
                                        open_path = Some(path_display.clone());
                                    }
                                    let short_path = short_file_tail(&path_display);
                                    ui.label(
                                        RichText::new(short_path)
                                            .size(9.8)
                                            .monospace()
                                            .color(p.text_muted),
                                    )
                                    .on_hover_text(&path_display);
                                });
                            });

                            if let Some(err) = report.and_then(|r| r.error.as_deref()) {
                                ui.add_space(5.0);
                                egui::Frame::new()
                                    .fill(p.warning_bg)
                                    .stroke(Stroke::new(1.0_f32, p.warning_border))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(s.mcp_config_error_title())
                                                        .size(10.4)
                                                        .strong()
                                                        .color(p.warning_fg),
                                                );
                                                ui.label(
                                                    RichText::new(err)
                                                        .size(9.8)
                                                        .color(p.warning_fg),
                                                );
                                            });
                                            if !path_display.is_empty() && exists {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .small_button(s.mcp_open_file_btn())
                                                            .clicked()
                                                        {
                                                            open_path = Some(path_display.clone());
                                                        }
                                                    },
                                                );
                                            }
                                        });
                                    });
                            } else if let Some(rep) = report
                                && !rep.servers.is_empty()
                            {
                                shown_any_server = true;
                                ui.add_space(5.0);
                                for server in &rep.servers {
                                    let card_key = format!("{aid}:{}", server.name);
                                    let revealed = self.revealed_cards.contains(&card_key);
                                    let has_secrets = server
                                        .env
                                        .keys()
                                        .chain(server.headers.keys())
                                        .any(|k| is_secret_key(k));

                                    egui::Frame::new()
                                        .fill(p.surface_subtle)
                                        .stroke(Stroke::new(1.0_f32, p.surface_subtle_border))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(9, 6))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.label(
                                                    RichText::new(&server.name)
                                                        .size(11.8)
                                                        .strong()
                                                        .color(p.text_primary),
                                                );
                                                transport_badge(ui, server.transport, p);

                                                let summary = server.summary();
                                                let sum_short: String =
                                                    summary.chars().take(54).collect();
                                                let sum_display = if summary.chars().count() > 54 {
                                                    format!("{sum_short}...")
                                                } else {
                                                    sum_short
                                                };
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(sum_display)
                                                            .size(10.0)
                                                            .monospace()
                                                            .color(p.text_secondary),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&summary);

                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.x = 4.0;
                                                        if ui_icons::icon_button(
                                                            ui,
                                                            Icon::Trash,
                                                            21.0,
                                                            p.accent_red,
                                                            None,
                                                            true,
                                                            p,
                                                        )
                                                        .on_hover_text(s.mcp_remove_tip())
                                                        .clicked()
                                                        {
                                                            remove_target =
                                                                Some(McpConfirmRemove {
                                                                    agent_id: aid.clone(),
                                                                    agent_name: agent_name.clone(),
                                                                    server_name: server
                                                                        .name
                                                                        .clone(),
                                                                });
                                                        }
                                                        if filter_pill(
                                                            ui,
                                                            s.mcp_edit_btn(),
                                                            false,
                                                            p.accent_blue,
                                                            Color32::WHITE,
                                                            p,
                                                        )
                                                        .on_hover_text(s.mcp_edit_tip())
                                                        .clicked()
                                                        {
                                                            edit_target = Some(server.clone());
                                                        }
                                                        if ui_icons::icon_button(
                                                            ui,
                                                            Icon::Copy,
                                                            20.0,
                                                            p.icon_fg,
                                                            None,
                                                            true,
                                                            p,
                                                        )
                                                        .on_hover_text(s.tip_copy_cmd())
                                                        .clicked()
                                                        {
                                                            copy_text = Some(summary.clone());
                                                        }
                                                        if has_secrets
                                                            && ui_icons::icon_button(
                                                                ui,
                                                                if revealed {
                                                                    Icon::EyeOff
                                                                } else {
                                                                    Icon::Eye
                                                                },
                                                                20.0,
                                                                p.icon_fg,
                                                                None,
                                                                true,
                                                                p,
                                                            )
                                                            .on_hover_text(s.mcp_toggle_secrets())
                                                            .clicked()
                                                        {
                                                            toggle_reveal = Some(card_key.clone());
                                                        }
                                                    },
                                                );
                                            });

                                            if !server.env.is_empty() || !server.headers.is_empty()
                                            {
                                                ui.add_space(3.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(4.0, 3.0);
                                                    for (k, v) in server
                                                        .env
                                                        .iter()
                                                        .chain(server.headers.iter())
                                                    {
                                                        let val_str =
                                                            if is_secret_key(k) && !revealed {
                                                                "••••••".to_string()
                                                            } else {
                                                                v.clone()
                                                            };
                                                        egui::Frame::new()
                                                            .fill(p.card_bg)
                                                            .stroke(Stroke::new(
                                                                1.0_f32,
                                                                p.surface_subtle_border,
                                                            ))
                                                            .corner_radius(CornerRadius::same(4))
                                                            .inner_margin(Margin::symmetric(5, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{k}={val_str}"
                                                                    ))
                                                                    .size(9.2)
                                                                    .monospace()
                                                                    .color(p.text_secondary),
                                                                );
                                                            });
                                                    }
                                                });
                                            }
                                        });
                                    ui.add_space(3.0);
                                }
                            } else if self.agent_filter.is_some() {
                                ui.add_space(3.0);
                                let msg = if exists {
                                    s.mcp_no_servers_agent()
                                } else {
                                    s.mcp_config_missing()
                                };
                                ui.label(RichText::new(msg).size(10.5).color(p.text_muted));
                            }
                        });

                    ui.add_space(6.0);
                }

                if self.agent_filter.is_none() && !shown_any_server && !self.scanning {
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(s.mcp_no_servers_all())
                                .size(11.8)
                                .color(p.text_secondary),
                        );
                    });
                }
            });

        if let Some(aid) = add_for_agent {
            self.agent_filter = Some(aid);
            self.sub_tab = McpSubTab::Discover;
            if !self.searched_once && !self.searching {
                self.start_remote_search(config.mcp_include_npm, false);
            }
        }
        if let Some(key) = toggle_reveal
            && !self.revealed_cards.remove(&key)
        {
            self.revealed_cards.insert(key);
        }
        if let Some(server) = edit_target {
            self.open_edit_modal(&server);
        }
        if let Some(rem) = remove_target {
            self.confirm_remove = Some(rem);
        }
        if let Some(path) = open_path
            && let Err(err) = open::that(&path)
        {
            feedback = Some((s.err_open(&path, &err.to_string()), true));
        }
        if let Some(text) = copy_text {
            ui.ctx().copy_text(text.clone());
            feedback = Some((s.copied_cmd(&text), false));
        }
        feedback
    }

    #[allow(clippy::too_many_arguments)]
    fn render_discover_tab(
        &mut self,
        ui: &mut egui::Ui,
        catalog: &[AgentSpec],
        statuses: &HashMap<String, AgentStatus>,
        config: &mut AppConfig,
        config_dirty: &mut bool,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        let s = Strings::new(lang);
        let is_es = matches!(lang, Language::Es);
        let mut feedback: Option<(String, bool)> = None;

        // Barra de búsqueda remota + npm + filtro de origen
        let mut trigger_search = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
            egui::Frame::new()
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.input_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui_icons::inline_icon(ui, Icon::Search, 12.0, p.text_secondary, 1.5);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .frame(false)
                                .hint_text(s.mcp_search_hint())
                                .desired_width(240.0),
                        );
                        if self.focus_search {
                            resp.request_focus();
                            self.focus_search = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            trigger_search = true;
                        }
                        if !self.search_query.is_empty()
                            && ui_icons::icon_button(
                                ui,
                                Icon::Close,
                                14.0,
                                p.text_muted,
                                None,
                                true,
                                p,
                            )
                            .clicked()
                        {
                            self.search_query.clear();
                            trigger_search = true;
                        }
                    });
                });

            if filter_pill(
                ui,
                s.mcp_search_btn(),
                true,
                p.accent_blue,
                Color32::WHITE,
                p,
            )
            .clicked()
            {
                trigger_search = true;
            }

            let mut include_npm = config.mcp_include_npm;
            if ui
                .checkbox(
                    &mut include_npm,
                    RichText::new(s.mcp_include_npm()).size(10.6),
                )
                .on_hover_text(s.mcp_tip_include_npm())
                .changed()
            {
                config.mcp_include_npm = include_npm;
                *config_dirty = true;
                trigger_search = true;
            }

            if self.searching {
                ui.add(egui::Spinner::new().size(13.0));
                ui.label(
                    RichText::new(s.mcp_searching())
                        .size(10.5)
                        .color(p.text_secondary),
                );
            }
        });

        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (filt, label) in [
                (McpSourceFilter::All, s.mcp_filter_all()),
                (McpSourceFilter::Curated, s.mcp_source_curated()),
                (McpSourceFilter::Registry, s.mcp_source_registry()),
                (McpSourceFilter::Npm, s.mcp_source_npm()),
            ] {
                if filter_pill(
                    ui,
                    label,
                    self.source_filter == filt,
                    p.active_neutral_bg,
                    p.active_neutral_fg,
                    p,
                )
                .clicked()
                {
                    self.source_filter = filt;
                }
            }
        });

        if trigger_search {
            self.start_remote_search(config.mcp_include_npm, false);
        }

        if let Some(warn) = self.last_remote_warning.clone() {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.warning_bg)
                .stroke(Stroke::new(1.0_f32, p.warning_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(9, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} {warn}", s.mcp_offline_note()))
                                .size(10.2)
                                .color(p.warning_fg),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(s.mcp_retry_btn()).clicked() {
                                self.start_remote_search(config.mcp_include_npm, true);
                            }
                        });
                    });
                });
        }

        ui.add_space(6.0);

        let query_lower = self.search_query.trim().to_ascii_lowercase();
        let mut combined: Vec<McpCatalogEntry> = Vec::new();
        let mut seen_ids = HashSet::new();

        for item in &self.curated {
            let matches_source = matches!(
                self.source_filter,
                McpSourceFilter::All | McpSourceFilter::Curated
            );
            if !matches_source {
                continue;
            }
            if !query_lower.is_empty() {
                let hay = format!(
                    "{} {} {} {}",
                    item.id,
                    item.title,
                    item.localized_description(is_es),
                    item.summary()
                )
                .to_ascii_lowercase();
                if !hay.contains(&query_lower) {
                    continue;
                }
            }
            seen_ids.insert(item.id.to_ascii_lowercase());
            combined.push(item.clone());
        }

        for item in &self.remote_results {
            let matches_source = match self.source_filter {
                McpSourceFilter::All => true,
                McpSourceFilter::Curated => false,
                McpSourceFilter::Registry => item.source == McpSource::OfficialRegistry,
                McpSourceFilter::Npm => item.source == McpSource::Npm,
            };
            if !matches_source {
                continue;
            }
            // Evita duplicar exactamente un curado ya mostrado arriba en la vista "Todos".
            if self.source_filter == McpSourceFilter::All
                && seen_ids.contains(&item.id.to_ascii_lowercase())
            {
                continue;
            }
            combined.push(item.clone());
        }

        let mut install_entry: Option<McpCatalogEntry> = None;
        let mut copy_text: Option<String> = None;
        let mut open_url: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if combined.is_empty() && !self.searching {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(s.mcp_empty_search())
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                    });
                    return;
                }

                for entry in &combined {
                    let installed_on = self.agents_with_server(&entry.id);
                    let is_installed = !installed_on.is_empty();
                    let summary = entry.summary();
                    let desc = entry.localized_description(is_es);
                    let (src_label, src_color) = match entry.source {
                        McpSource::Curated => (s.mcp_source_curated(), p.text_secondary),
                        McpSource::OfficialRegistry => (s.mcp_source_registry(), p.text_secondary),
                        McpSource::Npm => (s.mcp_source_npm(), p.accent_orange),
                    };

                    egui::Frame::new()
                        .fill(p.card_bg)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if is_installed {
                                p.card_installed_border
                            } else {
                                p.card_border
                            },
                        ))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.set_min_width((ui.available_width() - 4.0).max(240.0));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                if is_installed {
                                    let (dr, _) = ui.allocate_exact_size(
                                        Vec2::splat(7.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        dr.center(),
                                        3.0,
                                        p.accent_green_dot,
                                    );
                                }
                                ui.label(
                                    RichText::new(&entry.title)
                                        .size(13.0)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                badge_pill(ui, src_label, src_color);
                                transport_badge(ui, entry.transport, p);
                                if !entry.version.is_empty() {
                                    ui.label(
                                        RichText::new(format!("v{}", entry.version))
                                            .size(9.4)
                                            .monospace()
                                            .color(p.text_muted),
                                    );
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let btn_label = if is_installed {
                                        s.mcp_manage_btn()
                                    } else {
                                        s.btn_install()
                                    };
                                    let btn_bg = if is_installed {
                                        p.accent_green
                                    } else {
                                        p.accent_blue
                                    };
                                    if filter_pill(ui, btn_label, true, btn_bg, Color32::WHITE, p)
                                        .clicked()
                                    {
                                        install_entry = Some(entry.clone());
                                    }
                                    if ui_icons::icon_button(
                                        ui,
                                        Icon::Copy,
                                        20.0,
                                        p.icon_fg,
                                        None,
                                        true,
                                        p,
                                    )
                                    .on_hover_text(format!("{}\n{summary}", s.tip_copy_cmd()))
                                    .clicked()
                                    {
                                        copy_text = Some(summary.clone());
                                    }
                                    if let Some(ref repo) = entry.repo_url
                                        && ui_icons::icon_button(
                                            ui,
                                            Icon::Code,
                                            20.0,
                                            p.icon_fg,
                                            None,
                                            true,
                                            p,
                                        )
                                        .on_hover_text(repo)
                                        .clicked()
                                    {
                                        open_url = Some(repo.clone());
                                    }
                                    if let Some(ref web) = entry.website_url
                                        && entry.repo_url.as_deref().is_none_or(|repo| {
                                            repo.trim_end_matches('/') != web.trim_end_matches('/')
                                        })
                                        && ui_icons::icon_button(
                                            ui,
                                            Icon::Globe,
                                            20.0,
                                            p.icon_fg,
                                            None,
                                            true,
                                            p,
                                        )
                                        .on_hover_text(web)
                                        .clicked()
                                    {
                                        open_url = Some(web.clone());
                                    }
                                });
                            });

                            if !desc.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(desc).size(10.8).color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                            }

                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                let sum_short: String = summary.chars().take(72).collect();
                                let sum_txt = if summary.chars().count() > 72 {
                                    format!("{sum_short}...")
                                } else {
                                    sum_short
                                };
                                ui.label(
                                    RichText::new(sum_txt)
                                        .size(9.8)
                                        .monospace()
                                        .color(p.text_muted),
                                )
                                .on_hover_text(&summary);

                                if !installed_on.is_empty() {
                                    let names: Vec<&str> = installed_on
                                        .iter()
                                        .map(|id| short_agent_name(id, catalog))
                                        .collect();
                                    badge_pill(
                                        ui,
                                        &format!(
                                            "{}: {}",
                                            s.mcp_installed_badge(),
                                            names.join(", ")
                                        ),
                                        p.accent_green,
                                    );
                                }
                            });
                        });
                    ui.add_space(5.0);
                }
            });

        if let Some(entry) = install_entry {
            self.open_install_modal(&entry, statuses);
        }
        if let Some(text) = copy_text {
            ui.ctx().copy_text(text.clone());
            feedback = Some((s.copied_cmd(&text), false));
        }
        if let Some(url) = open_url
            && let Err(err) = open::that(&url)
        {
            feedback = Some((s.err_open(&url, &err.to_string()), true));
        }
        feedback
    }

    pub fn render_modals(
        &mut self,
        ctx: &egui::Context,
        catalog: &[AgentSpec],
        statuses: &HashMap<String, AgentStatus>,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        if let Some(fb) = self.render_editor_modal(ctx, catalog, statuses, lang, p) {
            return Some(fb);
        }
        self.render_remove_modal(ctx, lang, p)
    }

    fn render_editor_modal(
        &mut self,
        ctx: &egui::Context,
        catalog: &[AgentSpec],
        statuses: &HashMap<String, AgentStatus>,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        let modal = self.editor.as_mut()?;
        let s = Strings::new(lang);
        let title = match modal.mode {
            McpEditorMode::Install => s.mcp_modal_install_title(),
            McpEditorMode::Edit => s.mcp_modal_edit_title(),
            McpEditorMode::Manual => s.mcp_modal_manual_title(),
        };

        egui::Area::new(egui::Id::new("mcp_editor_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.painter().rect_filled(screen, 0.0, p.modal_backdrop);
                ui.allocate_rect(screen, egui::Sense::click());
            });

        let mut do_cancel = false;
        let mut do_apply = false;

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.card_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.set_width(520.0);
                egui::ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 160.0).max(260.0))
                    .show(ui, |ui| {
                        // Nombre / ID
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [86.0, 20.0],
                                egui::Label::new(
                                    RichText::new(s.mcp_field_id())
                                        .size(11.2)
                                        .color(p.text_secondary),
                                ),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut modal.name)
                                    .desired_width(240.0)
                                    .hint_text("github"),
                            );
                        });
                        ui.add_space(4.0);

                        // Transporte
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [86.0, 20.0],
                                egui::Label::new(
                                    RichText::new(s.mcp_field_transport())
                                        .size(11.2)
                                        .color(p.text_secondary),
                                ),
                            );
                            for t in [
                                McpTransport::Stdio,
                                McpTransport::StreamableHttp,
                                McpTransport::Sse,
                            ] {
                                if filter_pill(
                                    ui,
                                    t.label(),
                                    modal.transport == t,
                                    p.accent_blue,
                                    Color32::WHITE,
                                    p,
                                )
                                .clicked()
                                {
                                    modal.transport = t;
                                }
                            }
                        });
                        ui.add_space(4.0);

                        if modal.transport.is_remote() {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [86.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(s.mcp_field_url())
                                            .size(11.2)
                                            .color(p.text_secondary),
                                    ),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut modal.url)
                                        .desired_width(390.0)
                                        .hint_text("https://mcp.example.com/mcp"),
                                );
                            });
                        } else {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [86.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(s.mcp_field_command())
                                            .size(11.2)
                                            .color(p.text_secondary),
                                    ),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut modal.command)
                                        .desired_width(180.0)
                                        .hint_text("npx"),
                                );
                            });
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [86.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(s.mcp_field_args())
                                            .size(11.2)
                                            .color(p.text_secondary),
                                    ),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut modal.args_line)
                                        .desired_width(390.0)
                                        .hint_text("-y @modelcontextprotocol/server-github"),
                                );
                            });
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        // Variables de entorno o cabeceras HTTP según transporte
                        let (kv_title, rows) = if modal.transport.is_remote() {
                            (s.mcp_field_headers(), &mut modal.header_rows)
                        } else {
                            (s.mcp_field_env(), &mut modal.env_rows)
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(kv_title)
                                    .size(11.4)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            if ui_icons::icon_button(
                                ui,
                                if modal.show_secrets {
                                    Icon::EyeOff
                                } else {
                                    Icon::Eye
                                },
                                18.0,
                                p.icon_fg,
                                None,
                                true,
                                p,
                            )
                            .on_hover_text(s.mcp_toggle_secrets())
                            .clicked()
                            {
                                modal.show_secrets = !modal.show_secrets;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button(s.mcp_add_kv()).clicked() {
                                    rows.push(McpKvRow {
                                        key: String::new(),
                                        value: String::new(),
                                        description: String::new(),
                                        is_secret: false,
                                        is_required: false,
                                    });
                                }
                            });
                        });

                        let mut remove_idx: Option<usize> = None;
                        for (idx, row) in rows.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let key_resp = ui.add(
                                    egui::TextEdit::singleline(&mut row.key)
                                        .desired_width(170.0)
                                        .hint_text(s.mcp_kv_key_hint()),
                                );
                                if key_resp.changed() {
                                    row.is_secret = is_secret_key(&row.key);
                                }
                                let mask = (row.is_secret || is_secret_key(&row.key))
                                    && !modal.show_secrets;
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.value)
                                        .desired_width(275.0)
                                        .password(mask)
                                        .hint_text(if row.is_required {
                                            s.mcp_required_note(&row.description)
                                        } else {
                                            s.mcp_kv_val_hint().to_string()
                                        }),
                                );
                                if ui_icons::icon_button(
                                    ui,
                                    Icon::Close,
                                    18.0,
                                    p.text_muted,
                                    None,
                                    true,
                                    p,
                                )
                                .clicked()
                                {
                                    remove_idx = Some(idx);
                                }
                            });
                            if !row.description.is_empty() {
                                ui.label(
                                    RichText::new(if row.is_required {
                                        format!("  * {}", row.description)
                                    } else {
                                        format!("  {}", row.description)
                                    })
                                    .size(9.4)
                                    .color(p.text_muted),
                                );
                            }
                        }
                        if let Some(i) = remove_idx {
                            rows.remove(i);
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        // Agentes destino
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(s.mcp_target_agents())
                                    .size(11.4)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if ui.small_button(s.mcp_select_none()).clicked() {
                                    modal.targets.clear();
                                }
                                if ui.small_button(s.mcp_select_all()).clicked() {
                                    modal.targets = MCP_SUPPORTED_AGENT_IDS
                                        .iter()
                                        .map(|id| (*id).to_string())
                                        .collect();
                                }
                                if ui.small_button(s.mcp_select_detected()).clicked() {
                                    modal.targets = default_target_agents(statuses);
                                }
                            });
                        });
                        ui.add_space(4.0);

                        egui::Grid::new("mcp_target_agents_grid")
                            .num_columns(3)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for (i, &aid) in MCP_SUPPORTED_AGENT_IDS.iter().enumerate() {
                                    let mut checked = modal.targets.contains(aid);
                                    let detected = statuses.get(aid).is_some_and(|st| st.installed);
                                    let label = if detected {
                                        format!(
                                            "{} ({})",
                                            short_agent_name(aid, catalog),
                                            s.mcp_detected_short()
                                        )
                                    } else {
                                        short_agent_name(aid, catalog).to_string()
                                    };
                                    let txt_color = if detected {
                                        p.text_primary
                                    } else {
                                        p.text_secondary
                                    };
                                    if ui
                                        .checkbox(
                                            &mut checked,
                                            RichText::new(label).size(10.8).color(txt_color),
                                        )
                                        .changed()
                                    {
                                        if checked {
                                            modal.targets.insert(aid.to_string());
                                        } else {
                                            modal.targets.remove(aid);
                                        }
                                    }
                                    if (i + 1) % 3 == 0 {
                                        ui.end_row();
                                    }
                                }
                            });

                        if let Some(ref err) = modal.error {
                            ui.add_space(6.0);
                            ui.label(RichText::new(err).size(10.6).color(p.accent_red));
                        }
                    });

                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let apply_btn = egui::Button::new(
                        RichText::new(s.mcp_save_apply())
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(p.accent_blue)
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(apply_btn).clicked() {
                        do_apply = true;
                    }
                    if ui.button(s.cancel()).clicked() {
                        do_cancel = true;
                    }
                });
            });

        if do_cancel {
            self.editor = None;
            return None;
        }
        if !do_apply {
            return None;
        }

        // Validación y aplicación de cambios sobre todos los agentes marcados/desmarcados.
        let modal = self.editor.as_mut()?;
        let clean_name = sanitize_mcp_id(&modal.name);
        if modal.name.trim().is_empty() {
            modal.error = Some(s.mcp_err_empty_id().to_string());
            return None;
        }
        if modal.transport.is_remote() {
            if modal.url.trim().is_empty() {
                modal.error = Some(s.mcp_err_empty_url().to_string());
                return None;
            }
        } else if modal.command.trim().is_empty() {
            modal.error = Some(s.mcp_err_empty_cmd().to_string());
            return None;
        }
        if modal.targets.is_empty() && modal.initial_targets.is_empty() {
            modal.error = Some(s.mcp_err_no_agents().to_string());
            return None;
        }

        let mut env = BTreeMap::new();
        for row in &modal.env_rows {
            let k = row.key.trim();
            if !k.is_empty() {
                env.insert(k.to_string(), row.value.clone());
            }
        }
        let mut headers = BTreeMap::new();
        for row in &modal.header_rows {
            let k = row.key.trim();
            if !k.is_empty() {
                headers.insert(k.to_string(), row.value.clone());
            }
        }
        let server = McpServerConfig {
            name: clean_name.clone(),
            transport: modal.transport,
            command: modal.command.trim().to_string(),
            args: parse_args_line(&modal.args_line),
            env,
            url: modal.url.trim().to_string(),
            headers,
            enabled: true,
        };

        let targets: Vec<String> = MCP_SUPPORTED_AGENT_IDS
            .iter()
            .filter(|&&id| modal.targets.contains(id))
            .map(|&id| id.to_string())
            .collect();
        let removed_agents: Vec<String> = MCP_SUPPORTED_AGENT_IDS
            .iter()
            .filter(|&&id| modal.initial_targets.contains(id) && !modal.targets.contains(id))
            .map(|&id| id.to_string())
            .collect();
        let original_name = modal.original_name.clone();

        let mut installed_on = Vec::new();
        let mut removed_from = Vec::new();
        let mut errors = Vec::new();

        for aid in &targets {
            if let Some(ref old_name) = original_name
                && old_name != &clean_name
            {
                let _ = remove_agent_mcp(aid, old_name, lang);
            }
            match upsert_agent_mcp(aid, &server, lang) {
                Ok(_) => installed_on.push(short_agent_name(aid, catalog).to_string()),
                Err(err) => errors.push(format!("{aid}: {err}")),
            }
        }
        for aid in &removed_agents {
            let name_to_rm = original_name.as_deref().unwrap_or(&clean_name);
            match remove_agent_mcp(aid, name_to_rm, lang) {
                Ok(true) => removed_from.push(short_agent_name(aid, catalog).to_string()),
                Ok(false) => {}
                Err(err) => errors.push(format!("{aid}: {err}")),
            }
        }

        self.editor = None;
        self.start_scan(lang);
        let msg = s.mcp_applied_summary(&clean_name, &installed_on, &removed_from, &errors);
        Some((msg, !errors.is_empty()))
    }

    fn render_remove_modal(
        &mut self,
        ctx: &egui::Context,
        lang: Language,
        p: &Palette,
    ) -> Option<(String, bool)> {
        let rem = self.confirm_remove.as_ref()?;
        let s = Strings::new(lang);
        let body = s.mcp_confirm_remove_body(&rem.server_name, &rem.agent_name);

        egui::Area::new(egui::Id::new("mcp_remove_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.painter().rect_filled(screen, 0.0, p.modal_backdrop);
                ui.allocate_rect(screen, egui::Sense::click());
            });

        let mut do_confirm = false;
        let mut do_cancel = false;

        egui::Window::new(s.mcp_confirm_remove_title())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.card_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(RichText::new(body).size(12.5).color(p.text_primary));
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let del_btn = egui::Button::new(
                        RichText::new(s.mcp_remove_action())
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(p.accent_red)
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(del_btn).clicked() {
                        do_confirm = true;
                    }
                    if ui.button(s.cancel()).clicked() {
                        do_cancel = true;
                    }
                });
            });

        if do_cancel {
            self.confirm_remove = None;
            return None;
        }
        if do_confirm {
            let rem = self.confirm_remove.take()?;
            let result = match remove_agent_mcp(&rem.agent_id, &rem.server_name, lang) {
                Ok(_) => (s.mcp_removed_msg(&rem.server_name, &rem.agent_name), false),
                Err(err) => (err, true),
            };
            self.start_scan(lang);
            return Some(result);
        }
        None
    }
}

fn build_kv_rows(fields: &[McpEnvField], existing: &BTreeMap<String, String>) -> Vec<McpKvRow> {
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for f in fields {
        seen.insert(f.name.clone());
        rows.push(McpKvRow {
            key: f.name.clone(),
            value: existing
                .get(&f.name)
                .cloned()
                .unwrap_or_else(|| f.default_value.clone()),
            description: f.description.clone(),
            is_secret: f.is_secret,
            is_required: f.is_required,
        });
    }
    for (k, v) in existing {
        if seen.insert(k.clone()) {
            rows.push(McpKvRow {
                key: k.clone(),
                value: v.clone(),
                description: String::new(),
                is_secret: is_secret_key(k),
                is_required: false,
            });
        }
    }
    rows
}

fn default_target_agents(statuses: &HashMap<String, AgentStatus>) -> HashSet<String> {
    MCP_SUPPORTED_AGENT_IDS
        .iter()
        .filter(|&&id| statuses.get(id).is_some_and(|st| st.installed))
        .map(|&id| id.to_string())
        .collect()
}

fn agent_display_name(agent_id: &str, catalog: &[AgentSpec]) -> String {
    catalog
        .iter()
        .find(|a| a.id == agent_id)
        .map(|a| a.name.clone())
        .unwrap_or_else(|| agent_id.to_string())
}

fn short_agent_name<'a>(agent_id: &'a str, catalog: &'a [AgentSpec]) -> &'a str {
    match agent_id {
        "claude" => "Claude",
        "codex" => "Codex",
        "gemini" => "Gemini",
        "qwen" => "Qwen",
        "opencode" => "OpenCode",
        "pi" => "Pi",
        "hermes" => "Hermes",
        "goose" => "Goose",
        "crush" => "Crush",
        "kimi" => "Kimi",
        "vibe" => "Vibe",
        "nanobot" => "nanobot",
        other => catalog
            .iter()
            .find(|a| a.id == other)
            .map(|a| a.name.as_str())
            .unwrap_or(other),
    }
}

fn short_file_tail(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        path.to_string()
    }
}

fn transport_badge(ui: &mut egui::Ui, transport: McpTransport, p: &Palette) {
    let color = match transport {
        McpTransport::Stdio => p.text_secondary,
        McpTransport::StreamableHttp => p.text_primary,
        McpTransport::Sse => p.accent_orange,
    };
    badge_pill(ui, transport.label(), color);
}

fn badge_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 56);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(8.8)
                    .monospace()
                    .strong()
                    .color(color),
            );
        });
}
