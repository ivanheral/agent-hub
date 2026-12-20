use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, format_tokens, load_catalog, nearest_preset_index,
};
use crate::config::{AppConfig, LaunchShell};
use crate::context_sync::sync_agent_context;
use crate::detector::{AgentStatus, scan_catalog};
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
    fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::CodingCli => "Coding",
            Self::PersonalGateway => "Personal",
            Self::Autonomous => "Autónomo",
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
    styled: bool,
}

impl AgentHubApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (catalog, catalog_warn) = load_catalog();
        let config = AppConfig::load();
        let initial_feedback = if let Some(warn) = catalog_warn {
            Some((warn, true))
        } else {
            Some(("Escaneando agentes instalados...".to_string(), false))
        };
        let mut app = Self {
            catalog,
            statuses: HashMap::new(),
            updates: HashMap::new(),
            logos: LogoCache::default(),
            config,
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
            styled: false,
        };
        app.start_scan();
        app
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.styled {
            return;
        }
        self.styled = true;

        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::from_rgb(236, 239, 244);
        visuals.window_fill = Color32::WHITE;
        visuals.extreme_bg_color = Color32::WHITE;
        visuals.widgets.noninteractive.bg_fill = Color32::WHITE;
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(218, 224, 233));
        visuals.widgets.noninteractive.fg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 59));
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 249);
        visuals.widgets.inactive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(220, 226, 235));
        visuals.widgets.inactive.fg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(51, 65, 85));
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(226, 232, 240);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = Color32::from_rgb(203, 213, 225);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(7.0, 3.0);
        style.spacing.interact_size.y = 18.0;
        style.spacing.slider_width = 96.0;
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
        let mut finished_msg: Option<String> = None;
        self.pending_actions.retain(|pending| {
            if pending.marker.exists() {
                let _ = fs::remove_file(&pending.marker);
                finished_msg = Some(format!(
                    "{} de {} completado · redetectando...",
                    pending.action.label(),
                    pending.agent_name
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
        if self.scanning {
            if let Some(rx) = &self.scan_rx {
                match rx.try_recv() {
                    Ok(results) => {
                        let installed = results.iter().filter(|s| s.installed).count();
                        let total = results.len();
                        self.statuses = results.into_iter().map(|s| (s.id.clone(), s)).collect();
                        self.scanning = false;
                        self.scan_rx = None;
                        self.feedback = Some((
                            if installed > 0 {
                                format!(
                                    "{installed}/{total} instalados · comprobando actualizaciones..."
                                )
                            } else {
                                format!("0/{total} instalados.")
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
                        self.feedback = Some(("Error al escanear los agentes.".to_string(), true));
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
                let installed = self.statuses.values().filter(|s| s.installed).count();
                let outdated = self
                    .updates
                    .values()
                    .filter(|u| matches!(u, UpdateState::Outdated { .. }))
                    .count();
                let total = self.catalog.len();
                let msg = if outdated > 0 {
                    format!(
                        "{installed}/{total} instalados · {outdated} con actualización disponible"
                    )
                } else {
                    format!("{installed}/{total} instalados · todo al día")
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
        let mut dialog = rfd::FileDialog::new();
        let current = Path::new(&self.config.working_dir);
        if current.is_dir() {
            dialog = dialog.set_directory(current);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.config.working_dir = folder.to_string_lossy().into_owned();
            self.config_dirty = true;
            self.feedback = Some((
                format!("Carpeta de trabajo: {}", self.config.working_dir),
                false,
            ));
        }
    }

    fn open_custom_agents_file(&mut self) {
        let Some(path) = AppConfig::custom_agents_path() else {
            return;
        };
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let template = "[\n  {\n    \"id\": \"ejemplo-agente\",\n    \"name\": \"Ejemplo\",\n    \"description\": \"Agente personalizado\",\n    \"category\": \"CodingCli\",\n    \"binaries\": [\"ejemplo\"],\n    \"repo_url\": \"https://github.com/usuario/repo\",\n    \"install_win\": \"npm install -g ejemplo\",\n    \"update_win\": \"npm install -g ejemplo@latest\",\n    \"install_unix\": \"npm install -g ejemplo\",\n    \"update_unix\": \"npm install -g ejemplo@latest\",\n    \"launch_cmd\": \"ejemplo\"\n  }\n]\n";
            if let Err(err) = fs::write(&path, template) {
                self.feedback = Some((format!("No se pudo crear {}: {err}", path.display()), true));
                return;
            }
        }
        let _ = open::that(&path);
        self.feedback = Some((
            format!("Editando {} (pulsa Redetectar al guardar).", path.display()),
            false,
        ));
    }

    fn trigger_action(&mut self, spec: &AgentSpec, action: AgentAction) {
        let context_tokens = self.config.context_for(&spec.id, spec.default_context);
        let extra_args = self.config.extra_args_for(&spec.id).to_string();
        let detected_exe = self
            .statuses
            .get(&spec.id)
            .and_then(|s| s.executable.as_deref());

        let mut synced_note = String::new();
        if action == AgentAction::Launch {
            match sync_agent_context(&spec.id, context_tokens) {
                Ok(Some(file)) => {
                    synced_note = format!(" ({} sincronizado en {file})", format_tokens(context_tokens));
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

    fn render_toolbar(&mut self, ui: &mut egui::Ui) {
        let total = self.catalog.len();
        let installed_count = self.statuses.values().filter(|s| s.installed).count();
        let outdated_count = self
            .updates
            .values()
            .filter(|u| matches!(u, UpdateState::Outdated { .. }))
            .count();
        let missing_count = total.saturating_sub(installed_count);
        let busy = self.scanning || self.pending_update_checks > 0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            ui_icons::inline_icon(
                ui,
                Icon::Hub,
                16.0,
                Color32::from_rgb(37, 99, 235),
                1.6,
            );
            ui.label(
                RichText::new("Agent Hub")
                    .font(FontId::proportional(14.5))
                    .strong()
                    .color(Color32::from_rgb(15, 23, 42)),
            );

            ui.add_space(4.0);

            if filter_pill(
                ui,
                &format!("Todos {total}"),
                self.status_filter == StatusFilter::All,
                Color32::from_rgb(15, 23, 42),
                Color32::WHITE,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::All;
            }
            if filter_pill(
                ui,
                &format!("Activos {installed_count}"),
                self.status_filter == StatusFilter::Installed,
                Color32::from_rgb(22, 163, 74),
                Color32::WHITE,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::Installed;
            }
            if outdated_count > 0 || self.status_filter == StatusFilter::Outdated {
                if filter_pill(
                    ui,
                    &format!("Updates {outdated_count}"),
                    self.status_filter == StatusFilter::Outdated,
                    Color32::from_rgb(234, 88, 12),
                    Color32::WHITE,
                )
                .on_hover_text("Mostrar solo agentes con actualización disponible")
                .clicked()
                {
                    self.status_filter = StatusFilter::Outdated;
                }
            }
            if filter_pill(
                ui,
                &format!("Faltan {missing_count}"),
                self.status_filter == StatusFilter::Missing,
                Color32::from_rgb(71, 85, 105),
                Color32::WHITE,
            )
            .clicked()
            {
                self.status_filter = StatusFilter::Missing;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                if busy {
                    ui.add_sized([26.0, 26.0], egui::Spinner::new().size(13.0))
                        .on_hover_text("Escaneando y comprobando actualizaciones...");
                } else if ui_icons::icon_button(
                    ui,
                    Icon::Refresh,
                    26.0,
                    Color32::from_rgb(51, 65, 85),
                    None,
                    true,
                )
                .on_hover_text("Recargar agents.json, redetectar y comprobar actualizaciones")
                .clicked()
                {
                    self.reload_and_scan();
                }

                // Selector de ajustes (carpeta + shell + agents.json)
                let folder_active = self
                    .show_cwd_editor
                    .then_some(Color32::from_rgb(219, 234, 254));
                let folder_tip = format!("Opciones y carpeta de trabajo: {}", self.config.working_dir);
                if ui_icons::icon_button(
                    ui,
                    Icon::Folder,
                    26.0,
                    if self.show_cwd_editor {
                        Color32::from_rgb(37, 99, 235)
                    } else {
                        Color32::from_rgb(71, 85, 105)
                    },
                    folder_active,
                    true,
                )
                .on_hover_text(folder_tip)
                .clicked()
                {
                    self.show_cwd_editor = !self.show_cwd_editor;
                }

                egui::ComboBox::from_id_salt("category_combo")
                    .selected_text(
                        RichText::new(self.category_filter.label())
                            .size(11.0)
                            .color(Color32::from_rgb(51, 65, 85)),
                    )
                    .width(82.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.category_filter,
                            CategoryFilter::All,
                            "Todas",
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
                            "Autónomo",
                        );
                    });

                egui::Frame::new()
                    .fill(Color32::from_rgb(241, 245, 249))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 226, 235)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui_icons::inline_icon(
                                ui,
                                Icon::Search,
                                12.0,
                                Color32::from_rgb(100, 116, 139),
                                1.5,
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .frame(false)
                                    .hint_text("Buscar...")
                                    .desired_width(120.0),
                            );
                        });
                    });
            });
        });

        // Barra desplegable de opciones: selector nativo cwd, shell para Lanzar y agents.json
        if self.show_cwd_editor {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui_icons::inline_icon(
                    ui,
                    Icon::Folder,
                    12.0,
                    Color32::from_rgb(100, 116, 139),
                    1.4,
                );

                let reserved = if cfg!(windows) { 290.0 } else { 180.0 };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.config.working_dir)
                        .desired_width((ui.available_width() - reserved).max(160.0))
                        .hint_text("Carpeta donde se abrirá la terminal al lanzar"),
                );
                if resp.changed() {
                    self.config_dirty = true;
                }

                if ui
                    .small_button("Examinar...")
                    .on_hover_text("Abrir selector nativo de carpetas")
                    .clicked()
                {
                    self.pick_working_dir();
                }

                #[cfg(windows)]
                {
                    ui.separator();
                    ui.label(
                        RichText::new("Lanzar en:")
                            .size(10.5)
                            .color(Color32::from_rgb(100, 116, 139)),
                    );
                    if filter_pill(
                        ui,
                        LaunchShell::PowerShell.label(),
                        self.config.launch_shell == LaunchShell::PowerShell,
                        Color32::from_rgb(37, 99, 235),
                        Color32::WHITE,
                    )
                    .on_hover_text("Usar PowerShell (pwsh / powershell) para lanzar agentes")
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
                    )
                    .on_hover_text("Usar cmd.exe para lanzar agentes (Instalar/Actualizar usan PowerShell)")
                    .clicked()
                    {
                        self.config.launch_shell = LaunchShell::Cmd;
                        self.config_dirty = true;
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("agents.json")
                        .on_hover_text("Abrir o crear catálogo externo de agentes personalizados")
                        .clicked()
                    {
                        self.open_custom_agents_file();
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
    ) {
        let status = self.statuses.get(&spec.id).cloned();
        let installed = status.as_ref().is_some_and(|s| s.installed);
        let version = status.as_ref().and_then(|s| s.version.clone());
        let exe_path = status
            .as_ref()
            .and_then(|s| s.executable.as_ref())
            .map(|p| p.to_string_lossy().into_owned());
        let update_state = self.updates.get(&spec.id).cloned();
        let is_outdated = matches!(update_state, Some(UpdateState::Outdated { .. }));

        let border_color = if is_outdated {
            Color32::from_rgb(245, 158, 11)
        } else if installed {
            Color32::from_rgb(134, 239, 172)
        } else {
            Color32::from_rgb(218, 224, 233)
        };

        let bg_color = if is_outdated {
            Color32::from_rgb(255, 251, 235)
        } else if installed {
            Color32::from_rgb(242, 253, 246)
        } else {
            Color32::WHITE
        };

        let pad_x: i8 = 9;
        let pad_y: i8 = 4;
        let inner_w = (card_w - (pad_x as f32 * 2.0) - 2.0).max(200.0);
        let logo_size = 28.0_f32;
        let logo_frame_w = logo_size + 4.0;
        let col_gap = 8.0_f32;
        let right_w = (inner_w - logo_frame_w - col_gap).max(120.0);

        ui.allocate_ui_with_layout(
            Vec2::new(card_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(bg_color)
                    .stroke(Stroke::new(1.0_f32, border_color))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(pad_x, pad_y))
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = col_gap;

                            let texture_id = self.logos.get(ctx, &spec.id).map(|t| t.id());
                            egui::Frame::new()
                                .fill(Color32::from_rgb(248, 250, 252))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(1))
                                .show(ui, |ui| {
                                    if let Some(tid) = texture_id {
                                        ui.add(
                                            egui::Image::new((tid, Vec2::splat(logo_size)))
                                                .corner_radius(CornerRadius::same(7)),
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
                                            FontId::proportional(16.0),
                                            Color32::from_rgb(51, 65, 85),
                                        );
                                    }
                                });

                            ui.allocate_ui_with_layout(
                                Vec2::new(right_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_width(right_w);
                                    ui.set_max_width(right_w);
                                    ui.spacing_mut().item_spacing.y = 2.0;

                                    // Fila 1: punto de estado + nombre + versión/badge + iconos de enlace
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;

                                        let dot_color = if is_outdated {
                                            Color32::from_rgb(234, 88, 12)
                                        } else if installed {
                                            Color32::from_rgb(22, 163, 74)
                                        } else {
                                            Color32::from_rgb(148, 163, 184)
                                        };
                                        let dot_tip = if is_outdated {
                                            "Instalado · actualización disponible"
                                        } else if installed {
                                            "Instalado"
                                        } else {
                                            "No instalado"
                                        };
                                        let (dot_rect, dot_resp) = ui.allocate_exact_size(
                                            Vec2::splat(8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter()
                                            .circle_filled(dot_rect.center(), 3.4, dot_color);
                                        dot_resp.on_hover_text(dot_tip);

                                        ui.label(
                                            RichText::new(&spec.name)
                                                .size(13.5)
                                                .strong()
                                                .color(Color32::from_rgb(15, 23, 42)),
                                        )
                                        .on_hover_text(format!(
                                            "{} · {}",
                                            spec.category.label(),
                                            spec.description
                                        ));

                                        if installed {
                                            let ver_short = version
                                                .as_deref()
                                                .map(|v| v.chars().take(14).collect::<String>())
                                                .unwrap_or_else(|| "ok".to_string());
                                            let ver_resp = ui.label(
                                                RichText::new(ver_short)
                                                    .size(10.0)
                                                    .monospace()
                                                    .color(Color32::from_rgb(100, 116, 139)),
                                            );
                                            if let Some(ref p) = exe_path {
                                                ver_resp.on_hover_text(p);
                                            }

                                            match &update_state {
                                                Some(UpdateState::Outdated { latest }) => {
                                                    egui::Frame::new()
                                                        .fill(Color32::from_rgb(254, 243, 199))
                                                        .stroke(Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgb(251, 191, 36),
                                                        ))
                                                        .corner_radius(CornerRadius::same(8))
                                                        .inner_margin(Margin::symmetric(5, 1))
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                                ui_icons::inline_icon(
                                                                    ui,
                                                                    Icon::Update,
                                                                    9.0,
                                                                    Color32::from_rgb(180, 83, 9),
                                                                    1.5,
                                                                );
                                                                ui.label(
                                                                    RichText::new(latest)
                                                                        .size(9.6)
                                                                        .monospace()
                                                                        .strong()
                                                                        .color(Color32::from_rgb(
                                                                            180, 83, 9,
                                                                        )),
                                                                );
                                                            });
                                                        });
                                                }
                                                Some(UpdateState::UpToDate { latest }) => {
                                                    ui_icons::inline_icon(
                                                        ui,
                                                        Icon::Check,
                                                        11.0,
                                                        Color32::from_rgb(22, 163, 74),
                                                        1.7,
                                                    )
                                                    .on_hover_text(format!("Al día ({latest})"));
                                                }
                                                Some(UpdateState::Checking) => {
                                                    ui.add(egui::Spinner::new().size(10.0));
                                                }
                                                _ => {}
                                            }
                                        }

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;

                                                let is_expanded =
                                                    self.expanded_advanced.contains(&spec.id);
                                                let args_bg = is_expanded
                                                    .then_some(Color32::from_rgb(219, 234, 254));
                                                if ui_icons::icon_button(
                                                    ui,
                                                    Icon::Sliders,
                                                    17.0,
                                                    if is_expanded {
                                                        Color32::from_rgb(37, 99, 235)
                                                    } else {
                                                        Color32::from_rgb(130, 144, 164)
                                                    },
                                                    args_bg,
                                                    true,
                                                )
                                                .on_hover_text("Argumentos extra ({context})")
                                                .clicked()
                                                {
                                                    if is_expanded {
                                                        self.expanded_advanced.remove(&spec.id);
                                                    } else {
                                                        self.expanded_advanced
                                                            .insert(spec.id.clone());
                                                    }
                                                }

                                                if installed
                                                    && !spec.uninstall_cmd().trim().is_empty()
                                                {
                                                    if ui_icons::icon_button(
                                                        ui,
                                                        Icon::Trash,
                                                        17.0,
                                                        Color32::from_rgb(220, 38, 38),
                                                        None,
                                                        true,
                                                    )
                                                    .on_hover_text(format!(
                                                        "Desinstalar\n{}",
                                                        spec.uninstall_cmd()
                                                    ))
                                                    .clicked()
                                                    {
                                                        let confirm = rfd::MessageDialog::new()
                                                            .set_level(rfd::MessageLevel::Warning)
                                                            .set_title("Desinstalar agente")
                                                            .set_description(format!(
                                                                "¿Quieres desinstalar {}?",
                                                                spec.name
                                                            ))
                                                            .set_buttons(
                                                                rfd::MessageButtons::YesNo,
                                                            )
                                                            .show();
                                                        if confirm == rfd::MessageDialogResult::Yes
                                                        {
                                                            self.trigger_action(
                                                                spec,
                                                                AgentAction::Uninstall,
                                                            );
                                                        }
                                                    }
                                                }

                                                if ui_icons::icon_button(
                                                    ui,
                                                    Icon::Code,
                                                    17.0,
                                                    Color32::from_rgb(110, 124, 144),
                                                    None,
                                                    true,
                                                )
                                                .on_hover_text(format!("GitHub · {}", spec.repo_url))
                                                .clicked()
                                                {
                                                    let _ = open::that(&spec.repo_url);
                                                }

                                                if let Some(ref web) = spec.website_url {
                                                    if ui_icons::icon_button(
                                                        ui,
                                                        Icon::Globe,
                                                        17.0,
                                                        Color32::from_rgb(110, 124, 144),
                                                        None,
                                                        true,
                                                    )
                                                    .on_hover_text(format!("Web · {web}"))
                                                    .clicked()
                                                    {
                                                        let _ = open::that(web);
                                                    }
                                                }
                                            },
                                        );
                                    });

                                    // Fila 2: slider de contexto + 3 botones con icono
                                    let current_tokens =
                                        self.config.context_for(&spec.id, spec.default_context);
                                    let mut preset_idx = nearest_preset_index(current_tokens);

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;

                                        let btn_install_w = 68.0_f32;
                                        let btn_update_w = 78.0_f32;
                                        let btn_launch_w = 66.0_f32;
                                        let token_w = 34.0_f32;
                                        let reserved = btn_install_w
                                            + btn_update_w
                                            + btn_launch_w
                                            + token_w
                                            + (5.0 * 4.0)
                                            + 8.0;
                                        let slider_w = (right_w - reserved).max(46.0);
                                        ui.spacing_mut().slider_width = slider_w;

                                        let slider = egui::Slider::new(
                                            &mut preset_idx,
                                            0..=(CONTEXT_PRESETS.len() - 1),
                                        )
                                        .show_value(false)
                                        .trailing_fill(true);
                                        if ui
                                            .add(slider)
                                            .on_hover_text(format!(
                                                "Ventana de contexto\n{}",
                                                spec.context_note
                                            ))
                                            .changed()
                                        {
                                            let selected = CONTEXT_PRESETS[preset_idx];
                                            self.config.set_context(&spec.id, selected);
                                            self.config_dirty = true;
                                        }

                                        let selected_tokens = CONTEXT_PRESETS[preset_idx];
                                        ui.add_sized(
                                            [token_w, 19.0],
                                            egui::Label::new(
                                                RichText::new(format_tokens(selected_tokens))
                                                    .size(10.5)
                                                    .monospace()
                                                    .strong()
                                                    .color(Color32::from_rgb(37, 99, 235)),
                                            ),
                                        )
                                        .on_hover_text(format!("{selected_tokens} tokens"));

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;

                                                let launch_resp = ui_icons::action_button(
                                                    ui,
                                                    Icon::Play,
                                                    "Lanzar",
                                                    Vec2::new(btn_launch_w, 19.0),
                                                    if installed {
                                                        Color32::from_rgb(22, 163, 74)
                                                    } else {
                                                        Color32::from_rgb(241, 245, 249)
                                                    },
                                                    if installed {
                                                        Color32::WHITE
                                                    } else {
                                                        Color32::from_rgb(160, 170, 184)
                                                    },
                                                    if installed {
                                                        Stroke::NONE
                                                    } else {
                                                        Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgb(226, 232, 240),
                                                        )
                                                    },
                                                    installed,
                                                )
                                                .on_hover_text(if installed {
                                                    format!(
                                                        "{}\n{}",
                                                        spec.launch_cmd, spec.context_note
                                                    )
                                                } else {
                                                    "No detectado".to_string()
                                                });
                                                if installed && launch_resp.clicked() {
                                                    self.trigger_action(spec, AgentAction::Launch);
                                                }

                                                let (update_fill, update_fg, update_stroke, update_tip) =
                                                    if !installed {
                                                        (
                                                            Color32::from_rgb(241, 245, 249),
                                                            Color32::from_rgb(160, 170, 184),
                                                            Stroke::new(
                                                                1.0_f32,
                                                                Color32::from_rgb(226, 232, 240),
                                                            ),
                                                            "Instala primero".to_string(),
                                                        )
                                                    } else if let Some(UpdateState::Outdated {
                                                        latest,
                                                    }) = &update_state
                                                    {
                                                        (
                                                            Color32::from_rgb(234, 88, 12),
                                                            Color32::WHITE,
                                                            Stroke::NONE,
                                                            format!(
                                                                "Nueva versión {latest}\n{}",
                                                                spec.update_cmd()
                                                            ),
                                                        )
                                                    } else {
                                                        (
                                                            Color32::from_rgb(229, 234, 241),
                                                            Color32::from_rgb(71, 85, 105),
                                                            Stroke::new(
                                                                1.0_f32,
                                                                Color32::from_rgb(208, 216, 228),
                                                            ),
                                                            spec.update_cmd().to_string(),
                                                        )
                                                    };
                                                let update_resp = ui_icons::action_button(
                                                    ui,
                                                    Icon::Update,
                                                    "Actualizar",
                                                    Vec2::new(btn_update_w, 19.0),
                                                    update_fill,
                                                    update_fg,
                                                    update_stroke,
                                                    installed,
                                                )
                                                .on_hover_text(update_tip);
                                                if installed && update_resp.clicked() {
                                                    self.trigger_action(spec, AgentAction::Update);
                                                }

                                                let install_resp = ui_icons::action_button(
                                                    ui,
                                                    Icon::Download,
                                                    "Instalar",
                                                    Vec2::new(btn_install_w, 19.0),
                                                    if !installed {
                                                        Color32::from_rgb(37, 99, 235)
                                                    } else {
                                                        Color32::from_rgb(241, 245, 249)
                                                    },
                                                    if !installed {
                                                        Color32::WHITE
                                                    } else {
                                                        Color32::from_rgb(160, 170, 184)
                                                    },
                                                    if !installed {
                                                        Stroke::NONE
                                                    } else {
                                                        Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgb(226, 232, 240),
                                                        )
                                                    },
                                                    !installed,
                                                )
                                                .on_hover_text(if !installed {
                                                    spec.install_cmd().to_string()
                                                } else {
                                                    "Ya instalado".to_string()
                                                });
                                                if !installed && install_resp.clicked() {
                                                    self.trigger_action(spec, AgentAction::Install);
                                                }
                                            },
                                        );
                                    });

                                    if self.expanded_advanced.contains(&spec.id) {
                                        let mut extra =
                                            self.config.extra_args_for(&spec.id).to_string();
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut extra)
                                                    .desired_width(right_w)
                                                    .hint_text(
                                                        "Args extra, ej: --max-tokens {context}",
                                                    ),
                                            )
                                            .changed()
                                        {
                                            self.config.set_extra_args(
                                                &spec.id,
                                                spec.default_context,
                                                extra,
                                            );
                                            self.config_dirty = true;
                                        }
                                    }
                                },
                            );
                        });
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

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(248, 250, 252))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(218, 224, 233)))
                    .inner_margin(Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui);
            });

        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(229, 233, 240))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(215, 221, 230)))
                    .inner_margin(Margin::symmetric(14, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err)) = &self.feedback {
                        let color = if *is_err {
                            Color32::from_rgb(220, 38, 38)
                        } else {
                            Color32::from_rgb(100, 116, 139)
                        };
                        ui.add(
                            egui::Label::new(RichText::new(msg).size(10.8).color(color)).truncate(),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let short_cwd = Path::new(&self.config.working_dir)
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| self.config.working_dir.clone());
                        ui.label(
                            RichText::new(short_cwd)
                                .size(10.5)
                                .monospace()
                                .color(Color32::from_rgb(120, 132, 150)),
                        )
                        .on_hover_text(&self.config.working_dir);
                        ui_icons::inline_icon(
                            ui,
                            Icon::Folder,
                            11.0,
                            Color32::from_rgb(120, 132, 150),
                            1.3,
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(236, 239, 244))
                    .inner_margin(Margin::symmetric(14, 7)),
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
                            .is_some_and(|s| s.installed);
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
                let gap = 6.0_f32;
                let cols: usize = if avail_w >= 680.0 { 2 } else { 1 };
                let usable_w = (avail_w - scrollbar_gutter).max(320.0);
                let card_w = ((usable_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Sin agentes que coincidan con el filtro.")
                                        .size(12.5)
                                        .color(Color32::from_rgb(100, 116, 139)),
                                );
                            });
                            return;
                        }

                        for row in visible.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for spec in row {
                                    self.render_agent_card(ui, ctx, spec, card_w);
                                }
                            });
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
) -> egui::Response {
    let font = FontId::proportional(11.0);
    let fg = if active {
        active_fg
    } else {
        Color32::from_rgb(71, 85, 105)
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let size = Vec2::new(galley.size().x + 14.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let bg = if active {
        active_bg
    } else if resp.hovered() {
        Color32::from_rgb(226, 232, 240)
    } else {
        Color32::from_rgb(238, 242, 246)
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(220, 226, 235))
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
