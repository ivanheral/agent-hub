use crate::catalog::{
    AgentSpec, CONTEXT_PRESETS, format_tokens, load_catalog, nearest_preset_index,
};
use crate::config::AppConfig;
use crate::context_sync::sync_agent_context;
use crate::detector::{AgentStatus, scan_catalog};
use crate::i18n::{Language, Strings};
use crate::icons::LogoCache;
use crate::mcp_sync::supports_mcp;
use crate::mcp_ui::{McpState, McpSubTab};
use crate::runner::{AgentAction, preview_command, read_done_marker, run_action};
use crate::theme::{FONT_BODY, FONT_BRAND, FONT_CAPTION, FONT_MICRO, FONT_TITLE, Palette};
use crate::ui_icons::{self, Icon};
use crate::updater::{
    UpdateState, check_self_update, check_update, flush_update_cache, reset_github_rate_limit,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Key, Layout, Margin, RichText, Stroke, Vec2,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const PENDING_ACTION_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const TOAST_AUTO_DISMISS: Duration = Duration::from_secs(4);
const TWO_COL_MIN_WIDTH: f32 = 960.0;
const SELF_RELEASES_URL: &str = "https://github.com/ivanheral/agent-hub/releases/latest";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Agents,
    Mcps,
}

struct PendingAction {
    agent_id: String,
    agent_name: String,
    action: AgentAction,
    marker: PathBuf,
    started_at: Instant,
}

pub struct AgentHubApp {
    catalog: Vec<AgentSpec>,
    statuses: HashMap<String, AgentStatus>,
    updates: HashMap<String, UpdateState>,
    logos: LogoCache,
    config: AppConfig,
    lang: Language,
    applied_dark_mode: Option<bool>,
    active_tab: ActiveTab,
    mcp: McpState,
    search: String,
    focus_search: bool,
    only_outdated: bool,
    expanded_advanced: HashSet<String>,
    confirm_uninstall: Option<usize>,
    pending_actions: Vec<PendingAction>,
    scan_rx: Option<Receiver<Vec<AgentStatus>>>,
    update_rx: Option<Receiver<(String, UpdateState)>>,
    self_update_rx: Option<Receiver<Option<String>>>,
    self_update_latest: Option<String>,
    pending_update_checks: usize,
    force_next_update_check: bool,
    scanning: bool,
    config_dirty: bool,
    last_window_size: Option<[f32; 2]>,
    feedback: Option<(String, bool)>,
    feedback_at: Option<Instant>,
}

impl AgentHubApp {
    pub fn new(
        _cc: &eframe::CreationContext<'_>,
        config: AppConfig,
        config_warn: Option<String>,
    ) -> Self {
        let lang = config.language.unwrap_or_else(Language::detect_system);
        let (catalog, catalog_warn) = load_catalog(lang);
        let s = Strings::new(lang);
        let initial_feedback = if let Some(warn) = config_warn.or(catalog_warn) {
            Some((warn, true))
        } else {
            Some((s.scanning().to_string(), false))
        };
        let last_window_size = config.window_size;
        let feedback_at = initial_feedback.as_ref().map(|_| Instant::now());
        let mut app = Self {
            catalog,
            statuses: HashMap::new(),
            updates: HashMap::new(),
            logos: LogoCache::default(),
            config,
            lang,
            applied_dark_mode: None,
            active_tab: ActiveTab::Agents,
            mcp: McpState::default(),
            search: String::new(),
            focus_search: false,
            only_outdated: false,
            expanded_advanced: HashSet::new(),
            confirm_uninstall: None,
            pending_actions: Vec::new(),
            scan_rx: None,
            update_rx: None,
            self_update_rx: None,
            self_update_latest: None,
            pending_update_checks: 0,
            force_next_update_check: false,
            scanning: false,
            config_dirty: false,
            last_window_size,
            feedback: initial_feedback,
            feedback_at,
        };
        app.start_scan(false);
        app.mcp.start_scan(lang);
        app.start_self_update_check(false);
        app
    }

    fn set_feedback(&mut self, msg: String, is_err: bool) {
        self.feedback = Some((msg, is_err));
        self.feedback_at = Some(Instant::now());
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let dark = self.config.dark_mode;
        if self.applied_dark_mode == Some(dark) {
            return;
        }
        self.applied_dark_mode = Some(dark);
        let p = Palette::for_mode(dark);

        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = p.canvas;
        visuals.window_fill = p.card_bg;
        visuals.extreme_bg_color = p.input_bg;
        visuals.widgets.noninteractive.bg_fill = p.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.bar_border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.inactive.bg_fill = p.surface_subtle;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.surface_subtle_border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
        visuals.widgets.hovered.bg_fill = p.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.input_border);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
        visuals.widgets.active.bg_fill = p.surface_hover;
        visuals.widgets.active.corner_radius = CornerRadius::same(5);
        visuals.selection.bg_fill = p.active_neutral_bg;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.active_neutral_fg);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(9.0, 4.0);
        style.spacing.interact_size.y = 22.0;
        style.spacing.slider_width = 180.0;
        ctx.set_style(style);
    }

    fn reload_and_scan(&mut self, force_updates: bool) {
        let (catalog, warn) = load_catalog(self.lang);
        self.catalog = catalog;
        self.logos.clear();
        if let Some(w) = warn {
            self.set_feedback(w, true);
        } else {
            self.set_feedback(Strings::new(self.lang).scanning().to_string(), false);
        }
        self.start_scan(force_updates);
        self.mcp.start_scan(self.lang);
        if self.active_tab == ActiveTab::Mcps
            && self.mcp.sub_tab == McpSubTab::Discover
            && !self.mcp.searching
        {
            self.mcp
                .start_remote_search(self.config.mcp_include_npm, force_updates);
        }
        self.start_self_update_check(force_updates);
    }

    fn start_scan(&mut self, force_updates: bool) {
        if self.scanning {
            return;
        }
        if force_updates {
            reset_github_rate_limit();
        }
        self.updates.clear();
        self.update_rx = None;
        self.pending_update_checks = 0;
        self.force_next_update_check = force_updates;

        let catalog_clone = self.catalog.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.scanning = true;
        thread::spawn(move || {
            let results = scan_catalog(&catalog_clone);
            let _ = tx.send(results);
        });
    }

    fn start_update_checks(&mut self) {
        let (tx, rx) = mpsc::channel();
        let mut count = 0;
        let force = self.force_next_update_check;
        self.force_next_update_check = false;

        for spec in &self.catalog {
            let Some(status) = self.statuses.get(&spec.id) else {
                continue;
            };
            if !status.installed {
                continue;
            }
            self.updates.insert(spec.id.clone(), UpdateState::Checking);
            let spec_clone = spec.clone();
            let local_version = status.version.clone();
            let tx_clone = tx.clone();
            count += 1;
            thread::spawn(move || {
                let state = check_update(&spec_clone, local_version.as_deref(), force);
                let _ = tx_clone.send((spec_clone.id, state));
            });
        }

        if count > 0 {
            self.update_rx = Some(rx);
            self.pending_update_checks = count;
        }
    }

    fn start_self_update_check(&mut self, force: bool) {
        if !self.config.auto_check_self_update {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.self_update_rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(check_self_update(force));
        });
    }

    fn poll_pending_actions(&mut self, ctx: &egui::Context) {
        if self.pending_actions.is_empty() {
            return;
        }
        let s = Strings::new(self.lang);
        let now = Instant::now();
        let mut finished_feedback: Option<(String, bool)> = None;
        let mut need_rescan = false;
        let mut expired = 0usize;

        self.pending_actions.retain(|pending| {
            if let Some(ok) = read_done_marker(&pending.marker) {
                let _ = fs::remove_file(&pending.marker);
                let label = s.action_label(pending.action.key());
                if ok {
                    finished_feedback =
                        Some((s.action_completed(label, &pending.agent_name), false));
                } else {
                    finished_feedback = Some((s.action_failed(label, &pending.agent_name), true));
                }
                need_rescan = true;
                return false;
            }
            if now.duration_since(pending.started_at) >= PENDING_ACTION_TIMEOUT {
                let _ = fs::remove_file(&pending.marker);
                expired += 1;
                return false;
            }
            true
        });

        if let Some((msg, is_err)) = finished_feedback {
            self.set_feedback(msg, is_err);
        } else if expired > 0 {
            self.set_feedback(s.pending_expired(expired), true);
        }

        if need_rescan {
            self.start_scan(true);
        } else if !self.pending_actions.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(650));
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let s = Strings::new(self.lang);
        if self.scanning
            && let Some(rx) = &self.scan_rx
        {
            match rx.try_recv() {
                Ok(results) => {
                    let installed = results.iter().filter(|st| st.installed).count();
                    let total = results.len();
                    self.statuses = results.into_iter().map(|st| (st.id.clone(), st)).collect();
                    self.scanning = false;
                    self.scan_rx = None;
                    self.feedback = Some((
                        if installed > 0 {
                            s.scan_checking(installed, total)
                        } else {
                            s.scan_none(total)
                        },
                        false,
                    ));
                    self.start_update_checks();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scanning = false;
                    self.scan_rx = None;
                    self.feedback = Some((s.scan_error().to_string(), true));
                }
            }
        }

        if self.pending_update_checks > 0 {
            let mut disconnected = false;
            if let Some(rx) = &self.update_rx {
                loop {
                    match rx.try_recv() {
                        Ok((id, state)) => {
                            self.updates.insert(id, state);
                            self.pending_update_checks =
                                self.pending_update_checks.saturating_sub(1);
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
            }

            if disconnected || self.pending_update_checks == 0 {
                self.pending_update_checks = 0;
                self.update_rx = None;
                flush_update_cache();
                let installed = self.statuses.values().filter(|st| st.installed).count();
                let outdated = self
                    .updates
                    .values()
                    .filter(|u| matches!(u, UpdateState::Outdated { .. }))
                    .count();
                let total = self.catalog.len();
                let msg = if outdated > 0 {
                    s.scan_done_outdated(installed, total, outdated)
                } else {
                    s.scan_done_ok(installed, total)
                };
                self.feedback = Some((msg, false));
            } else {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        }

        if let Some((msg, is_err)) = self.mcp.poll(ctx, self.lang) {
            self.set_feedback(msg, is_err);
        }

        if let Some(rx) = &self.self_update_rx {
            match rx.try_recv() {
                Ok(latest) => {
                    self.self_update_latest = latest;
                    self.self_update_rx = None;
                    flush_update_cache();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(500));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.self_update_rx = None;
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut trigger_refresh = false;
        let mut focus_search = false;
        let mut press_escape = false;

        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(Key::F) {
                focus_search = true;
            }
            if i.key_pressed(Key::F5) || (i.modifiers.command && i.key_pressed(Key::R)) {
                trigger_refresh = true;
            }
            if i.key_pressed(Key::Escape) {
                press_escape = true;
            }
        });

        if focus_search {
            match self.active_tab {
                ActiveTab::Agents => self.focus_search = true,
                ActiveTab::Mcps => {
                    self.mcp.sub_tab = McpSubTab::Discover;
                    self.mcp.focus_search = true;
                }
            }
        }
        if trigger_refresh && !self.scanning {
            self.reload_and_scan(true);
        }
        if press_escape {
            if self.mcp.handle_escape() {
                // Manejado por modales/buscador MCP.
            } else if self.confirm_uninstall.is_some() {
                self.confirm_uninstall = None;
            } else if !self.search.is_empty() {
                self.search.clear();
            }
        }
    }

    fn track_window_size(&mut self, ctx: &egui::Context) {
        let rect = ctx.screen_rect();
        if rect.width() < 100.0 || rect.height() < 100.0 {
            return;
        }
        let current = [rect.width().round(), rect.height().round()];
        let changed = match self.last_window_size {
            Some([pw, ph]) => (pw - current[0]).abs() >= 12.0 || (ph - current[1]).abs() >= 12.0,
            None => true,
        };
        if changed {
            self.last_window_size = Some(current);
            self.config.window_size = Some(current);
            self.config_dirty = true;
        }
    }

    fn persist_if_dirty(&mut self) {
        if !self.config_dirty {
            return;
        }
        self.config_dirty = false;
        if let Err(err) = self.config.save(self.lang) {
            self.set_feedback(err, true);
        }
    }

    fn open_target(&mut self, target: &str) {
        if let Err(err) = open::that(target) {
            let s = Strings::new(self.lang);
            self.set_feedback(s.err_open(target, &err.to_string()), true);
        }
    }

    fn trigger_action_by_index(&mut self, idx: usize, action: AgentAction) {
        let Some(spec) = self.catalog.get(idx).cloned() else {
            return;
        };
        let s = Strings::new(self.lang);
        let context_tokens = self.config.global_context_tokens;
        let extra_args = self.config.extra_args_for(&spec.id).to_string();
        let detected_exe = self
            .statuses
            .get(&spec.id)
            .and_then(|st| st.executable.as_deref());

        let mut synced_note = String::new();
        let mut has_warn = false;
        if action == AgentAction::Launch && self.config.sync_context {
            match sync_agent_context(&spec.id, context_tokens, self.lang) {
                Ok(Some(report)) => {
                    synced_note = s.synced_note(
                        &format_tokens(context_tokens),
                        &report.file_name,
                        report.clamped_output,
                        report.created_backup,
                    );
                }
                Ok(None) => {}
                Err(err) => {
                    // No bloquea el lanzamiento: exporta las variables de entorno y avisa.
                    synced_note = s.sync_skipped_warn(&err);
                    has_warn = true;
                }
            }
        }

        match run_action(
            &spec,
            action,
            context_tokens,
            &extra_args,
            detected_exe,
            self.lang,
        ) {
            Ok(outcome) => {
                if let Some(marker) = outcome.done_marker {
                    self.pending_actions.push(PendingAction {
                        agent_id: spec.id,
                        agent_name: spec.name,
                        action,
                        marker,
                        started_at: Instant::now(),
                    });
                }
                self.set_feedback(format!("{}{synced_note}", outcome.message), has_warn);
            }
            Err(err) => self.set_feedback(err, true),
        }
    }

    fn update_all_outdated(&mut self) {
        let indices: Vec<usize> = self
            .catalog
            .iter()
            .enumerate()
            .filter_map(|(idx, spec)| {
                let installed = self.statuses.get(&spec.id).is_some_and(|st| st.installed);
                let outdated = matches!(
                    self.updates.get(&spec.id),
                    Some(UpdateState::Outdated { .. })
                );
                (installed && outdated).then_some(idx)
            })
            .collect();

        if indices.is_empty() {
            return;
        }
        let count = indices.len();
        for idx in indices {
            self.trigger_action_by_index(idx, AgentAction::Update);
        }
        let s = Strings::new(self.lang);
        self.set_feedback(s.updating_all_started(count), false);
    }

    fn visible_indices(&self) -> Vec<usize> {
        let query = self.search.trim().to_ascii_lowercase();
        let mut indices: Vec<usize> = self
            .catalog
            .iter()
            .enumerate()
            .filter_map(|(idx, spec)| {
                let outdated = matches!(
                    self.updates.get(&spec.id),
                    Some(UpdateState::Outdated { .. })
                );
                if self.only_outdated && !outdated {
                    return None;
                }
                if !query.is_empty() {
                    let desc = spec.localized_description(self.lang).to_ascii_lowercase();
                    let hit = spec.name.to_ascii_lowercase().contains(&query)
                        || spec.id.to_ascii_lowercase().contains(&query)
                        || desc.contains(&query);
                    if !hit {
                        return None;
                    }
                }
                Some(idx)
            })
            .collect();

        // Ordena por instalados primero y luego por número de MCPs (descendente).
        indices.sort_by(|&a, &b| {
            let ida = &self.catalog[a].id;
            let idb = &self.catalog[b].id;
            let ia = self.statuses.get(ida).is_some_and(|st| st.installed);
            let ib = self.statuses.get(idb).is_some_and(|st| st.installed);
            ib.cmp(&ia).then_with(|| {
                let ma = self.mcp.count_for_agent(ida);
                let mb = self.mcp.count_for_agent(idb);
                mb.cmp(&ma)
            })
        });

        indices
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let s = Strings::new(self.lang);
        let total = self.catalog.len();
        let outdated_count = self
            .updates
            .values()
            .filter(|u| matches!(u, UpdateState::Outdated { .. }))
            .count();
        let busy = self.scanning
            || self.pending_update_checks > 0
            || self.mcp.scanning
            || self.mcp.searching;
        let mcp_total = self.mcp.total_installed();

        let feedback_snapshot = self.feedback.clone();
        let mut open_self_release = false;

        // Nivel 1: Masthead minimalista con tabs editoriales subrayadas
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);

            ui_icons::inline_icon(ui, Icon::Hub, 17.0, p.text_primary, 1.7);
            let title_resp = ui.label(
                RichText::new("Agent Hub")
                    .font(FontId::proportional(FONT_BRAND))
                    .strong()
                    .color(p.text_primary),
            );
            if let Some((ref msg, is_err)) = feedback_snapshot {
                title_resp.on_hover_text(msg);
                if is_err {
                    let (dr, dresp) =
                        ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.2, p.accent_red);
                    dresp.on_hover_text(msg);
                }
            }

            let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
            ui.painter().line_segment(
                [sep_rect.center_top(), sep_rect.center_bottom()],
                Stroke::new(1.0_f32, p.bar_border),
            );

            let agents_tab_label = format!("{}  {total}", s.tab_agents());
            let mcp_tab_label = if mcp_total > 0 {
                format!("{}  {mcp_total}", s.tab_mcps())
            } else {
                s.tab_mcps().to_string()
            };
            if seg_button(
                ui,
                &agents_tab_label,
                self.active_tab == ActiveTab::Agents,
                p,
            )
            .clicked()
            {
                self.active_tab = ActiveTab::Agents;
            }
            if seg_button(ui, &mcp_tab_label, self.active_tab == ActiveTab::Mcps, p).clicked() {
                self.active_tab = ActiveTab::Mcps;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                if busy {
                    ui.add_sized([26.0, 26.0], egui::Spinner::new().size(13.0))
                        .on_hover_text(s.tip_scanning());
                } else if ui_icons::icon_button(ui, Icon::Refresh, 26.0, p.icon_fg, None, true, p)
                    .on_hover_text(s.tip_refresh())
                    .clicked()
                {
                    self.reload_and_scan(true);
                }

                let theme_icon = if self.config.dark_mode {
                    Icon::Sun
                } else {
                    Icon::Moon
                };
                let theme_tip = if self.config.dark_mode {
                    s.tip_theme_light()
                } else {
                    s.tip_theme_dark()
                };
                if ui_icons::icon_button(ui, theme_icon, 26.0, p.icon_fg, None, true, p)
                    .on_hover_text(theme_tip)
                    .clicked()
                {
                    self.config.dark_mode = !self.config.dark_mode;
                    self.config_dirty = true;
                }

                let next_lang = match self.lang {
                    Language::Es => Language::En,
                    Language::En => Language::Es,
                };
                if filter_pill(
                    ui,
                    self.lang.code(),
                    false,
                    p.active_neutral_bg,
                    p.active_neutral_fg,
                    p,
                )
                .on_hover_text(format!(
                    "{} → {} · {}",
                    self.lang.label(),
                    next_lang.label(),
                    s.tip_lang()
                ))
                .clicked()
                {
                    self.lang = next_lang;
                    self.config.language = Some(next_lang);
                    self.config_dirty = true;
                }

                if let Some(latest) = self.self_update_latest.clone()
                    && filter_pill(
                        ui,
                        &s.self_update_available(&latest),
                        true,
                        p.accent_orange,
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_self_update(&latest))
                    .clicked()
                {
                    open_self_release = true;
                }
            });
        });
        if open_self_release {
            self.open_target(SELF_RELEASES_URL);
        }

        // Nivel 2 único: rail técnico de contexto + updates (si hay) + buscador
        if self.active_tab == ActiveTab::Agents {
            ui.add_space(6.0);
            let divider_y = ui.cursor().top();
            let row_rect = ui.max_rect();
            ui.painter().line_segment(
                [
                    egui::Pos2::new(row_rect.left(), divider_y),
                    egui::Pos2::new(row_rect.right(), divider_y),
                ],
                Stroke::new(1.0_f32, p.surface_subtle),
            );
            ui.add_space(6.0);

            let mut preset_idx = nearest_preset_index(self.config.global_context_tokens);
            let selected_tokens = CONTEXT_PRESETS[preset_idx];
            let show_updates_filter = outdated_count > 0 || self.only_outdated;
            let updates_w = if outdated_count >= 2 {
                172.0
            } else if show_updates_filter {
                80.0
            } else {
                0.0
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new("CTX")
                        .size(10.0)
                        .monospace()
                        .strong()
                        .color(p.ctx_label),
                )
                .on_hover_text(s.tip_ctx_label());

                let rail_w = (ui.available_width() - (296.0 + updates_w)).clamp(140.0, 420.0);
                if context_step_rail(ui, &mut preset_idx, rail_w, p)
                    .on_hover_text(format!("{}\n{}", s.tip_ctx_label(), s.tip_ctx_slider()))
                    .changed()
                {
                    let next = CONTEXT_PRESETS[preset_idx];
                    self.config.global_context_tokens = next;
                    self.config_dirty = true;
                    self.set_feedback(s.global_ctx_changed(&format_tokens(next), next), false);
                }

                ui.add_sized(
                    [42.0, 18.0],
                    egui::Label::new(
                        RichText::new(format_tokens(selected_tokens))
                            .size(FONT_BODY)
                            .monospace()
                            .strong()
                            .color(p.ctx_value),
                    ),
                )
                .on_hover_text(format!("{selected_tokens} tokens"));

                if show_updates_filter
                    && filter_pill(
                        ui,
                        &s.filter_updates(outdated_count),
                        self.only_outdated,
                        p.accent_orange,
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_filter_updates())
                    .clicked()
                {
                    self.only_outdated = !self.only_outdated;
                }

                if outdated_count >= 2
                    && filter_pill(
                        ui,
                        &s.update_all(outdated_count),
                        true,
                        p.accent_orange,
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_update_all())
                    .clicked()
                {
                    self.update_all_outdated();
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.0_f32, p.input_border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui_icons::inline_icon(ui, Icon::Search, 11.5, p.text_muted, 1.4);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.search)
                                        .frame(false)
                                        .hint_text(s.search_hint())
                                        .desired_width(166.0),
                                );
                                if self.focus_search {
                                    resp.request_focus();
                                    self.focus_search = false;
                                }
                                if !self.search.is_empty()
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
                                    self.search.clear();
                                }
                            });
                        });
                });
            });
        }
    }

    fn render_agent_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        idx: usize,
        card_w: f32,
        p: &Palette,
    ) {
        let s = Strings::new(self.lang);
        let spec_id = self.catalog[idx].id.clone();
        let spec_name = self.catalog[idx].name.clone();
        let spec_cat = self.catalog[idx].category;
        let spec_desc = self.catalog[idx]
            .localized_description(self.lang)
            .to_string();
        let spec_ctx_note = self.catalog[idx]
            .localized_context_note(self.lang)
            .to_string();
        let spec_icon = self.catalog[idx].icon.clone();
        let spec_repo_url = self.catalog[idx].repo_url.clone();
        let spec_web_url = self.catalog[idx].website_url.clone().filter(|w| {
            !w.trim().is_empty() && w.trim_end_matches('/') != spec_repo_url.trim_end_matches('/')
        });
        let install_cmd = self.catalog[idx].install_cmd().to_string();
        let update_cmd = self.catalog[idx].update_cmd().to_string();
        let uninstall_cmd = self.catalog[idx].uninstall_cmd().to_string();

        let (installed, version, exe_path_str, detected_exe) = match self.statuses.get(&spec_id) {
            Some(st) => (
                st.installed,
                st.version.clone(),
                st.executable
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned()),
                st.executable.clone(),
            ),
            None => (false, None, None, None),
        };
        let update_state = self.updates.get(&spec_id).cloned();
        let is_outdated = matches!(update_state, Some(UpdateState::Outdated { .. }));

        let global_ctx = self.config.global_context_tokens;
        let extra_args_str = self.config.extra_args_for(&spec_id).to_string();
        let launch_preview = preview_command(
            &self.catalog[idx],
            AgentAction::Launch,
            global_ctx,
            &extra_args_str,
            detected_exe.as_deref(),
        );

        let border_color = if is_outdated {
            p.card_outdated_border
        } else if installed {
            p.card_installed_border
        } else {
            p.card_border
        };
        let bg_color = if is_outdated {
            p.card_outdated_bg
        } else {
            p.card_bg
        };
        let is_pending = self.pending_actions.iter().any(|pa| pa.agent_id == spec_id);
        let dot_color = if is_pending || is_outdated {
            p.accent_orange
        } else if installed {
            p.accent_green_dot
        } else {
            p.dot_missing
        };

        let pad_x: i8 = 12;
        let pad_y: i8 = 7;
        let inner_w = (card_w - (pad_x as f32 * 2.0) - 2.0).max(240.0);
        let logo_size = 22.0_f32;

        let mut open_url: Option<String> = None;
        let mut open_mcp = false;
        let mut copy_text: Option<String> = None;
        let mut trigger: Option<AgentAction> = None;
        let mut ask_uninstall = false;
        let agent_has_mcp = supports_mcp(&spec_id);
        let agent_mcp_count = self.mcp.count_for_agent(&spec_id);
        let is_expanded = self.expanded_advanced.contains(&spec_id);

        ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
            egui::Frame::new()
                .fill(bg_color)
                .stroke(Stroke::new(1.0_f32, border_color))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(Margin::symmetric(pad_x, pad_y))
                .show(ui, |ui| {
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);

                    // Fila única compacta: logo + nombre + estado + acciones esenciales
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;

                        let texture_id = self
                            .logos
                            .get(ctx, &spec_id, spec_icon.as_deref())
                            .map(|t| t.id());
                        if let Some(tid) = texture_id {
                            ui.add(
                                egui::Image::new((tid, Vec2::splat(logo_size)))
                                    .corner_radius(CornerRadius::same(4)),
                            );
                        } else {
                            let (rect, _) = ui
                                .allocate_exact_size(Vec2::splat(logo_size), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(4), p.surface_subtle);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                spec_name.chars().next().unwrap_or('?').to_ascii_uppercase(),
                                FontId::proportional(11.5),
                                p.text_primary,
                            );
                        }

                        ui.add(
                            egui::Label::new(
                                RichText::new(&spec_name)
                                    .size(FONT_TITLE)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(format!(
                            "{} · {}\n{}",
                            s.category_label(spec_cat),
                            spec_desc,
                            spec_ctx_note
                        ));

                        let (dr, _) =
                            ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                        ui.painter().circle_filled(dr.center(), 2.8, dot_color);

                        if is_pending {
                            ui.add(egui::Spinner::new().size(9.0));
                            ui.label(
                                RichText::new(s.action_in_terminal())
                                    .size(9.5)
                                    .monospace()
                                    .strong()
                                    .color(p.accent_orange),
                            );
                        } else if is_outdated {
                            if let Some(UpdateState::Outdated { latest }) = &update_state {
                                ui.label(
                                    RichText::new(format!("→ {latest}"))
                                        .size(9.6)
                                        .monospace()
                                        .strong()
                                        .color(p.accent_orange),
                                )
                                .on_hover_text(
                                    version
                                        .as_deref()
                                        .map(|v| format!("{v} → {latest}"))
                                        .unwrap_or_else(|| format!("→ {latest}")),
                                );
                            }
                        } else if installed {
                            let ver_short = version
                                .as_deref()
                                .map(|v| v.chars().take(14).collect::<String>())
                                .unwrap_or_else(|| "ok".to_string());
                            let ver_resp = ui.label(
                                RichText::new(ver_short)
                                    .size(9.6)
                                    .monospace()
                                    .color(p.text_secondary),
                            );
                            if let Some(ref path) = exe_path_str {
                                ver_resp.on_hover_text(path);
                            }
                            if matches!(update_state, Some(UpdateState::Checking)) {
                                ui.add(egui::Spinner::new().size(8.5));
                            } else if let Some(UpdateState::UpToDate { latest }) = &update_state {
                                ui_icons::inline_icon(
                                    ui,
                                    Icon::Check,
                                    10.0,
                                    p.accent_green_dot,
                                    1.8,
                                )
                                .on_hover_text(s.up_to_date(latest));
                            } else if let Some(UpdateState::Error(err)) = &update_state {
                                ui.label(
                                    RichText::new("!")
                                        .size(10.0)
                                        .strong()
                                        .color(p.accent_orange),
                                )
                                .on_hover_text(s.update_error(err));
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;

                            if !is_pending {
                                if installed {
                                    if action_button(
                                        ui,
                                        Icon::Play,
                                        s.btn_launch(),
                                        p.active_neutral_bg,
                                        p.active_neutral_fg,
                                        Stroke::NONE,
                                    )
                                    .on_hover_text(s.tip_launch(
                                        &format_tokens(global_ctx),
                                        &launch_preview,
                                        &spec_ctx_note,
                                    ))
                                    .clicked()
                                    {
                                        trigger = Some(AgentAction::Launch);
                                    }

                                    if let Some(UpdateState::Outdated { latest }) = &update_state {
                                        if action_button(
                                            ui,
                                            Icon::Update,
                                            s.btn_update(),
                                            p.accent_orange,
                                            Color32::WHITE,
                                            Stroke::NONE,
                                        )
                                        .on_hover_text(s.tip_update_available(latest, &update_cmd))
                                        .clicked()
                                        {
                                            trigger = Some(AgentAction::Update);
                                        }
                                    } else if outlined_icon_button(
                                        ui,
                                        Icon::Update,
                                        24.0,
                                        p.update_idle_fg,
                                        p.update_idle_border,
                                        p.surface_hover,
                                        p,
                                    )
                                    .on_hover_text(s.tip_update(&update_cmd))
                                    .clicked()
                                    {
                                        trigger = Some(AgentAction::Update);
                                    }
                                } else if action_button(
                                    ui,
                                    Icon::Download,
                                    s.btn_install(),
                                    p.card_bg,
                                    p.text_primary,
                                    Stroke::new(1.0_f32, p.text_primary),
                                )
                                .on_hover_text(s.tip_install(&install_cmd))
                                .clicked()
                                {
                                    trigger = Some(AgentAction::Install);
                                }
                            }

                            let args_bg = is_expanded.then_some(p.icon_active_bg);
                            if ui_icons::icon_button(
                                ui,
                                Icon::Sliders,
                                20.0,
                                if is_expanded {
                                    p.text_primary
                                } else {
                                    p.icon_fg
                                },
                                args_bg,
                                true,
                                p,
                            )
                            .on_hover_text(s.tip_extra_args())
                            .clicked()
                            {
                                if is_expanded {
                                    self.expanded_advanced.remove(&spec_id);
                                } else {
                                    self.expanded_advanced.insert(spec_id.clone());
                                }
                            }

                            if agent_has_mcp {
                                if agent_mcp_count > 0 {
                                    if filter_pill(
                                        ui,
                                        &format!("MCP {agent_mcp_count}"),
                                        true,
                                        p.active_neutral_bg,
                                        p.active_neutral_fg,
                                        p,
                                    )
                                    .on_hover_text(s.mcp_card_tooltip(agent_mcp_count, &spec_name))
                                    .clicked()
                                    {
                                        open_mcp = true;
                                    }
                                } else if ui_icons::icon_button(
                                    ui,
                                    Icon::Plug,
                                    20.0,
                                    p.icon_fg,
                                    None,
                                    true,
                                    p,
                                )
                                .on_hover_text(s.mcp_tip_card_btn())
                                .clicked()
                                {
                                    open_mcp = true;
                                }
                            }
                        });
                    });

                    if is_expanded {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(s.category_label(spec_cat).to_ascii_uppercase())
                                    .size(8.8)
                                    .monospace()
                                    .color(p.text_muted),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&spec_desc).size(10.2).color(p.text_secondary),
                                )
                                .truncate(),
                            )
                            .on_hover_text(format!("{spec_desc}\n{spec_ctx_note}"));
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mut extra = extra_args_str.clone();
                            let cmd_to_copy = if installed {
                                launch_preview.clone()
                            } else {
                                install_cmd.clone()
                            };
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if installed
                                    && !uninstall_cmd.trim().is_empty()
                                    && !is_pending
                                    && ui_icons::icon_button(
                                        ui,
                                        Icon::Trash,
                                        20.0,
                                        p.accent_red,
                                        None,
                                        true,
                                        p,
                                    )
                                    .on_hover_text(s.tip_uninstall(&uninstall_cmd))
                                    .clicked()
                                {
                                    ask_uninstall = true;
                                }

                                if ui_icons::icon_button(
                                    ui,
                                    Icon::Code,
                                    20.0,
                                    p.icon_fg,
                                    None,
                                    true,
                                    p,
                                )
                                .on_hover_text(format!("GitHub · {spec_repo_url}"))
                                .clicked()
                                {
                                    open_url = Some(spec_repo_url.clone());
                                }

                                if let Some(ref web_url) = spec_web_url
                                    && ui_icons::icon_button(
                                        ui,
                                        Icon::Globe,
                                        20.0,
                                        p.icon_fg,
                                        None,
                                        true,
                                        p,
                                    )
                                    .on_hover_text(s.tip_web(web_url))
                                    .clicked()
                                {
                                    open_url = Some(web_url.clone());
                                }

                                if !extra_args_str.is_empty()
                                    && ui_icons::icon_button(
                                        ui,
                                        Icon::Close,
                                        20.0,
                                        p.text_muted,
                                        None,
                                        true,
                                        p,
                                    )
                                    .on_hover_text(s.tip_reset_args())
                                    .clicked()
                                {
                                    self.config.set_extra_args(&spec_id, String::new());
                                    self.config_dirty = true;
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
                                .on_hover_text(format!("{}\n{cmd_to_copy}", s.tip_copy_cmd()))
                                .clicked()
                                {
                                    copy_text = Some(cmd_to_copy);
                                }

                                let edit_w = (ui.available_width() - 4.0).max(80.0);
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut extra)
                                            .desired_width(edit_w)
                                            .hint_text(s.extra_args_hint()),
                                    )
                                    .changed()
                                {
                                    self.config.set_extra_args(&spec_id, extra);
                                    self.config_dirty = true;
                                }
                            });
                        });
                    }
                });
        });

        if let Some(url) = open_url {
            self.open_target(&url);
        }
        if open_mcp {
            self.active_tab = ActiveTab::Mcps;
            self.mcp.sub_tab = McpSubTab::Installed;
            self.mcp.agent_filter = Some(spec_id);
        }
        if let Some(text) = copy_text {
            ctx.copy_text(text.clone());
            self.set_feedback(s.copied_cmd(&text), false);
        }
        if ask_uninstall {
            self.confirm_uninstall = Some(idx);
        }
        if let Some(action) = trigger {
            self.trigger_action_by_index(idx, action);
        }
    }

    fn render_uninstall_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(idx) = self.confirm_uninstall else {
            return;
        };
        let Some(spec) = self.catalog.get(idx) else {
            self.confirm_uninstall = None;
            return;
        };
        let s = Strings::new(self.lang);
        let name = spec.name.clone();
        let uninstall_cmd = spec.uninstall_cmd().to_string();

        egui::Area::new(egui::Id::new("uninstall_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.painter().rect_filled(screen, 0.0, p.modal_backdrop);
                ui.allocate_rect(screen, egui::Sense::click());
            });

        let mut do_confirm = false;
        let mut do_cancel = false;

        egui::Window::new(s.confirm_uninstall_title())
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
                ui.label(
                    RichText::new(s.confirm_uninstall_body(&name))
                        .size(13.0)
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.surface_subtle_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&uninstall_cmd)
                                    .size(10.0)
                                    .monospace()
                                    .color(p.text_secondary),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let del_btn = egui::Button::new(
                        RichText::new(s.action_label(crate::i18n::ActionKey::Uninstall))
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
            self.confirm_uninstall = None;
        } else if do_confirm {
            self.confirm_uninstall = None;
            self.trigger_action_by_index(idx, AgentAction::Uninstall);
        }
    }

    fn render_feedback_toast(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((msg, is_err)) = self.feedback.clone() else {
            return;
        };
        if !is_err && let Some(shown_at) = self.feedback_at {
            let elapsed = shown_at.elapsed();
            if elapsed >= TOAST_AUTO_DISMISS {
                self.feedback = None;
                self.feedback_at = None;
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let s = Strings::new(self.lang);
        let (bg, border, fg) = if is_err {
            (p.warning_bg, p.warning_border, p.warning_fg)
        } else {
            (p.card_bg, p.card_installed_border, p.text_primary)
        };
        let mut dismiss = false;

        egui::Area::new(egui::Id::new("feedback_toast"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -14.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let dot_color = if is_err {
                                p.accent_red
                            } else {
                                p.accent_green_dot
                            };
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                            ui.painter().circle_filled(dr.center(), 2.8, dot_color);
                            let short: String = msg.chars().take(78).collect();
                            let label = if msg.chars().count() > 78 {
                                format!("{short}...")
                            } else {
                                short
                            };
                            ui.label(RichText::new(label).size(FONT_CAPTION).color(fg))
                                .on_hover_text(&msg);
                            if ui_icons::icon_button(
                                ui,
                                Icon::Close,
                                16.0,
                                p.text_muted,
                                None,
                                true,
                                p,
                            )
                            .on_hover_text(s.tip_dismiss())
                            .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
            });

        if dismiss {
            self.feedback = None;
            self.feedback_at = None;
        }
    }
}

impl eframe::App for AgentHubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        self.poll_pending_actions(ctx);
        self.poll_scan(ctx);
        self.track_window_size(ctx);

        let p = Palette::for_mode(self.config.dark_mode);
        let s = Strings::new(self.lang);

        let top_resp = egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(p.top_bg)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui, &p);
            });
        let top_rect = top_resp.response.rect;
        ctx.layer_painter(top_resp.response.layer_id).line_segment(
            [top_rect.left_bottom(), top_rect.right_bottom()],
            Stroke::new(1.0_f32, p.bar_border),
        );

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                if self.active_tab == ActiveTab::Mcps {
                    if let Some((msg, is_err)) = self.mcp.render_view(
                        ui,
                        &self.catalog,
                        &self.statuses,
                        &mut self.config,
                        &mut self.config_dirty,
                        self.lang,
                        &p,
                    ) {
                        self.set_feedback(msg, is_err);
                    }
                    return;
                }

                let visible = self.visible_indices();
                let avail_w = ui.available_width();
                let scrollbar_gutter = 14.0_f32;
                let gap = 6.0_f32;
                let use_two_cols = avail_w >= TWO_COL_MIN_WIDTH;
                let usable_w = (avail_w - scrollbar_gutter).max(340.0);
                let card_w = if use_two_cols {
                    ((usable_w - gap) * 0.5).max(340.0)
                } else {
                    usable_w
                };

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.scanning && self.statuses.is_empty() {
                            let skel_count = 6usize;
                            if use_two_cols {
                                for _ in 0..(skel_count / 2) {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        render_skeleton_card(ui, card_w, &p);
                                        render_skeleton_card(ui, card_w, &p);
                                    });
                                    ui.add_space(gap);
                                }
                            } else {
                                for _ in 0..skel_count {
                                    render_skeleton_card(ui, card_w, &p);
                                    ui.add_space(gap);
                                }
                            }
                            return;
                        }

                        if visible.is_empty() {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(s.empty_filter())
                                        .size(12.5)
                                        .color(p.text_secondary),
                                );
                                ui.add_space(8.0);
                                if filter_pill(
                                    ui,
                                    s.clear_filters(),
                                    true,
                                    p.accent_blue,
                                    Color32::WHITE,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.search.clear();
                                    self.only_outdated = false;
                                }
                            });
                            return;
                        }

                        if use_two_cols {
                            for chunk in visible.chunks(2) {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    self.render_agent_card(ui, ctx, chunk[0], card_w, &p);
                                    if let Some(&second) = chunk.get(1) {
                                        self.render_agent_card(ui, ctx, second, card_w, &p);
                                    }
                                });
                                ui.add_space(gap);
                            }
                        } else {
                            for idx in visible {
                                self.render_agent_card(ui, ctx, idx, card_w, &p);
                                ui.add_space(gap);
                            }
                        }
                    });
            });

        self.render_uninstall_modal(ctx, &p);
        if let Some((msg, is_err)) =
            self.mcp
                .render_modals(ctx, &self.catalog, &self.statuses, self.lang, &p)
        {
            self.set_feedback(msg, is_err);
        }
        self.render_feedback_toast(ctx, &p);
        self.persist_if_dirty();
    }
}

pub(crate) fn seg_button(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    p: &Palette,
) -> egui::Response {
    let font = FontId::proportional(12.0);
    let color_idle = if active {
        p.text_primary
    } else {
        p.text_secondary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color_idle);
    let size = Vec2::new(galley.size().x + 12.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let fg = if active || resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let pos = egui::Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5 - 1.0,
    );
    ui.painter().galley(pos, galley, fg);
    if active {
        ui.painter().line_segment(
            [
                egui::Pos2::new(rect.left() + 4.0, rect.bottom() - 1.5),
                egui::Pos2::new(rect.right() - 4.0, rect.bottom() - 1.5),
            ],
            Stroke::new(2.0_f32, p.text_primary),
        );
    } else if resp.hovered() {
        ui.painter().line_segment(
            [
                egui::Pos2::new(rect.left() + 4.0, rect.bottom() - 1.5),
                egui::Pos2::new(rect.right() - 4.0, rect.bottom() - 1.5),
            ],
            Stroke::new(1.0_f32, p.rail_tick),
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Pista discreta de 10 pasos para elegir la ventana de contexto global (clic o arrastre).
fn context_step_rail(
    ui: &mut egui::Ui,
    preset_idx: &mut usize,
    width: f32,
    p: &Palette,
) -> egui::Response {
    let steps = CONTEXT_PRESETS.len();
    let max_idx = steps.saturating_sub(1).max(1) as f32;
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::click_and_drag());
    let pad = 8.0_f32;
    let x0 = rect.left() + pad;
    let x1 = rect.right() - pad;
    let cy = rect.center().y;

    if (resp.clicked() || resp.dragged())
        && let Some(pointer) = resp.interact_pointer_pos()
    {
        let t = ((pointer.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
        let next = (t * max_idx).round() as usize;
        if next != *preset_idx {
            *preset_idx = next;
            resp.mark_changed();
        }
    }

    let painter = ui.painter();
    let active_t = (*preset_idx as f32) / max_idx;
    let active_x = x0 + active_t * (x1 - x0);

    // Carril base y tramo activo en tinta
    painter.line_segment(
        [egui::Pos2::new(x0, cy), egui::Pos2::new(x1, cy)],
        Stroke::new(2.0_f32, p.rail_track),
    );
    painter.line_segment(
        [egui::Pos2::new(x0, cy), egui::Pos2::new(active_x, cy)],
        Stroke::new(2.2_f32, p.text_primary),
    );

    // Ticks verticales de precisión para los 10 presets
    for i in 0..steps {
        let tx = x0 + (i as f32 / max_idx) * (x1 - x0);
        let half_h = if i == 0 || i == steps - 1 || i == 4 {
            5.0
        } else {
            3.2
        };
        let color = if i <= *preset_idx {
            p.text_primary
        } else {
            p.rail_tick
        };
        painter.line_segment(
            [
                egui::Pos2::new(tx, cy - half_h),
                egui::Pos2::new(tx, cy + half_h),
            ],
            Stroke::new(1.0_f32, color),
        );
    }

    // Etiquetas mínimas de referencia en los extremos
    let label_y = rect.bottom() - 1.0;
    painter.text(
        egui::Pos2::new(x0, label_y),
        egui::Align2::LEFT_BOTTOM,
        "4K",
        FontId::monospace(8.0),
        p.text_muted,
    );
    painter.text(
        egui::Pos2::new(x1, label_y),
        egui::Align2::RIGHT_BOTTOM,
        "1M",
        FontId::monospace(8.0),
        p.text_muted,
    );

    // Indicador vertical técnico en naranja
    if resp.hovered() || resp.dragged() {
        let halo =
            egui::Rect::from_center_size(egui::Pos2::new(active_x, cy), Vec2::new(12.0, 18.0));
        painter.rect_filled(
            halo,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(
                p.accent_orange.r(),
                p.accent_orange.g(),
                p.accent_orange.b(),
                32,
            ),
        );
    }
    let thumb = egui::Rect::from_center_size(egui::Pos2::new(active_x, cy), Vec2::new(6.0, 14.0));
    painter.rect_filled(thumb, CornerRadius::same(2), p.accent_orange);

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn render_skeleton_card(ui: &mut egui::Ui, card_w: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 38.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(5),
        p.card_bg,
        Stroke::new(1.0_f32, p.card_border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + 23.0, rect.center().y),
        Vec2::splat(20.0),
    );
    painter.rect_filled(icon_rect, CornerRadius::same(4), p.surface_subtle);
    let title_rect = egui::Rect::from_min_size(
        egui::Pos2::new(rect.left() + 42.0, rect.center().y - 5.0),
        Vec2::new((card_w * 0.28).clamp(72.0, 140.0), 10.0),
    );
    painter.rect_filled(title_rect, CornerRadius::same(3), p.surface_subtle);
    let btn_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.right() - 42.0, rect.center().y),
        Vec2::new(60.0, 20.0),
    );
    painter.rect_filled(btn_rect, CornerRadius::same(5), p.surface_subtle);
}

fn outlined_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    fg: Color32,
    border: Color32,
    hover_bg: Color32,
    p: &Palette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let bg = if resp.is_pointer_button_down_on() {
        p.icon_active_bg
    } else if resp.hovered() {
        hover_bg
    } else {
        p.card_bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let inner = egui::Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5));
    ui_icons::paint(ui.painter(), inner, icon, fg, 1.45);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn action_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    fill: Color32,
    fg: Color32,
    stroke: Stroke,
) -> egui::Response {
    let font = FontId::proportional(FONT_CAPTION);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let icon_sz = 10.5_f32;
    let gap = 4.5_f32;
    let pad_x = 9.0_f32;
    let total_w = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), egui::Sense::click());
    let effective_fill = if resp.is_pointer_button_down_on() || resp.hovered() {
        let is_dark = fill.r() < 60 && fill.g() < 60 && fill.b() < 60;
        let step: i16 = if resp.is_pointer_button_down_on() {
            38
        } else {
            22
        };
        let delta: i16 = if is_dark { step } else { -step / 2 };
        let adj = |v: u8| -> u8 { (v as i16 + delta).clamp(0, 255) as u8 };
        Color32::from_rgba_unmultiplied(adj(fill.r()), adj(fill.g()), adj(fill.b()), fill.a())
    } else {
        fill
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        effective_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    ui_icons::paint(ui.painter(), icon_rect, icon, fg, 1.5);
    let text_pos = egui::Pos2::new(
        rect.left() + pad_x + icon_sz + gap,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn filter_pill(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    active_bg: Color32,
    active_fg: Color32,
    p: &Palette,
) -> egui::Response {
    let font = FontId::proportional(FONT_MICRO + 1.3);
    let fg = if active { active_fg } else { p.pill_idle_fg };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), fg);
    let size = Vec2::new(galley.size().x + 14.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let effective_fg = if active {
        active_fg
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.pill_idle_fg
    };
    let bg = if active {
        active_bg
    } else if resp.hovered() {
        p.pill_idle_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, effective_fg);
    let pos = egui::Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, effective_fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
