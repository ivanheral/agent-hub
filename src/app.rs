use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, builtin_catalog, format_tokens, nearest_preset_index,
};
use crate::config::AppConfig;
use crate::detector::{AgentStatus, scan_catalog};
use crate::icons::LogoCache;
use crate::runner::{AgentAction, run_action};
use crate::updater::{UpdateState, check_update};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Vec2,
};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusFilter {
    All,
    Installed,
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
            Self::CodingCli => "Coding CLI",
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

pub struct AgentHubApp {
    catalog: Vec<AgentSpec>,
    statuses: HashMap<&'static str, AgentStatus>,
    updates: HashMap<&'static str, UpdateState>,
    logos: LogoCache,
    config: AppConfig,
    search: String,
    status_filter: StatusFilter,
    category_filter: CategoryFilter,
    expanded_advanced: HashSet<&'static str>,
    scan_rx: Option<Receiver<Vec<AgentStatus>>>,
    update_rx: Option<Receiver<(&'static str, UpdateState)>>,
    pending_update_checks: usize,
    scanning: bool,
    config_dirty: bool,
    feedback: Option<(String, bool)>,
    styled: bool,
}

impl AgentHubApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let catalog = builtin_catalog();
        let config = AppConfig::load();
        let mut app = Self {
            catalog,
            statuses: HashMap::new(),
            updates: HashMap::new(),
            logos: LogoCache::default(),
            config,
            search: String::new(),
            status_filter: StatusFilter::All,
            category_filter: CategoryFilter::All,
            expanded_advanced: HashSet::new(),
            scan_rx: None,
            update_rx: None,
            pending_update_checks: 0,
            scanning: false,
            config_dirty: false,
            feedback: Some(("Escaneando agentes instalados...".to_string(), false)),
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
        visuals.window_fill = Color32::from_rgb(236, 239, 244);
        visuals.extreme_bg_color = Color32::from_rgb(255, 255, 255);
        visuals.widgets.noninteractive.bg_fill = Color32::WHITE;
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240));
        visuals.widgets.noninteractive.fg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 59));
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 249);
        visuals.widgets.inactive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240));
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
        style.spacing.button_padding = Vec2::new(8.0, 3.0);
        style.spacing.slider_width = 100.0;
        ctx.set_style(style);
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
            let Some(status) = self.statuses.get(spec.id) else {
                continue;
            };
            if !status.installed {
                continue;
            }
            self.updates.insert(spec.id, UpdateState::Checking);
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

    fn poll_scan(&mut self, ctx: &egui::Context) {
        if self.scanning {
            if let Some(rx) = &self.scan_rx {
                match rx.try_recv() {
                    Ok(results) => {
                        let installed = results.iter().filter(|s| s.installed).count();
                        let total = results.len();
                        self.statuses = results.into_iter().map(|s| (s.id, s)).collect();
                        self.scanning = false;
                        self.scan_rx = None;
                        self.feedback = Some((
                            if installed > 0 {
                                format!("{installed}/{total} instalados. Comprobando actualizaciones...")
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
                        "{installed}/{total} instalados · {outdated} con actualización disponible."
                    )
                } else {
                    format!("{installed}/{total} instalados · todo actualizado.")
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

    fn trigger_action(&mut self, spec: &AgentSpec, action: AgentAction) {
        let context_tokens = self.config.context_for(spec.id, spec.default_context);
        let extra_args = self.config.extra_args_for(spec.id).to_string();
        let detected_exe = self
            .statuses
            .get(spec.id)
            .and_then(|s| s.executable.as_deref());

        match run_action(
            spec,
            action,
            context_tokens,
            &extra_args,
            &self.config.working_dir,
            detected_exe,
        ) {
            Ok(msg) => self.feedback = Some((msg, false)),
            Err(err) => self.feedback = Some((err, true)),
        }
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui) {
        let installed_count = self.statuses.values().filter(|s| s.installed).count();
        let outdated_count = self
            .updates
            .values()
            .filter(|u| matches!(u, UpdateState::Outdated { .. }))
            .count();
        let total = self.catalog.len();
        let busy = self.scanning || self.pending_update_checks > 0;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Agent Hub")
                    .font(FontId::proportional(17.0))
                    .strong()
                    .color(Color32::from_rgb(15, 23, 42)),
            );

            ui.label(
                RichText::new(format!("{installed_count}/{total}"))
                    .size(11.5)
                    .monospace()
                    .strong()
                    .color(Color32::from_rgb(22, 163, 74)),
            );

            if outdated_count > 0 {
                egui::Frame::new()
                    .fill(Color32::from_rgb(254, 243, 199))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(251, 191, 36)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("↑ {outdated_count}"))
                                .size(10.5)
                                .monospace()
                                .strong()
                                .color(Color32::from_rgb(180, 83, 9)),
                        );
                    });
            }

            ui.add_space(6.0);
            ui.separator();

            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Buscar agente...")
                    .desired_width(150.0),
            );

            ui.selectable_value(&mut self.status_filter, StatusFilter::All, "Todos");
            ui.selectable_value(
                &mut self.status_filter,
                StatusFilter::Installed,
                "Instalados",
            );
            ui.selectable_value(
                &mut self.status_filter,
                StatusFilter::Missing,
                "Faltan",
            );

            egui::ComboBox::from_id_salt("category_combo")
                .selected_text(self.category_filter.label())
                .width(100.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.category_filter, CategoryFilter::All, "Todas");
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

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let btn = if busy { "..." } else { "Redetectar" };
                if ui.add_enabled(!busy, egui::Button::new(btn)).clicked() {
                    self.start_scan();
                }
                if busy {
                    ui.add(egui::Spinner::new().size(13.0));
                }

                let dir_w = (ui.available_width() - 36.0).clamp(110.0, 280.0);
                let dir_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.config.working_dir)
                        .desired_width(dir_w)
                        .hint_text("Carpeta de trabajo"),
                );
                if dir_resp
                    .on_hover_text("Carpeta donde se abre la terminal al lanzar")
                    .changed()
                {
                    self.config_dirty = true;
                }
                ui.label(
                    RichText::new("cwd:")
                        .size(11.0)
                        .monospace()
                        .color(Color32::from_rgb(100, 116, 139)),
                );
            });
        });
    }

    fn render_agent_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        spec: &AgentSpec,
        card_w: f32,
    ) {
        let status = self.statuses.get(spec.id).cloned();
        let installed = status.as_ref().is_some_and(|s| s.installed);
        let version = status.as_ref().and_then(|s| s.version.clone());
        let exe_path = status
            .as_ref()
            .and_then(|s| s.executable.as_ref())
            .map(|p| p.to_string_lossy().into_owned());
        let update_state = self.updates.get(spec.id).cloned();
        let is_outdated = matches!(update_state, Some(UpdateState::Outdated { .. }));

        let border_color = if is_outdated {
            Color32::from_rgb(245, 158, 11)
        } else if installed {
            Color32::from_rgb(134, 239, 172)
        } else {
            Color32::from_rgb(213, 220, 230)
        };

        let bg_color = if is_outdated {
            Color32::from_rgb(255, 251, 235)
        } else if installed {
            Color32::from_rgb(240, 253, 244)
        } else {
            Color32::WHITE
        };

        let pad_x: i8 = 10;
        let pad_y: i8 = 7;
        let inner_w = (card_w - (pad_x as f32 * 2.0) - 2.0).max(200.0);
        let logo_size = 34.0_f32;
        let logo_frame_w = logo_size + 2.0 + 2.0; // inner margin 1 + stroke 1 por lado
        let col_gap = 10.0_f32;
        let right_w = (inner_w - logo_frame_w - col_gap).max(120.0);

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
                            ui.spacing_mut().item_spacing.x = col_gap;

                            // Columna izquierda: logotipo cuadrado con borde sutil
                            let texture_id = self.logos.get(ctx, spec.id).map(|t| t.id());
                            egui::Frame::new()
                                .fill(Color32::from_rgb(248, 250, 252))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240)))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::same(1))
                                .show(ui, |ui| {
                                    if let Some(tid) = texture_id {
                                        ui.add(
                                            egui::Image::new((tid, Vec2::splat(logo_size)))
                                                .corner_radius(CornerRadius::same(6)),
                                        );
                                    } else {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(logo_size),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            spec.name.chars().next().unwrap_or('?'),
                                            FontId::proportional(16.0),
                                            Color32::from_rgb(30, 41, 59),
                                        );
                                    }
                                });

                            // Columna derecha: ancho exacto fijo para alinear todos los controles
                            ui.allocate_ui_with_layout(
                                Vec2::new(right_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_width(right_w);
                                    ui.set_max_width(right_w);
                                    ui.spacing_mut().item_spacing.y = 3.0;

                                    // Línea 1: estado + nombre + versión/categoría + enlaces
                                    ui.horizontal(|ui| {
                                        let dot_color = if is_outdated {
                                            Color32::from_rgb(234, 88, 12)
                                        } else if installed {
                                            Color32::from_rgb(22, 163, 74)
                                        } else {
                                            Color32::from_rgb(148, 163, 184)
                                        };
                                        let (dot_rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(7.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter()
                                            .circle_filled(dot_rect.center(), 3.2, dot_color);

                                        ui.label(
                                            RichText::new(spec.name)
                                                .size(13.5)
                                                .strong()
                                                .color(Color32::from_rgb(15, 23, 42)),
                                        )
                                        .on_hover_text(spec.description);

                                        let meta = if installed {
                                            version
                                                .as_deref()
                                                .map(|v| v.chars().take(14).collect::<String>())
                                                .unwrap_or_else(|| "instalado".to_string())
                                        } else {
                                            spec.category.label().to_string()
                                        };
                                        let meta_resp = ui.label(
                                            RichText::new(meta)
                                                .size(10.2)
                                                .monospace()
                                                .color(Color32::from_rgb(100, 116, 139)),
                                        );
                                        if let Some(ref p) = exe_path {
                                            meta_resp.on_hover_text(p);
                                        }

                                        if installed {
                                            match &update_state {
                                                Some(UpdateState::Outdated { latest }) => {
                                                    egui::Frame::new()
                                                        .fill(Color32::from_rgb(254, 243, 199))
                                                        .stroke(Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgb(251, 191, 36),
                                                        ))
                                                        .corner_radius(CornerRadius::same(8))
                                                        .inner_margin(Margin::symmetric(5, 0))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(format!("↑ {latest}"))
                                                                    .size(9.8)
                                                                    .monospace()
                                                                    .strong()
                                                                    .color(Color32::from_rgb(
                                                                        180, 83, 9,
                                                                    )),
                                                            );
                                                        });
                                                }
                                                Some(UpdateState::UpToDate { latest }) => {
                                                    ui.label(
                                                        RichText::new("✓")
                                                            .size(10.5)
                                                            .strong()
                                                            .color(Color32::from_rgb(22, 163, 74)),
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
                                                let is_expanded =
                                                    self.expanded_advanced.contains(spec.id);
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("args").size(10.0).color(
                                                                if is_expanded {
                                                                    Color32::from_rgb(37, 99, 235)
                                                                } else {
                                                                    Color32::from_rgb(100, 116, 139)
                                                                },
                                                            ),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .on_hover_text("Argumentos extra con {context}")
                                                    .clicked()
                                                {
                                                    if is_expanded {
                                                        self.expanded_advanced.remove(spec.id);
                                                    } else {
                                                        self.expanded_advanced.insert(spec.id);
                                                    }
                                                }

                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("GH").size(10.0).color(
                                                                Color32::from_rgb(71, 85, 105),
                                                            ),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .on_hover_text(spec.repo_url)
                                                    .clicked()
                                                {
                                                    let _ = open::that(spec.repo_url);
                                                }

                                                if let Some(web) = spec.website_url {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("Web")
                                                                    .size(10.0)
                                                                    .color(Color32::from_rgb(
                                                                        71, 85, 105,
                                                                    )),
                                                            )
                                                            .frame(false),
                                                        )
                                                        .on_hover_text(web)
                                                        .clicked()
                                                    {
                                                        let _ = open::that(web);
                                                    }
                                                }
                                            },
                                        );
                                    });

                                    ui.add_space(2.0);

                                    // Línea 2: slider de contexto alineado + 3 botones fijos
                                    let current_tokens =
                                        self.config.context_for(spec.id, spec.default_context);
                                    let mut preset_idx = nearest_preset_index(current_tokens);

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;

                                        let btn_install_w = 56.0_f32;
                                        let btn_update_w = 66.0_f32;
                                        let btn_launch_w = 54.0_f32;
                                        let token_w = 34.0_f32;
                                        let reserved = btn_install_w
                                            + btn_update_w
                                            + btn_launch_w
                                            + token_w
                                            + (5.0 * 4.0)
                                            + 8.0;
                                        let slider_w = (right_w - reserved).max(48.0);
                                        ui.spacing_mut().slider_width = slider_w;

                                        let slider = egui::Slider::new(
                                            &mut preset_idx,
                                            0..=(CONTEXT_PRESETS.len() - 1),
                                        )
                                        .show_value(false)
                                        .trailing_fill(true);
                                        if ui
                                            .add(slider)
                                            .on_hover_text(spec.context_note)
                                            .changed()
                                        {
                                            let selected = CONTEXT_PRESETS[preset_idx];
                                            self.config.set_context(spec.id, selected);
                                            self.config_dirty = true;
                                        }

                                        let selected_tokens = CONTEXT_PRESETS[preset_idx];
                                        ui.add_sized(
                                            [token_w, 20.0],
                                            egui::Label::new(
                                                RichText::new(format_tokens(selected_tokens))
                                                    .size(10.8)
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

                                                let launch_btn = egui::Button::new(
                                                    RichText::new("Lanzar")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(if installed {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgb(148, 163, 184)
                                                        }),
                                                )
                                                .fill(if installed {
                                                    Color32::from_rgb(22, 163, 74)
                                                } else {
                                                    Color32::from_rgb(241, 245, 249)
                                                })
                                                .stroke(if installed {
                                                    Stroke::NONE
                                                } else {
                                                    Stroke::new(
                                                        1.0_f32,
                                                        Color32::from_rgb(226, 232, 240),
                                                    )
                                                })
                                                .min_size(Vec2::new(btn_launch_w, 22.0));
                                                if ui
                                                    .add_enabled(installed, launch_btn)
                                                    .on_hover_text(format!(
                                                        "{}\n{}",
                                                        spec.launch_cmd, spec.context_note
                                                    ))
                                                    .on_disabled_hover_text("No detectado")
                                                    .clicked()
                                                {
                                                    self.trigger_action(spec, AgentAction::Launch);
                                                }

                                                let (update_fill, update_fg, update_stroke, update_tip) =
                                                    if !installed {
                                                        (
                                                            Color32::from_rgb(241, 245, 249),
                                                            Color32::from_rgb(148, 163, 184),
                                                            Stroke::new(
                                                                1.0_f32,
                                                                Color32::from_rgb(226, 232, 240),
                                                            ),
                                                            spec.update_cmd().to_string(),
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
                                                                "Actualización disponible: {latest}\n{}",
                                                                spec.update_cmd()
                                                            ),
                                                        )
                                                    } else {
                                                        (
                                                            Color32::from_rgb(226, 232, 240),
                                                            Color32::from_rgb(71, 85, 105),
                                                            Stroke::new(
                                                                1.0_f32,
                                                                Color32::from_rgb(203, 213, 225),
                                                            ),
                                                            spec.update_cmd().to_string(),
                                                        )
                                                    };

                                                let update_text = if is_outdated {
                                                    RichText::new("Actualizar")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(update_fg)
                                                } else {
                                                    RichText::new("Actualizar")
                                                        .size(11.0)
                                                        .color(update_fg)
                                                };

                                                let update_btn = egui::Button::new(update_text)
                                                    .fill(update_fill)
                                                    .stroke(update_stroke)
                                                    .min_size(Vec2::new(btn_update_w, 22.0));
                                                if ui
                                                    .add_enabled(installed, update_btn)
                                                    .on_hover_text(update_tip)
                                                    .on_disabled_hover_text("Instala primero")
                                                    .clicked()
                                                {
                                                    self.trigger_action(spec, AgentAction::Update);
                                                }

                                                let install_btn = egui::Button::new(
                                                    RichText::new("Instalar")
                                                        .size(11.0)
                                                        .color(if !installed {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgb(148, 163, 184)
                                                        }),
                                                )
                                                .fill(if !installed {
                                                    Color32::from_rgb(37, 99, 235)
                                                } else {
                                                    Color32::from_rgb(241, 245, 249)
                                                })
                                                .stroke(if !installed {
                                                    Stroke::NONE
                                                } else {
                                                    Stroke::new(
                                                        1.0_f32,
                                                        Color32::from_rgb(226, 232, 240),
                                                    )
                                                })
                                                .min_size(Vec2::new(btn_install_w, 22.0));
                                                if ui
                                                    .add_enabled(!installed, install_btn)
                                                    .on_hover_text(spec.install_cmd())
                                                    .on_disabled_hover_text("Ya instalado")
                                                    .clicked()
                                                {
                                                    self.trigger_action(spec, AgentAction::Install);
                                                }
                                            },
                                        );
                                    });

                                    // Args extra opcionales (solo cuando se expande)
                                    if self.expanded_advanced.contains(spec.id) {
                                        let mut extra =
                                            self.config.extra_args_for(spec.id).to_string();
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
                                                spec.id,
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
        self.poll_scan(ctx);

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(245, 247, 250))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(213, 220, 230)))
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui);
            });

        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(229, 233, 240))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(213, 220, 230)))
                    .inner_margin(Margin::symmetric(16, 5)),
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
                            egui::Label::new(RichText::new(msg).size(11.0).color(color)).truncate(),
                        );
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(236, 239, 244))
                    .inner_margin(Margin::symmetric(16, 12)),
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
                            .get(spec.id)
                            .is_some_and(|s| s.installed);
                        match self.status_filter {
                            StatusFilter::All => {}
                            StatusFilter::Installed if !installed => return false,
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
                let gap = 10.0_f32;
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
