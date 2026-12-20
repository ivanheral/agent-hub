use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, format_tokens, load_catalog, nearest_preset_index,
};
use crate::config::{AppConfig, CategoryFilter, LaunchShell, LayoutMode, SortMode, StatusFilter, Theme};
use crate::context_sync::sync_agent_context;
use crate::detector::{AgentStatus, scan_catalog};
use crate::i18n::{Language, Strings};
use crate::icons::LogoCache;
use crate::runner::{AgentAction, preview_command, read_done_marker, run_action};
use crate::ui_icons::{self, Icon};
use crate::updater::{UpdateState, check_self_update, check_update};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Key, Layout, Margin, RichText, Stroke, Vec2,
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const PENDING_ACTION_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const TWO_COL_MIN_WIDTH: f32 = 980.0;
const SELF_RELEASES_URL: &str = "https://github.com/ivanheral/agent-hub/releases/latest";

#[derive(Clone, Copy)]
struct Palette {
    canvas: Color32,
    top_bg: Color32,
    bottom_bg: Color32,
    card_bg: Color32,
    card_border: Color32,
    card_installed_bg: Color32,
    card_installed_border: Color32,
    card_outdated_bg: Color32,
    card_outdated_border: Color32,
    bar_border: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    surface_subtle: Color32,
    surface_subtle_border: Color32,
    surface_hover: Color32,
    ctx_bg: Color32,
    ctx_border: Color32,
    ctx_label: Color32,
    ctx_value: Color32,
    disabled_bg: Color32,
    disabled_fg: Color32,
    disabled_border: Color32,
    update_idle_bg: Color32,
    update_idle_fg: Color32,
    update_idle_border: Color32,
    outdated_pill_bg: Color32,
    outdated_pill_border: Color32,
    outdated_pill_fg: Color32,
    icon_fg: Color32,
    icon_active_bg: Color32,
    logo_bg: Color32,
    logo_border: Color32,
    pill_idle_bg: Color32,
    pill_idle_fg: Color32,
    pill_idle_hover: Color32,
    pill_idle_border: Color32,
    active_neutral_bg: Color32,
    active_neutral_fg: Color32,
    // Colores semánticos centralizados
    accent_blue: Color32,
    accent_green: Color32,
    accent_green_dot: Color32,
    accent_orange: Color32,
    accent_red: Color32,
    dot_missing: Color32,
    filter_missing_bg: Color32,
    modal_backdrop: Color32,
}

impl Palette {
    fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Light => Self {
                canvas: Color32::from_rgb(236, 239, 244),
                top_bg: Color32::from_rgb(248, 250, 252),
                bottom_bg: Color32::from_rgb(229, 233, 240),
                card_bg: Color32::WHITE,
                card_border: Color32::from_rgb(218, 224, 233),
                card_installed_bg: Color32::from_rgb(242, 253, 246),
                card_installed_border: Color32::from_rgb(134, 239, 172),
                card_outdated_bg: Color32::from_rgb(255, 251, 235),
                card_outdated_border: Color32::from_rgb(245, 158, 11),
                bar_border: Color32::from_rgb(218, 224, 233),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(100, 116, 139),
                text_muted: Color32::from_rgb(120, 132, 150),
                surface_subtle: Color32::from_rgb(241, 245, 249),
                surface_subtle_border: Color32::from_rgb(220, 226, 235),
                surface_hover: Color32::from_rgb(226, 232, 240),
                ctx_bg: Color32::from_rgb(239, 246, 255),
                ctx_border: Color32::from_rgb(191, 219, 254),
                ctx_label: Color32::from_rgb(30, 64, 175),
                ctx_value: Color32::from_rgb(37, 99, 235),
                disabled_bg: Color32::from_rgb(241, 245, 249),
                disabled_fg: Color32::from_rgb(168, 178, 192),
                disabled_border: Color32::from_rgb(226, 232, 240),
                update_idle_bg: Color32::from_rgb(229, 234, 241),
                update_idle_fg: Color32::from_rgb(71, 85, 105),
                update_idle_border: Color32::from_rgb(208, 216, 228),
                outdated_pill_bg: Color32::from_rgb(254, 243, 199),
                outdated_pill_border: Color32::from_rgb(251, 191, 36),
                outdated_pill_fg: Color32::from_rgb(180, 83, 9),
                icon_fg: Color32::from_rgb(90, 104, 124),
                icon_active_bg: Color32::from_rgb(219, 234, 254),
                logo_bg: Color32::from_rgb(248, 250, 252),
                logo_border: Color32::from_rgb(226, 232, 240),
                pill_idle_bg: Color32::from_rgb(238, 242, 246),
                pill_idle_fg: Color32::from_rgb(71, 85, 105),
                pill_idle_hover: Color32::from_rgb(226, 232, 240),
                pill_idle_border: Color32::from_rgb(220, 226, 235),
                active_neutral_bg: Color32::from_rgb(15, 23, 42),
                active_neutral_fg: Color32::WHITE,
                accent_blue: Color32::from_rgb(37, 99, 235),
                accent_green: Color32::from_rgb(22, 163, 74),
                accent_green_dot: Color32::from_rgb(34, 197, 94),
                accent_orange: Color32::from_rgb(234, 88, 12),
                accent_red: Color32::from_rgb(239, 68, 68),
                dot_missing: Color32::from_rgb(120, 134, 154),
                filter_missing_bg: Color32::from_rgb(71, 85, 105),
                modal_backdrop: Color32::from_rgba_unmultiplied(15, 23, 42, 95),
            },
            Theme::Dark => Self {
                canvas: Color32::from_rgb(15, 18, 25),
                top_bg: Color32::from_rgb(20, 25, 35),
                bottom_bg: Color32::from_rgb(12, 15, 22),
                card_bg: Color32::from_rgb(24, 30, 42),
                card_border: Color32::from_rgb(38, 47, 64),
                card_installed_bg: Color32::from_rgb(18, 34, 28),
                card_installed_border: Color32::from_rgb(34, 110, 76),
                card_outdated_bg: Color32::from_rgb(41, 30, 15),
                card_outdated_border: Color32::from_rgb(217, 119, 6),
                bar_border: Color32::from_rgb(34, 42, 57),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(148, 163, 184),
                text_muted: Color32::from_rgb(100, 116, 139),
                surface_subtle: Color32::from_rgb(30, 38, 52),
                surface_subtle_border: Color32::from_rgb(46, 57, 76),
                surface_hover: Color32::from_rgb(42, 52, 70),
                ctx_bg: Color32::from_rgb(26, 39, 64),
                ctx_border: Color32::from_rgb(45, 72, 118),
                ctx_label: Color32::from_rgb(147, 197, 253),
                ctx_value: Color32::from_rgb(96, 165, 250),
                disabled_bg: Color32::from_rgb(30, 36, 48),
                disabled_fg: Color32::from_rgb(82, 94, 112),
                disabled_border: Color32::from_rgb(42, 51, 66),
                update_idle_bg: Color32::from_rgb(38, 46, 62),
                update_idle_fg: Color32::from_rgb(186, 200, 220),
                update_idle_border: Color32::from_rgb(56, 68, 90),
                outdated_pill_bg: Color32::from_rgb(69, 42, 12),
                outdated_pill_border: Color32::from_rgb(217, 119, 6),
                outdated_pill_fg: Color32::from_rgb(252, 211, 77),
                icon_fg: Color32::from_rgb(148, 163, 184),
                icon_active_bg: Color32::from_rgb(30, 58, 102),
                logo_bg: Color32::from_rgb(240, 243, 248),
                logo_border: Color32::from_rgb(52, 62, 82),
                pill_idle_bg: Color32::from_rgb(28, 35, 48),
                pill_idle_fg: Color32::from_rgb(176, 190, 210),
                pill_idle_hover: Color32::from_rgb(42, 52, 70),
                pill_idle_border: Color32::from_rgb(46, 57, 76),
                active_neutral_bg: Color32::from_rgb(241, 245, 249),
                active_neutral_fg: Color32::from_rgb(15, 23, 42),
                accent_blue: Color32::from_rgb(37, 99, 235),
                accent_green: Color32::from_rgb(22, 163, 74),
                accent_green_dot: Color32::from_rgb(34, 197, 94),
                accent_orange: Color32::from_rgb(234, 88, 12),
                accent_red: Color32::from_rgb(239, 68, 68),
                dot_missing: Color32::from_rgb(120, 134, 154),
                filter_missing_bg: Color32::from_rgb(71, 85, 105),
                modal_backdrop: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            },
        }
    }
}

fn category_filter_label(cat: CategoryFilter, s: &Strings) -> &'static str {
    match cat {
        CategoryFilter::All => s.category_all(),
        CategoryFilter::CodingCli => "Coding CLI",
        CategoryFilter::PersonalGateway => "Personal",
        CategoryFilter::Autonomous => s.category_autonomous(),
    }
}

fn category_filter_matches(filter: CategoryFilter, cat: AgentCategory) -> bool {
    match filter {
        CategoryFilter::All => true,
        CategoryFilter::CodingCli => cat == AgentCategory::CodingCli,
        CategoryFilter::PersonalGateway => cat == AgentCategory::PersonalGateway,
        CategoryFilter::Autonomous => cat == AgentCategory::Autonomous,
    }
}

fn sort_mode_label(mode: SortMode, s: &Strings) -> &'static str {
    match mode {
        SortMode::Catalog => s.sort_catalog(),
        SortMode::InstalledFirst => s.sort_installed(),
        SortMode::OutdatedFirst => s.sort_outdated(),
        SortMode::NameAsc => s.sort_name(),
    }
}

struct PendingAction {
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
    applied_theme: Option<Theme>,
    search: String,
    focus_search: bool,
    show_options_panel: bool,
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
}

impl AgentHubApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, config: AppConfig, config_warn: Option<String>) -> Self {
        let lang = config.language.unwrap_or_else(Language::detect_system);
        let (catalog, catalog_warn) = load_catalog(lang);
        let s = Strings::new(lang);
        let initial_feedback = if let Some(warn) = config_warn.or(catalog_warn) {
            Some((warn, true))
        } else {
            Some((s.scanning().to_string(), false))
        };
        let last_window_size = config.window_size;
        let mut app = Self {
            catalog,
            statuses: HashMap::new(),
            updates: HashMap::new(),
            logos: LogoCache::default(),
            config,
            lang,
            applied_theme: None,
            search: String::new(),
            focus_search: false,
            show_options_panel: false,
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
        };
        app.start_scan(false);
        app.start_self_update_check(false);
        app
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let theme = self.config.theme;
        if self.applied_theme == Some(theme) {
            return;
        }
        self.applied_theme = Some(theme);
        let p = Palette::for_theme(theme);

        let mut visuals = match theme {
            Theme::Light => egui::Visuals::light(),
            Theme::Dark => egui::Visuals::dark(),
        };
        visuals.panel_fill = p.canvas;
        visuals.window_fill = p.card_bg;
        visuals.extreme_bg_color = match theme {
            Theme::Light => Color32::WHITE,
            Theme::Dark => Color32::from_rgb(11, 14, 20),
        };
        visuals.widgets.noninteractive.bg_fill = p.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.bar_border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.inactive.bg_fill = p.surface_subtle;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.surface_subtle_border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.pill_idle_fg);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = p.surface_hover;
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = p.surface_hover;
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = p.accent_blue;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(7.0, 3.0);
        style.spacing.interact_size.y = 18.0;
        style.spacing.slider_width = 110.0;
        ctx.set_style(style);
    }

    fn reload_and_scan(&mut self, force_updates: bool) {
        let (catalog, warn) = load_catalog(self.lang);
        self.catalog = catalog;
        self.logos.clear();
        if let Some(w) = warn {
            self.feedback = Some((w, true));
        }
        self.start_scan(force_updates);
        self.start_self_update_check(force_updates);
    }

    fn start_scan(&mut self, force_updates: bool) {
        if self.scanning {
            return;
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
                    finished_feedback = Some((s.action_completed(label, &pending.agent_name), false));
                } else {
                    finished_feedback = Some((s.action_failed(label, &pending.agent_name), true));
                }
                need_rescan = true;
                return false;
            }
            if now.duration_since(pending.started_at) >= PENDING_ACTION_TIMEOUT {
                expired += 1;
                return false;
            }
            true
        });

        if let Some(fb) = finished_feedback {
            self.feedback = Some(fb);
        } else if expired > 0 {
            self.feedback = Some((s.pending_expired(expired), true));
        }

        if need_rescan {
            self.start_scan(true);
        } else if !self.pending_actions.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(650));
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let s = Strings::new(self.lang);
        if self.scanning {
            if let Some(rx) = &self.scan_rx {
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

        if let Some(rx) = &self.self_update_rx {
            match rx.try_recv() {
                Ok(latest) => {
                    self.self_update_latest = latest;
                    self.self_update_rx = None;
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
            self.focus_search = true;
        }
        if trigger_refresh && !self.scanning {
            self.reload_and_scan(true);
        }
        if press_escape {
            if self.confirm_uninstall.is_some() {
                self.confirm_uninstall = None;
            } else if !self.search.is_empty() {
                self.search.clear();
            } else if self.show_options_panel {
                self.show_options_panel = false;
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
            self.feedback = Some((err, true));
        }
    }

    fn open_target(&mut self, target: &str) {
        if let Err(err) = open::that(target) {
            let s = Strings::new(self.lang);
            self.feedback = Some((s.err_open(target, &err.to_string()), true));
        }
    }

    fn pick_working_dir(&mut self) {
        let s = Strings::new(self.lang);
        let mut dialog = rfd::FileDialog::new();
        let current = Path::new(&self.config.working_dir);
        if current.is_dir() {
            dialog = dialog.set_directory(current);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.config.working_dir = folder.to_string_lossy().into_owned();
            self.config_dirty = true;
            self.feedback = Some((s.cwd_selected(&self.config.working_dir), false));
        }
    }

    fn open_custom_agents_file(&mut self) {
        let s = Strings::new(self.lang);
        let Some(path) = AppConfig::custom_agents_path() else {
            return;
        };
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let template = "[\n  {\n    \"id\": \"ejemplo-agente\",\n    \"name\": \"Ejemplo\",\n    \"description\": \"Agente personalizado\",\n    \"description_en\": \"Custom agent\",\n    \"category\": \"CodingCli\",\n    \"binaries\": [\"ejemplo\"],\n    \"repo_url\": \"https://github.com/user/repo\",\n    \"icon\": \"\",\n    \"install_win\": \"npm install -g ejemplo\",\n    \"update_win\": \"npm install -g ejemplo@latest\",\n    \"uninstall_win\": \"npm uninstall -g ejemplo\",\n    \"install_unix\": \"npm install -g ejemplo\",\n    \"update_unix\": \"npm install -g ejemplo@latest\",\n    \"uninstall_unix\": \"npm uninstall -g ejemplo\",\n    \"launch_cmd\": \"ejemplo\"\n  }\n]\n";
            if let Err(err) = fs::write(&path, template) {
                self.feedback = Some((err.to_string(), true));
                return;
            }
        }
        let display = path.display().to_string();
        if let Err(err) = open::that(&path) {
            self.feedback = Some((s.err_open(&display, &err.to_string()), true));
        } else {
            self.feedback = Some((s.editing_agents_json(&display), false));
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
            &self.config.working_dir,
            detected_exe,
            self.config.launch_shell,
            self.lang,
        ) {
            Ok(outcome) => {
                if let Some(marker) = outcome.done_marker {
                    self.pending_actions.push(PendingAction {
                        agent_name: spec.name,
                        action,
                        marker,
                        started_at: Instant::now(),
                    });
                }
                self.feedback = Some((format!("{}{synced_note}", outcome.message), has_warn));
            }
            Err(err) => self.feedback = Some((err, true)),
        }
    }

    fn update_all_outdated(&mut self) {
        let indices: Vec<usize> = self
            .catalog
            .iter()
            .enumerate()
            .filter_map(|(idx, spec)| {
                let installed = self.statuses.get(&spec.id).is_some_and(|st| st.installed);
                let outdated = matches!(self.updates.get(&spec.id), Some(UpdateState::Outdated { .. }));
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
        self.feedback = Some((s.updating_all_started(count), false));
    }

    fn visible_indices(&self) -> Vec<usize> {
        let query = self.search.trim().to_ascii_lowercase();
        let mut indices: Vec<usize> = self
            .catalog
            .iter()
            .enumerate()
            .filter_map(|(idx, spec)| {
                if !category_filter_matches(self.config.last_category_filter, spec.category) {
                    return None;
                }
                let installed = self.statuses.get(&spec.id).is_some_and(|st| st.installed);
                let outdated = matches!(self.updates.get(&spec.id), Some(UpdateState::Outdated { .. }));
                match self.config.last_status_filter {
                    StatusFilter::All => {}
                    StatusFilter::Installed if !installed => return None,
                    StatusFilter::Outdated if !outdated => return None,
                    StatusFilter::Missing if installed => return None,
                    _ => {}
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

        match self.config.sort_mode {
            SortMode::Catalog => {}
            SortMode::NameAsc => {
                indices.sort_by(|&a, &b| {
                    self.catalog[a]
                        .name
                        .to_ascii_lowercase()
                        .cmp(&self.catalog[b].name.to_ascii_lowercase())
                });
            }
            SortMode::InstalledFirst => {
                indices.sort_by(|&a, &b| {
                    let ia = self.statuses.get(&self.catalog[a].id).is_some_and(|st| st.installed);
                    let ib = self.statuses.get(&self.catalog[b].id).is_some_and(|st| st.installed);
                    ib.cmp(&ia).then_with(|| Ordering::Equal)
                });
            }
            SortMode::OutdatedFirst => {
                indices.sort_by(|&a, &b| {
                    let score = |idx: usize| -> u8 {
                        let id = &self.catalog[idx].id;
                        if matches!(self.updates.get(id), Some(UpdateState::Outdated { .. })) {
                            2
                        } else if self.statuses.get(id).is_some_and(|st| st.installed) {
                            1
                        } else {
                            0
                        }
                    };
                    score(b).cmp(&score(a))
                });
            }
        }

        indices
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let s = Strings::new(self.lang);
        let total = self.catalog.len();
        let installed_count = self.statuses.values().filter(|st| st.installed).count();
        let outdated_count = self
            .updates
            .values()
            .filter(|u| matches!(u, UpdateState::Outdated { .. }))
            .count();
        let missing_count = total.saturating_sub(installed_count);
        let busy = self.scanning || self.pending_update_checks > 0;

        // Fila 1: Marca + filtros de estado a la izquierda, controles de ventana/idioma/refresco a la derecha
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);

            ui_icons::inline_icon(ui, Icon::Hub, 16.0, p.ctx_value, 1.6);
            ui.label(
                RichText::new("Agent Hub")
                    .font(FontId::proportional(14.0))
                    .strong()
                    .color(p.text_primary),
            );

            ui.add_space(2.0);

            if filter_pill(
                ui,
                &s.filter_all(total),
                self.config.last_status_filter == StatusFilter::All,
                p.active_neutral_bg,
                p.active_neutral_fg,
                p,
            )
            .clicked()
            {
                self.config.last_status_filter = StatusFilter::All;
                self.config_dirty = true;
            }
            if filter_pill(
                ui,
                &s.filter_installed(installed_count),
                self.config.last_status_filter == StatusFilter::Installed,
                p.accent_green,
                Color32::WHITE,
                p,
            )
            .clicked()
            {
                self.config.last_status_filter = StatusFilter::Installed;
                self.config_dirty = true;
            }
            if outdated_count > 0 || self.config.last_status_filter == StatusFilter::Outdated {
                if filter_pill(
                    ui,
                    &s.filter_updates(outdated_count),
                    self.config.last_status_filter == StatusFilter::Outdated,
                    p.accent_orange,
                    Color32::WHITE,
                    p,
                )
                .on_hover_text(s.tip_filter_updates())
                .clicked()
                {
                    self.config.last_status_filter = StatusFilter::Outdated;
                    self.config_dirty = true;
                }
            }
            if filter_pill(
                ui,
                &s.filter_missing(missing_count),
                self.config.last_status_filter == StatusFilter::Missing,
                p.filter_missing_bg,
                Color32::WHITE,
                p,
            )
            .clicked()
            {
                self.config.last_status_filter = StatusFilter::Missing;
                self.config_dirty = true;
            }

            if outdated_count >= 2 {
                if filter_pill(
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
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                if busy {
                    ui.add_sized([24.0, 24.0], egui::Spinner::new().size(13.0))
                        .on_hover_text(s.tip_scanning());
                } else if ui_icons::icon_button(ui, Icon::Refresh, 24.0, p.icon_fg, None, true)
                    .on_hover_text(s.tip_refresh())
                    .clicked()
                {
                    self.reload_and_scan(true);
                }

                // Selector de idioma rápido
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
                .on_hover_text(format!("{} → {} · {}", self.lang.label(), next_lang.label(), s.tip_lang()))
                .clicked()
                {
                    self.lang = next_lang;
                    self.config.language = Some(next_lang);
                    self.config_dirty = true;
                }

                // Selector de tema claro / oscuro
                let (theme_icon, theme_tip) = match self.config.theme {
                    Theme::Light => (Icon::Moon, s.tip_theme_dark()),
                    Theme::Dark => (Icon::Sun, s.tip_theme_light()),
                };
                if ui_icons::icon_button(ui, theme_icon, 24.0, p.icon_fg, None, true)
                    .on_hover_text(theme_tip)
                    .clicked()
                {
                    self.config.theme = match self.config.theme {
                        Theme::Light => Theme::Dark,
                        Theme::Dark => Theme::Light,
                    };
                    self.config_dirty = true;
                }

                let folder_active = self.show_options_panel.then_some(p.icon_active_bg);
                if ui_icons::icon_button(
                    ui,
                    Icon::Folder,
                    24.0,
                    if self.show_options_panel {
                        p.ctx_value
                    } else {
                        p.icon_fg
                    },
                    folder_active,
                    true,
                )
                .on_hover_text(s.tip_folder(&self.config.working_dir))
                .clicked()
                {
                    self.show_options_panel = !self.show_options_panel;
                }
            });
        });

        ui.add_space(4.0);

        // Fila 2: Slider CTX global + búsqueda + categoría + orden (sin solapes en 780px)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

            let mut preset_idx = nearest_preset_index(self.config.global_context_tokens);
            let selected_tokens = CONTEXT_PRESETS[preset_idx];
            egui::Frame::new()
                .fill(p.ctx_bg)
                .stroke(Stroke::new(1.0_f32, p.ctx_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(7, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            RichText::new("CTX")
                                .size(9.8)
                                .monospace()
                                .strong()
                                .color(p.ctx_label),
                        )
                        .on_hover_text(s.tip_ctx_label());

                        ui.spacing_mut().slider_width = 104.0;
                        let slider = egui::Slider::new(&mut preset_idx, 0..=(CONTEXT_PRESETS.len() - 1))
                            .show_value(false)
                            .trailing_fill(true);
                        if ui.add(slider).on_hover_text(s.tip_ctx_slider()).changed() {
                            let next = CONTEXT_PRESETS[preset_idx];
                            self.config.global_context_tokens = next;
                            self.config_dirty = true;
                            self.feedback = Some((
                                s.global_ctx_changed(&format_tokens(next), next),
                                false,
                            ));
                        }

                        ui.add_sized(
                            [34.0, 16.0],
                            egui::Label::new(
                                RichText::new(format_tokens(selected_tokens))
                                    .size(10.8)
                                    .monospace()
                                    .strong()
                                    .color(p.ctx_value),
                            ),
                        )
                        .on_hover_text(format!("{selected_tokens} tokens"));
                    });
                });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                // Buscador con botón limpiar
                egui::Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.surface_subtle_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui_icons::inline_icon(ui, Icon::Search, 11.5, p.text_secondary, 1.5);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .frame(false)
                                    .hint_text(s.search_hint())
                                    .desired_width(126.0),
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
                                )
                                .clicked()
                            {
                                self.search.clear();
                            }
                        });
                    });

                // Combo de ordenación
                let prev_sort = self.config.sort_mode;
                egui::ComboBox::from_id_salt("sort_combo")
                    .selected_text(
                        RichText::new(sort_mode_label(self.config.sort_mode, &s))
                            .size(10.6)
                            .color(p.pill_idle_fg),
                    )
                    .width(74.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.config.sort_mode, SortMode::Catalog, s.sort_catalog());
                        ui.selectable_value(&mut self.config.sort_mode, SortMode::InstalledFirst, s.sort_installed());
                        ui.selectable_value(&mut self.config.sort_mode, SortMode::OutdatedFirst, s.sort_outdated());
                        ui.selectable_value(&mut self.config.sort_mode, SortMode::NameAsc, s.sort_name());
                    })
                    .response
                    .on_hover_text(s.tip_sort());
                if self.config.sort_mode != prev_sort {
                    self.config_dirty = true;
                }

                // Combo de categoría
                let prev_cat = self.config.last_category_filter;
                egui::ComboBox::from_id_salt("category_combo")
                    .selected_text(
                        RichText::new(category_filter_label(self.config.last_category_filter, &s))
                            .size(10.6)
                            .color(p.pill_idle_fg),
                    )
                    .width(86.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.config.last_category_filter, CategoryFilter::All, s.category_all());
                        ui.selectable_value(&mut self.config.last_category_filter, CategoryFilter::CodingCli, "Coding CLI");
                        ui.selectable_value(&mut self.config.last_category_filter, CategoryFilter::PersonalGateway, "Personal");
                        ui.selectable_value(&mut self.config.last_category_filter, CategoryFilter::Autonomous, s.category_autonomous());
                    });
                if self.config.last_category_filter != prev_cat {
                    self.config_dirty = true;
                }
            });
        });

        if self.show_options_panel {
            ui.add_space(5.0);
            ui.separator();
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icons::inline_icon(ui, Icon::Folder, 12.0, p.text_secondary, 1.4);

                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.config.working_dir)
                        .desired_width((ui.available_width() - 200.0).max(150.0))
                        .hint_text(s.cwd_hint()),
                );
                if resp.changed() {
                    self.config_dirty = true;
                }

                if ui
                    .small_button(s.browse())
                    .on_hover_text(s.tip_browse())
                    .clicked()
                {
                    self.pick_working_dir();
                }

                if ui
                    .small_button("agents.json")
                    .on_hover_text(s.tip_agents_json())
                    .clicked()
                {
                    self.open_custom_agents_file();
                }
            });

            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

                #[cfg(windows)]
                {
                    ui.label(RichText::new(s.launch_in()).size(10.5).color(p.text_secondary));
                    if filter_pill(
                        ui,
                        LaunchShell::PowerShell.label(),
                        self.config.launch_shell == LaunchShell::PowerShell,
                        p.accent_blue,
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_pwsh())
                    .clicked()
                    {
                        self.config.launch_shell = LaunchShell::PowerShell;
                        self.config_dirty = true;
                    }
                    if filter_pill(
                        ui,
                        LaunchShell::Cmd.label(),
                        self.config.launch_shell == LaunchShell::Cmd,
                        p.accent_blue,
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_cmd())
                    .clicked()
                    {
                        self.config.launch_shell = LaunchShell::Cmd;
                        self.config_dirty = true;
                    }
                    ui.separator();
                }

                ui.label(RichText::new(s.layout_label()).size(10.5).color(p.text_secondary))
                    .on_hover_text(s.tip_layout());
                for (mode, label) in [
                    (LayoutMode::Auto, s.layout_auto()),
                    (LayoutMode::OneColumn, s.layout_one()),
                    (LayoutMode::TwoColumns, s.layout_two()),
                ] {
                    if filter_pill(
                        ui,
                        label,
                        self.config.layout_mode == mode,
                        p.active_neutral_bg,
                        p.active_neutral_fg,
                        p,
                    )
                    .clicked()
                    {
                        self.config.layout_mode = mode;
                        self.config_dirty = true;
                    }
                }

                ui.separator();

                let mut sync_ctx = self.config.sync_context;
                if ui
                    .checkbox(&mut sync_ctx, RichText::new(s.sync_ctx_label()).size(10.5))
                    .on_hover_text(s.tip_sync_ctx())
                    .changed()
                {
                    self.config.sync_context = sync_ctx;
                    self.config_dirty = true;
                }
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
        let spec_desc = self.catalog[idx].localized_description(self.lang).to_string();
        let spec_ctx_note = self.catalog[idx].localized_context_note(self.lang).to_string();
        let spec_icon = self.catalog[idx].icon.clone();
        let spec_repo_url = self.catalog[idx].repo_url.clone();
        let spec_web_url = self.catalog[idx]
            .website_url
            .clone()
            .unwrap_or_else(|| spec_repo_url.clone());
        let install_cmd = self.catalog[idx].install_cmd().to_string();
        let update_cmd = self.catalog[idx].update_cmd().to_string();
        let uninstall_cmd = self.catalog[idx].uninstall_cmd().to_string();

        let (installed, version, exe_path_str, detected_exe) = match self.statuses.get(&spec_id) {
            Some(st) => (
                st.installed,
                st.version.clone(),
                st.executable.as_ref().map(|path| path.to_string_lossy().into_owned()),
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
            self.config.launch_shell,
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
        } else if installed {
            p.card_installed_bg
        } else {
            p.card_bg
        };

        let pad_x: i8 = 9;
        let pad_y: i8 = 5;
        let inner_w = (card_w - (pad_x as f32 * 2.0) - 2.0).max(200.0);
        let logo_size = 24.0_f32;

        let mut open_url: Option<String> = None;
        let mut copy_text: Option<String> = None;
        let mut trigger: Option<AgentAction> = None;
        let mut ask_uninstall = false;

        ui.allocate_ui_with_layout(
            Vec2::new(card_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(bg_color)
                    .stroke(Stroke::new(1.0_f32, border_color))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(pad_x, pad_y))
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            let texture_id = self
                                .logos
                                .get(ctx, &spec_id, spec_icon.as_deref())
                                .map(|t| t.id());
                            egui::Frame::new()
                                .fill(p.logo_bg)
                                .stroke(Stroke::new(1.0_f32, p.logo_border))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(1))
                                .show(ui, |ui| {
                                    if let Some(tid) = texture_id {
                                        ui.add(
                                            egui::Image::new((tid, Vec2::splat(logo_size)))
                                                .corner_radius(CornerRadius::same(5)),
                                        );
                                    } else {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(logo_size),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            spec_name
                                                .chars()
                                                .next()
                                                .unwrap_or('?')
                                                .to_ascii_uppercase(),
                                            FontId::proportional(13.0),
                                            p.text_primary,
                                        );
                                    }
                                });

                            let dot_color = if is_outdated {
                                p.accent_orange
                            } else if installed {
                                p.accent_green_dot
                            } else {
                                p.dot_missing
                            };
                            let dot_tip = if is_outdated {
                                s.dot_outdated()
                            } else if installed {
                                s.dot_installed()
                            } else {
                                s.dot_missing()
                            };
                            let (dot_rect, dot_resp) =
                                ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 3.1, dot_color);
                            dot_resp.on_hover_text(dot_tip);

                            ui.label(
                                RichText::new(&spec_name)
                                    .size(13.0)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .on_hover_text(format!(
                                "{} · {}\n{}",
                                s.category_label(spec_cat),
                                spec_desc,
                                spec_ctx_note
                            ));

                            if installed {
                                let ver_short = version
                                    .as_deref()
                                    .map(|v| v.chars().take(18).collect::<String>())
                                    .unwrap_or_else(|| "ok".to_string());
                                let ver_resp = ui.label(
                                    RichText::new(ver_short)
                                        .size(9.8)
                                        .monospace()
                                        .color(p.text_secondary),
                                );
                                if let Some(ref path) = exe_path_str {
                                    ver_resp.on_hover_text(path);
                                }

                                match &update_state {
                                    Some(UpdateState::Outdated { latest }) => {
                                        egui::Frame::new()
                                            .fill(p.outdated_pill_bg)
                                            .stroke(Stroke::new(1.0_f32, p.outdated_pill_border))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(4, 0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    ui_icons::inline_icon(
                                                        ui,
                                                        Icon::Update,
                                                        8.5,
                                                        p.outdated_pill_fg,
                                                        1.5,
                                                    );
                                                    ui.label(
                                                        RichText::new(latest)
                                                            .size(9.2)
                                                            .monospace()
                                                            .strong()
                                                            .color(p.outdated_pill_fg),
                                                    );
                                                });
                                            });
                                    }
                                    Some(UpdateState::UpToDate { latest }) => {
                                        ui_icons::inline_icon(
                                            ui,
                                            Icon::Check,
                                            10.5,
                                            p.accent_green_dot,
                                            1.7,
                                        )
                                        .on_hover_text(s.up_to_date(latest));
                                    }
                                    Some(UpdateState::Error(err)) => {
                                        ui.label(
                                            RichText::new("!")
                                                .size(10.5)
                                                .strong()
                                                .color(p.accent_orange),
                                        )
                                        .on_hover_text(s.update_error(err));
                                    }
                                    Some(UpdateState::Checking) => {
                                        ui.add(egui::Spinner::new().size(10.0));
                                    }
                                    _ => {}
                                }
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                let launch_resp = ui_icons::filled_icon_button(
                                    ui,
                                    Icon::Play,
                                    24.0,
                                    if installed { p.accent_green } else { p.disabled_bg },
                                    if installed { Color32::WHITE } else { p.disabled_fg },
                                    if installed {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, p.disabled_border)
                                    },
                                    installed,
                                )
                                .on_hover_text(if installed {
                                    s.tip_launch(&format_tokens(global_ctx), &launch_preview, &spec_ctx_note)
                                } else {
                                    s.tip_launch_disabled().to_string()
                                });
                                if installed && launch_resp.clicked() {
                                    trigger = Some(AgentAction::Launch);
                                }

                                let (update_fill, update_fg, update_stroke, update_tip) =
                                    if !installed {
                                        (
                                            p.disabled_bg,
                                            p.disabled_fg,
                                            Stroke::new(1.0_f32, p.disabled_border),
                                            s.tip_update_disabled().to_string(),
                                        )
                                    } else if let Some(UpdateState::Outdated { latest }) =
                                        &update_state
                                    {
                                        (
                                            p.accent_orange,
                                            Color32::WHITE,
                                            Stroke::NONE,
                                            s.tip_update_available(latest, &update_cmd),
                                        )
                                    } else {
                                        (
                                            p.update_idle_bg,
                                            p.update_idle_fg,
                                            Stroke::new(1.0_f32, p.update_idle_border),
                                            s.tip_update(&update_cmd),
                                        )
                                    };
                                let update_resp = ui_icons::filled_icon_button(
                                    ui,
                                    Icon::Update,
                                    24.0,
                                    update_fill,
                                    update_fg,
                                    update_stroke,
                                    installed,
                                )
                                .on_hover_text(update_tip);
                                if installed && update_resp.clicked() {
                                    trigger = Some(AgentAction::Update);
                                }

                                let install_resp = ui_icons::filled_icon_button(
                                    ui,
                                    Icon::Download,
                                    24.0,
                                    if !installed { p.accent_blue } else { p.disabled_bg },
                                    if !installed { Color32::WHITE } else { p.disabled_fg },
                                    if !installed {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, p.disabled_border)
                                    },
                                    !installed,
                                )
                                .on_hover_text(if !installed {
                                    s.tip_install(&install_cmd)
                                } else {
                                    s.tip_already_installed().to_string()
                                });
                                if !installed && install_resp.clicked() {
                                    trigger = Some(AgentAction::Install);
                                }

                                ui.add_space(2.0);

                                if installed && !uninstall_cmd.trim().is_empty() {
                                    if ui_icons::icon_button(
                                        ui,
                                        Icon::Trash,
                                        21.0,
                                        p.accent_red,
                                        None,
                                        true,
                                    )
                                    .on_hover_text(s.tip_uninstall(&uninstall_cmd))
                                    .clicked()
                                    {
                                        ask_uninstall = true;
                                    }
                                }

                                let is_expanded = self.expanded_advanced.contains(&spec_id);
                                let args_bg = is_expanded.then_some(p.icon_active_bg);
                                if ui_icons::icon_button(
                                    ui,
                                    Icon::Sliders,
                                    21.0,
                                    if is_expanded { p.ctx_value } else { p.icon_fg },
                                    args_bg,
                                    true,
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

                                if ui_icons::icon_button(ui, Icon::Code, 21.0, p.icon_fg, None, true)
                                    .on_hover_text(format!("GitHub · {spec_repo_url}"))
                                    .clicked()
                                {
                                    open_url = Some(spec_repo_url.clone());
                                }

                                if ui_icons::icon_button(ui, Icon::Globe, 21.0, p.icon_fg, None, true)
                                    .on_hover_text(s.tip_web(&spec_web_url))
                                    .clicked()
                                {
                                    open_url = Some(spec_web_url.clone());
                                }
                            });
                        });

                        if self.expanded_advanced.contains(&spec_id) {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let mut extra = extra_args_str.clone();
                                let edit_w = (inner_w - 52.0).max(100.0);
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

                                let cmd_to_copy = if installed {
                                    launch_preview.clone()
                                } else {
                                    install_cmd.clone()
                                };
                                if ui_icons::icon_button(ui, Icon::Copy, 20.0, p.icon_fg, None, true)
                                    .on_hover_text(format!("{}\n{cmd_to_copy}", s.tip_copy_cmd()))
                                    .clicked()
                                {
                                    copy_text = Some(cmd_to_copy);
                                }

                                if !extra_args_str.is_empty()
                                    && ui_icons::icon_button(ui, Icon::Close, 20.0, p.text_muted, None, true)
                                        .on_hover_text(s.tip_reset_args())
                                        .clicked()
                                {
                                    self.config.set_extra_args(&spec_id, String::new());
                                    self.config_dirty = true;
                                }
                            });
                        }
                    });
            },
        );

        if let Some(url) = open_url {
            self.open_target(&url);
        }
        if let Some(text) = copy_text {
            ctx.copy_text(text.clone());
            self.feedback = Some((s.copied_cmd(&text), false));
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
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(16)),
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
}

impl eframe::App for AgentHubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        self.poll_pending_actions(ctx);
        self.poll_scan(ctx);
        self.track_window_size(ctx);

        let p = Palette::for_theme(self.config.theme);
        let s = Strings::new(self.lang);

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(p.top_bg)
                    .stroke(Stroke::new(1.0_f32, p.bar_border))
                    .inner_margin(Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui, &p);
            });

        let mut open_self_release = false;
        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::new()
                    .fill(p.bottom_bg)
                    .stroke(Stroke::new(1.0_f32, p.bar_border))
                    .inner_margin(Margin::symmetric(14, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err)) = &self.feedback {
                        let color = if *is_err {
                            p.accent_red
                        } else {
                            p.text_secondary
                        };
                        ui.add(
                            egui::Label::new(RichText::new(msg).size(10.8).color(color)).truncate(),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let short_cwd = Path::new(&self.config.working_dir)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .filter(|n| !n.is_empty())
                            .unwrap_or_else(|| self.config.working_dir.clone());
                        ui.label(
                            RichText::new(short_cwd)
                                .size(10.5)
                                .monospace()
                                .color(p.text_muted),
                        )
                        .on_hover_text(&self.config.working_dir);
                        ui_icons::inline_icon(ui, Icon::Folder, 11.0, p.text_muted, 1.3);

                        if let Some(latest) = self.self_update_latest.clone() {
                            ui.add_space(6.0);
                            if filter_pill(
                                ui,
                                &s.self_update_available(&latest),
                                true,
                                p.accent_blue,
                                Color32::WHITE,
                                &p,
                            )
                            .on_hover_text(s.tip_self_update(&latest))
                            .clicked()
                            {
                                open_self_release = true;
                            }
                        }
                    });
                });
            });
        if open_self_release {
            self.open_target(SELF_RELEASES_URL);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                let visible = self.visible_indices();
                let avail_w = ui.available_width();
                let scrollbar_gutter = 14.0_f32;
                let gap = 6.0_f32;
                let use_two_cols = match self.config.layout_mode {
                    LayoutMode::OneColumn => false,
                    LayoutMode::TwoColumns => true,
                    LayoutMode::Auto => avail_w >= TWO_COL_MIN_WIDTH,
                };
                let usable_w = (avail_w - scrollbar_gutter).max(320.0);
                let card_w = if use_two_cols {
                    ((usable_w - gap) * 0.5).max(300.0)
                } else {
                    usable_w
                };

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(s.empty_filter())
                                        .size(12.5)
                                        .color(p.text_secondary),
                                );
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
        self.persist_if_dirty();
    }
}

fn filter_pill(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    active_bg: Color32,
    active_fg: Color32,
    p: &Palette,
) -> egui::Response {
    let font = FontId::proportional(10.8);
    let fg = if active { active_fg } else { p.pill_idle_fg };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let size = Vec2::new(galley.size().x + 12.0, 21.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let bg = if active {
        active_bg
    } else if resp.hovered() {
        p.pill_idle_hover
    } else {
        p.pill_idle_bg
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, p.pill_idle_border)
    };
    ui.painter()
        .rect(rect, CornerRadius::same(11), bg, stroke, egui::StrokeKind::Inside);
    let pos = egui::Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, fg);
    resp
}
