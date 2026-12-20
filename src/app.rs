use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, format_tokens, load_catalog, nearest_preset_index,
};
use crate::config::{AppConfig, LaunchShell, Theme};
use crate::context_sync::sync_agent_context;
use crate::detector::{AgentStatus, scan_catalog};
use crate::i18n::{ActionKey, Language, Strings};
use crate::icons::LogoCache;
use crate::runner::{AgentAction, run_action};
use crate::ui_icons::{self, Icon};
use crate::updater::{UpdateState, check_update};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Vec2,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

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
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusFilter {
    All,
    Installed,
    Outdated,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CategoryFilter {
    All,
    CodingCli,
    PersonalGateway,
    Autonomous,
}

impl CategoryFilter {
    fn label(self, s: &Strings) -> &'static str {
        match self {
            Self::All => s.category_all(),
            Self::CodingCli => s.category_coding(),
            Self::PersonalGateway => s.category_personal(),
            Self::Autonomous => s.category_autonomous(),
        }
    }

    fn matches(self, cat: AgentCategory) -> bool {
        match self {
            Self::All => true,
            Self::CodingCli => cat == AgentCategory::CodingCli,
            Self::PersonalGateway => cat == AgentCategory::PersonalGateway,
            Self::Autonomous => cat == AgentCategory::Autonomous,
        }
    }
}

fn action_key(action: AgentAction) -> ActionKey {
    match action {
        AgentAction::Install => ActionKey::Install,
        AgentAction::Update => ActionKey::Update,
        AgentAction::Uninstall => ActionKey::Uninstall,
        AgentAction::Launch => ActionKey::Launch,
    }
}

struct PendingAction {
    agent_name: String,
    action: AgentAction,
    marker: PathBuf,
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
    status_filter: StatusFilter,
    category_filter: CategoryFilter,
    show_cwd_editor: bool,
    expanded_advanced: HashSet<String>,
    pending_actions: Vec<PendingAction>,
    scan_rx: Option<Receiver<Vec<AgentStatus>>>,
    update_rx: Option<Receiver<(String, UpdateState)>>,
    pending_update_checks: usize,
    scanning: bool,
    config_dirty: bool,
    feedback: Option<(String, bool)>,
}

impl AgentHubApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (catalog, catalog_warn) = load_catalog();
        let config = AppConfig::load();
        let lang = config.language.unwrap_or_else(Language::detect_system);
        let s = Strings::new(lang);
        let initial_feedback = if let Some(warn) = catalog_warn {
            Some((warn, true))
        } else {
            Some((s.scanning().to_string(), false))
        };
        let mut app = Self {
            catalog,
            statuses: HashMap::new(),
            updates: HashMap::new(),
            logos: LogoCache::default(),
            config,
            lang,
            applied_theme: None,
            search: String::new(),
            status_filter: StatusFilter::All,
            category_filter: CategoryFilter::All,
            show_cwd_editor: false,
            expanded_advanced: HashSet::new(),
            pending_actions: Vec::new(),
            scan_rx: None,
            update_rx: None,
            pending_update_checks: 0,
            scanning: false,
            config_dirty: false,
            feedback: initial_feedback,
        };
        app.start_scan();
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
        visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(7.0, 3.0);
        style.spacing.interact_size.y = 18.0;
        style.spacing.slider_width = 116.0;
        ctx.set_style(style);
    }

    fn reload_and_scan(&mut self) {
        let (catalog, warn) = load_catalog();
        self.catalog = catalog;
        if let Some(w) = warn {
            self.feedback = Some((w, true));
        }
        self.start_scan();
    }

    fn start_scan(&mut self) {
        if self.scanning {
            return;
        }
        self.updates.clear();
        self.update_rx = None;
        self.pending_update_checks = 0;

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
                let state = check_update(&spec_clone, local_version.as_deref());
                let _ = tx_clone.send((spec_clone.id, state));
            });
        }

        if count > 0 {
            self.update_rx = Some(rx);
            self.pending_update_checks = count;
        }
    }

    fn poll_pending_actions(&mut self, ctx: &egui::Context) {
        if self.pending_actions.is_empty() {
            return;
        }
        let s = Strings::new(self.lang);
        let mut finished_msg: Option<String> = None;
        self.pending_actions.retain(|pending| {
            if pending.marker.exists() {
                let _ = fs::remove_file(&pending.marker);
                finished_msg = Some(s.action_completed(
                    s.action_label(action_key(pending.action)),
                    &pending.agent_name,
                ));
                false
            } else {
                true
            }
        });
        if let Some(msg) = finished_msg {
            self.feedback = Some((msg, false));
            self.start_scan();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(450));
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
                        ctx.request_repaint_after(std::time::Duration::from_millis(120));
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
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
    }

    fn persist_if_dirty(&mut self) {
        if !self.config_dirty {
            return;
        }
        self.config_dirty = false;
        if let Err(err) = self.config.save() {
            self.feedback = Some((err, true));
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
            let template = "[\n  {\n    \"id\": \"ejemplo-agente\",\n    \"name\": \"Ejemplo\",\n    \"description\": \"Custom agent\",\n    \"category\": \"CodingCli\",\n    \"binaries\": [\"ejemplo\"],\n    \"repo_url\": \"https://github.com/user/repo\",\n    \"install_win\": \"npm install -g ejemplo\",\n    \"update_win\": \"npm install -g ejemplo@latest\",\n    \"install_unix\": \"npm install -g ejemplo\",\n    \"update_unix\": \"npm install -g ejemplo@latest\",\n    \"launch_cmd\": \"ejemplo\"\n  }\n]\n";
            if let Err(err) = fs::write(&path, template) {
                self.feedback = Some((err.to_string(), true));
                return;
            }
        }
        let _ = open::that(&path);
        self.feedback = Some((s.editing_agents_json(&path.display().to_string()), false));
    }

    fn trigger_action(&mut self, spec: &AgentSpec, action: AgentAction) {
        let s = Strings::new(self.lang);
        let context_tokens = self.config.global_context_tokens;
        let extra_args = self.config.extra_args_for(&spec.id).to_string();
        let detected_exe = self
            .statuses
            .get(&spec.id)
            .and_then(|st| st.executable.as_deref());

        let mut synced_note = String::new();
        if action == AgentAction::Launch {
            match sync_agent_context(&spec.id, context_tokens) {
                Ok(Some(file)) => {
                    synced_note = s.synced_note(&format_tokens(context_tokens), &file);
                }
                Ok(None) => {}
                Err(err) => {
                    self.feedback = Some((err, true));
                    return;
                }
            }
        }

        match run_action(
            spec,
            action,
            context_tokens,
            &extra_args,
            &self.config.working_dir,
            detected_exe,
            self.config.launch_shell,
        ) {
            Ok(outcome) => {
                if let Some(marker) = outcome.done_marker {
                    self.pending_actions.push(PendingAction {
                        agent_name: spec.name.clone(),
                        action,
                        marker,
                    });
                }
                self.feedback = Some((format!("{}{synced_note}", outcome.message), false));
            }
            Err(err) => self.feedback = Some((err, true)),
        }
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

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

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
                self.status_filter == StatusFilter::All,
                p.active_neutral_bg,
                p.active_neutral_fg,
                p,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::All;
            }
            if filter_pill(
                ui,
                &s.filter_installed(installed_count),
                self.status_filter == StatusFilter::Installed,
                Color32::from_rgb(22, 163, 74),
                Color32::WHITE,
                p,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::Installed;
            }
            if outdated_count > 0 || self.status_filter == StatusFilter::Outdated {
                if filter_pill(
                    ui,
                    &s.filter_updates(outdated_count),
                    self.status_filter == StatusFilter::Outdated,
                    Color32::from_rgb(234, 88, 12),
                    Color32::WHITE,
                    p,
                )
                .on_hover_text(s.tip_filter_updates())
                .clicked()
                {
                    self.status_filter = StatusFilter::Outdated;
                }
            }
            if filter_pill(
                ui,
                &s.filter_missing(missing_count),
                self.status_filter == StatusFilter::Missing,
                Color32::from_rgb(71, 85, 105),
                Color32::WHITE,
                p,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::Missing;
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
                    self.reload_and_scan();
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

                let folder_active = self.show_cwd_editor.then_some(p.icon_active_bg);
                if ui_icons::icon_button(
                    ui,
                    Icon::Folder,
                    24.0,
                    if self.show_cwd_editor {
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
                    self.show_cwd_editor = !self.show_cwd_editor;
                }

                egui::ComboBox::from_id_salt("category_combo")
                    .selected_text(
                        RichText::new(self.category_filter.label(&s))
                            .size(10.8)
                            .color(p.pill_idle_fg),
                    )
                    .width(72.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.category_filter,
                            CategoryFilter::All,
                            s.category_all(),
                        );
                        ui.selectable_value(
                            &mut self.category_filter,
                            CategoryFilter::CodingCli,
                            "Coding CLI",
                        );
                        ui.selectable_value(
                            &mut self.category_filter,
                            CategoryFilter::PersonalGateway,
                            "Personal",
                        );
                        ui.selectable_value(
                            &mut self.category_filter,
                            CategoryFilter::Autonomous,
                            s.category_autonomous(),
                        );
                    });

                egui::Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.surface_subtle_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui_icons::inline_icon(ui, Icon::Search, 11.5, p.text_secondary, 1.5);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .frame(false)
                                    .hint_text(s.search_hint())
                                    .desired_width(88.0),
                            );
                        });
                    });

                ui.separator();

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

                            ui.spacing_mut().slider_width = 96.0;
                            let slider =
                                egui::Slider::new(&mut preset_idx, 0..=(CONTEXT_PRESETS.len() - 1))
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
            });
        });

        if self.show_cwd_editor {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icons::inline_icon(ui, Icon::Folder, 12.0, p.text_secondary, 1.4);

                let reserved = if cfg!(windows) { 360.0 } else { 250.0 };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.config.working_dir)
                        .desired_width((ui.available_width() - reserved).max(150.0))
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

                #[cfg(windows)]
                {
                    ui.separator();
                    ui.label(
                        RichText::new(s.launch_in())
                            .size(10.5)
                            .color(p.text_secondary),
                    );
                    if filter_pill(
                        ui,
                        LaunchShell::PowerShell.label(),
                        self.config.launch_shell == LaunchShell::PowerShell,
                        Color32::from_rgb(37, 99, 235),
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
                        Color32::from_rgb(37, 99, 235),
                        Color32::WHITE,
                        p,
                    )
                    .on_hover_text(s.tip_cmd())
                    .clicked()
                    {
                        self.config.launch_shell = LaunchShell::Cmd;
                        self.config_dirty = true;
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("agents.json")
                        .on_hover_text(s.tip_agents_json())
                        .clicked()
                    {
                        self.open_custom_agents_file();
                    }

                    ui.separator();

                    for lang in [Language::En, Language::Es] {
                        if filter_pill(
                            ui,
                            lang.code(),
                            self.lang == lang,
                            p.active_neutral_bg,
                            p.active_neutral_fg,
                            p,
                        )
                        .on_hover_text(format!("{} · {}", lang.label(), s.tip_lang()))
                        .clicked()
                        {
                            self.lang = lang;
                            self.config.language = Some(lang);
                            self.config_dirty = true;
                        }
                    }
                });
            });
        }
    }

    fn render_agent_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        spec: &AgentSpec,
        card_w: f32,
        p: &Palette,
    ) {
        let s = Strings::new(self.lang);
        let status = self.statuses.get(&spec.id).cloned();
        let installed = status.as_ref().is_some_and(|st| st.installed);
        let version = status.as_ref().and_then(|st| st.version.clone());
        let exe_path = status
            .as_ref()
            .and_then(|st| st.executable.as_ref())
            .map(|path| path.to_string_lossy().into_owned());
        let update_state = self.updates.get(&spec.id).cloned();
        let is_outdated = matches!(update_state, Some(UpdateState::Outdated { .. }));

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
        let global_ctx = self.config.global_context_tokens;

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

                            let texture_id = self.logos.get(ctx, &spec.id).map(|t| t.id());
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
                                            spec.name
                                                .chars()
                                                .next()
                                                .unwrap_or('?')
                                                .to_ascii_uppercase(),
                                            FontId::proportional(13.0),
                                            Color32::from_rgb(51, 65, 85),
                                        );
                                    }
                                });

                            let dot_color = if is_outdated {
                                Color32::from_rgb(234, 88, 12)
                            } else if installed {
                                Color32::from_rgb(34, 197, 94)
                            } else {
                                Color32::from_rgb(120, 134, 154)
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
                                RichText::new(&spec.name)
                                    .size(13.0)
                                    .strong()
                                    .color(p.text_primary),
                            )
                            .on_hover_text(format!(
                                "{} · {}\n{}",
                                s.category_label(spec.category),
                                spec.description,
                                spec.context_note
                            ));

                            if installed {
                                let ver_short = version
                                    .as_deref()
                                    .map(|v| v.chars().take(24).collect::<String>())
                                    .unwrap_or_else(|| "ok".to_string());
                                let ver_resp = ui.label(
                                    RichText::new(ver_short)
                                        .size(9.8)
                                        .monospace()
                                        .color(p.text_secondary),
                                );
                                if let Some(ref path) = exe_path {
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
                                            Color32::from_rgb(34, 197, 94),
                                            1.7,
                                        )
                                        .on_hover_text(s.up_to_date(latest));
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
                                    if installed {
                                        Color32::from_rgb(22, 163, 74)
                                    } else {
                                        p.disabled_bg
                                    },
                                    if installed {
                                        Color32::WHITE
                                    } else {
                                        p.disabled_fg
                                    },
                                    if installed {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, p.disabled_border)
                                    },
                                    installed,
                                )
                                .on_hover_text(if installed {
                                    s.tip_launch(
                                        &format_tokens(global_ctx),
                                        &spec.launch_cmd,
                                        &spec.context_note,
                                    )
                                } else {
                                    s.tip_launch_disabled().to_string()
                                });
                                if installed && launch_resp.clicked() {
                                    self.trigger_action(spec, AgentAction::Launch);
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
                                            Color32::from_rgb(234, 88, 12),
                                            Color32::WHITE,
                                            Stroke::NONE,
                                            s.tip_update_available(latest, spec.update_cmd()),
                                        )
                                    } else {
                                        (
                                            p.update_idle_bg,
                                            p.update_idle_fg,
                                            Stroke::new(1.0_f32, p.update_idle_border),
                                            s.tip_update(spec.update_cmd()),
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
                                    self.trigger_action(spec, AgentAction::Update);
                                }

                                let install_resp = ui_icons::filled_icon_button(
                                    ui,
                                    Icon::Download,
                                    24.0,
                                    if !installed {
                                        Color32::from_rgb(37, 99, 235)
                                    } else {
                                        p.disabled_bg
                                    },
                                    if !installed {
                                        Color32::WHITE
                                    } else {
                                        p.disabled_fg
                                    },
                                    if !installed {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, p.disabled_border)
                                    },
                                    !installed,
                                )
                                .on_hover_text(if !installed {
                                    s.tip_install(spec.install_cmd())
                                } else {
                                    s.tip_already_installed().to_string()
                                });
                                if !installed && install_resp.clicked() {
                                    self.trigger_action(spec, AgentAction::Install);
                                }

                                ui.add_space(3.0);

                                if installed && !spec.uninstall_cmd().trim().is_empty() {
                                    if ui_icons::icon_button(
                                        ui,
                                        Icon::Trash,
                                        21.0,
                                        Color32::from_rgb(239, 68, 68),
                                        None,
                                        true,
                                    )
                                    .on_hover_text(s.tip_uninstall(spec.uninstall_cmd()))
                                    .clicked()
                                    {
                                        let confirm = rfd::MessageDialog::new()
                                            .set_level(rfd::MessageLevel::Warning)
                                            .set_title(s.confirm_uninstall_title())
                                            .set_description(s.confirm_uninstall_body(&spec.name))
                                            .set_buttons(rfd::MessageButtons::YesNo)
                                            .show();
                                        if confirm == rfd::MessageDialogResult::Yes {
                                            self.trigger_action(spec, AgentAction::Uninstall);
                                        }
                                    }
                                }

                                let is_expanded = self.expanded_advanced.contains(&spec.id);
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
                                        self.expanded_advanced.remove(&spec.id);
                                    } else {
                                        self.expanded_advanced.insert(spec.id.clone());
                                    }
                                }

                                if ui_icons::icon_button(
                                    ui,
                                    Icon::Code,
                                    21.0,
                                    p.icon_fg,
                                    None,
                                    true,
                                )
                                .on_hover_text(format!("GitHub · {}", spec.repo_url))
                                .clicked()
                                {
                                    let _ = open::that(&spec.repo_url);
                                }

                                let url = spec.website_url.as_deref().unwrap_or(&spec.repo_url);
                                if ui_icons::icon_button(
                                    ui,
                                    Icon::Globe,
                                    21.0,
                                    p.icon_fg,
                                    None,
                                    true,
                                )
                                .on_hover_text(s.tip_web(url))
                                .clicked()
                                {
                                    let _ = open::that(url);
                                }
                            });
                        });

                        if self.expanded_advanced.contains(&spec.id) {
                            ui.add_space(4.0);
                            let mut extra = self.config.extra_args_for(&spec.id).to_string();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut extra)
                                        .desired_width(inner_w)
                                        .hint_text(s.extra_args_hint()),
                                )
                                .changed()
                            {
                                self.config.set_extra_args(&spec.id, extra);
                                self.config_dirty = true;
                            }
                        }
                    });
            },
        );
    }
}

impl eframe::App for AgentHubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.poll_pending_actions(ctx);
        self.poll_scan(ctx);

        let p = Palette::for_theme(self.config.theme);
        let s = Strings::new(self.lang);

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(p.top_bg)
                    .stroke(Stroke::new(1.0_f32, p.bar_border))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui, &p);
            });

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
                            Color32::from_rgb(239, 68, 68)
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
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                let query = self.search.trim().to_ascii_lowercase();
                let visible: Vec<AgentSpec> = self
                    .catalog
                    .iter()
                    .filter(|spec| {
                        if !self.category_filter.matches(spec.category) {
                            return false;
                        }
                        let installed = self
                            .statuses
                            .get(&spec.id)
                            .is_some_and(|st| st.installed);
                        let outdated = matches!(
                            self.updates.get(&spec.id),
                            Some(UpdateState::Outdated { .. })
                        );
                        match self.status_filter {
                            StatusFilter::All => {}
                            StatusFilter::Installed if !installed => return false,
                            StatusFilter::Outdated if !outdated => return false,
                            StatusFilter::Missing if installed => return false,
                            _ => {}
                        }
                        if query.is_empty() {
                            return true;
                        }
                        spec.name.to_ascii_lowercase().contains(&query)
                            || spec.id.to_ascii_lowercase().contains(&query)
                            || spec.description.to_ascii_lowercase().contains(&query)
                    })
                    .cloned()
                    .collect();

                let avail_w = ui.available_width();
                let scrollbar_gutter = 14.0_f32;
                let gap = 5.0_f32;
                let card_w = (avail_w - scrollbar_gutter).max(320.0);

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

                        for spec in &visible {
                            self.render_agent_card(ui, ctx, spec, card_w, &p);
                            ui.add_space(gap);
                        }
                    });
            });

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
    let fg = if active {
        active_fg
    } else {
        p.pill_idle_fg
    };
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
