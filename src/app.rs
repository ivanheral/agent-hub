use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, builtin_catalog, format_tokens, nearest_preset_index,
};
use crate::config::AppConfig;
use crate::detector::{AgentStatus, scan_catalog};
use crate::runner::{AgentAction, run_action};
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
    config: AppConfig,
    search: String,
    status_filter: StatusFilter,
    category_filter: CategoryFilter,
    expanded_advanced: HashSet<&'static str>,
    scan_rx: Option<Receiver<Vec<AgentStatus>>>,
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
            config,
            search: String::new(),
            status_filter: StatusFilter::All,
            category_filter: CategoryFilter::All,
            expanded_advanced: HashSet::new(),
            scan_rx: None,
            scanning: false,
            config_dirty: false,
            feedback: Some((
                "Escaneando agentes instalados en tu equipo...".to_string(),
                false,
            )),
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

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(15, 18, 25);
        visuals.window_fill = Color32::from_rgb(20, 24, 33);
        visuals.extreme_bg_color = Color32::from_rgb(11, 14, 20);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(23, 28, 39);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(42, 50, 68));
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(31, 38, 53);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(45, 55, 76);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
        visuals.widgets.active.bg_fill = Color32::from_rgb(56, 70, 99);
        visuals.widgets.active.corner_radius = CornerRadius::same(7);
        visuals.selection.bg_fill = Color32::from_rgb(59, 130, 246);
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(147, 197, 253));

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.slider_width = 260.0;
        ctx.set_style(style);
    }

    fn start_scan(&mut self) {
        if self.scanning {
            return;
        }
        let catalog_clone = self.catalog.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.scanning = true;
        thread::spawn(move || {
            let results = scan_catalog(&catalog_clone);
            let _ = tx.send(results);
        });
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        if !self.scanning {
            return;
        }
        if let Some(rx) = &self.scan_rx {
            match rx.try_recv() {
                Ok(results) => {
                    let installed = results.iter().filter(|s| s.installed).count();
                    let total = results.len();
                    self.statuses = results.into_iter().map(|s| (s.id, s)).collect();
                    self.scanning = false;
                    self.scan_rx = None;
                    self.feedback = Some((
                        format!("Detección completada: {installed} de {total} agentes instalados."),
                        false,
                    ));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scanning = false;
                    self.scan_rx = None;
                    self.feedback = Some((
                        "Error inesperado al escanear los agentes.".to_string(),
                        true,
                    ));
                }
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

    fn render_header(&mut self, ui: &mut egui::Ui) {
        let installed_count = self.statuses.values().filter(|s| s.installed).count();
        let total = self.catalog.len();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Agent Hub")
                        .font(FontId::proportional(24.0))
                        .strong()
                        .color(Color32::from_rgb(241, 245, 249)),
                );
                ui.label(
                    RichText::new("Detecta, instala, actualiza y lanza agentes de IA en local con control de contexto")
                        .size(13.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let btn_label = if self.scanning {
                    "Escaneando..."
                } else {
                    "Redetectar"
                };
                if ui
                    .add_enabled(!self.scanning, egui::Button::new(btn_label))
                    .clicked()
                {
                    self.start_scan();
                }
                if self.scanning {
                    ui.add(egui::Spinner::new().size(16.0));
                }

                egui::Frame::new()
                    .fill(Color32::from_rgb(26, 36, 54))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(47, 65, 96)))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(12, 5))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{installed_count} / {total} instalados"))
                                .size(12.5)
                                .strong()
                                .color(Color32::from_rgb(125, 211, 252)),
                        );
                    });
            });
        });
    }

    fn render_controls(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgb(20, 25, 36))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 63)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Buscar:").color(Color32::from_rgb(148, 163, 184)));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("pi, hermes, opencode...")
                            .desired_width(210.0),
                    );

                    ui.separator();

                    ui.selectable_value(&mut self.status_filter, StatusFilter::All, "Todos");
                    ui.selectable_value(
                        &mut self.status_filter,
                        StatusFilter::Installed,
                        "Instalados",
                    );
                    ui.selectable_value(
                        &mut self.status_filter,
                        StatusFilter::Missing,
                        "No instalados",
                    );

                    ui.separator();

                    ui.selectable_value(&mut self.category_filter, CategoryFilter::All, "Todas");
                    ui.selectable_value(
                        &mut self.category_filter,
                        CategoryFilter::CodingCli,
                        "Coding CLI",
                    );
                    ui.selectable_value(
                        &mut self.category_filter,
                        CategoryFilter::PersonalGateway,
                        "Personal / Gateway",
                    );
                    ui.selectable_value(
                        &mut self.category_filter,
                        CategoryFilter::Autonomous,
                        "Autónomo",
                    );
                });

                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Carpeta de trabajo:")
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.config.working_dir)
                            .desired_width(ui.available_width() - 10.0)
                            .hint_text("Ruta donde se abrirá la terminal al lanzar"),
                    );
                    if resp.changed() {
                        self.config_dirty = true;
                    }
                });
            });
    }

    fn render_agent_card(&mut self, ui: &mut egui::Ui, spec: &AgentSpec) {
        let status = self.statuses.get(spec.id).cloned();
        let installed = status.as_ref().is_some_and(|s| s.installed);
        let version = status.as_ref().and_then(|s| s.version.clone());
        let exe_path = status
            .as_ref()
            .and_then(|s| s.executable.as_ref())
            .map(|p| p.to_string_lossy().into_owned());

        let border_color = if installed {
            Color32::from_rgb(34, 97, 68)
        } else {
            Color32::from_rgb(38, 46, 63)
        };

        egui::Frame::new()
            .fill(Color32::from_rgb(22, 27, 38))
            .stroke(Stroke::new(1.0_f32, border_color))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                // Cabecera: nombre, categoría, estado y enlaces
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(spec.name)
                            .size(16.5)
                            .strong()
                            .color(Color32::from_rgb(241, 245, 249)),
                    );

                    badge(
                        ui,
                        spec.category.label(),
                        Color32::from_rgb(36, 44, 62),
                        Color32::from_rgb(186, 200, 224),
                    );

                    if installed {
                        badge(
                            ui,
                            "Instalado",
                            Color32::from_rgb(18, 61, 43),
                            Color32::from_rgb(110, 231, 183),
                        );
                    } else {
                        badge(
                            ui,
                            "No instalado",
                            Color32::from_rgb(40, 44, 54),
                            Color32::from_rgb(148, 163, 184),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("GitHub").clicked() {
                            let _ = open::that(spec.repo_url);
                        }
                        if let Some(web) = spec.website_url {
                            if ui.small_button("Web").clicked() {
                                let _ = open::that(web);
                            }
                        }
                    });
                });

                ui.add_space(2.0);
                ui.label(
                    RichText::new(spec.description)
                        .size(12.8)
                        .color(Color32::from_rgb(176, 188, 207)),
                );

                // Detalles de binario / versión detectada
                if let Some(path) = exe_path {
                    let info = if let Some(ver) = version {
                        format!("{ver}  ·  {path}")
                    } else {
                        path
                    };
                    ui.label(
                        RichText::new(info)
                            .monospace()
                            .size(11.2)
                            .color(Color32::from_rgb(100, 116, 139)),
                    );
                }

                ui.add_space(6.0);

                // Slider de contexto por agente
                let current_tokens = self.config.context_for(spec.id, spec.default_context);
                let mut preset_idx = nearest_preset_index(current_tokens);

                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Contexto:")
                            .size(12.5)
                            .strong()
                            .color(Color32::from_rgb(203, 213, 225)),
                    );

                    let slider = egui::Slider::new(&mut preset_idx, 0..=(CONTEXT_PRESETS.len() - 1))
                        .show_value(false)
                        .trailing_fill(true);
                    if ui.add(slider).on_hover_text(spec.context_note).changed() {
                        let selected = CONTEXT_PRESETS[preset_idx];
                        self.config.set_context(spec.id, selected);
                        self.config_dirty = true;
                    }

                    let selected_tokens = CONTEXT_PRESETS[preset_idx];
                    badge(
                        ui,
                        &format!("{} ({} tokens)", format_tokens(selected_tokens), selected_tokens),
                        Color32::from_rgb(26, 36, 56),
                        Color32::from_rgb(147, 197, 253),
                    );

                    let is_expanded = self.expanded_advanced.contains(spec.id);
                    let toggle_label = if is_expanded {
                        "Ocultar args"
                    } else {
                        "Args extra"
                    };
                    if ui.small_button(toggle_label).clicked() {
                        if is_expanded {
                            self.expanded_advanced.remove(spec.id);
                        } else {
                            self.expanded_advanced.insert(spec.id);
                        }
                    }
                });

                if self.expanded_advanced.contains(spec.id) {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Args ({context}):")
                                .size(11.5)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                        let mut extra = self.config.extra_args_for(spec.id).to_string();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut extra)
                                    .desired_width(340.0)
                                    .hint_text("Ej: --max-tokens {context}"),
                            )
                            .changed()
                        {
                            self.config
                                .set_extra_args(spec.id, spec.default_context, extra);
                            self.config_dirty = true;
                        }
                    });
                }

                ui.add_space(6.0);

                // Tres botones principales: Instalar, Actualizar, Lanzar
                ui.horizontal(|ui| {
                    let install_btn = egui::Button::new(
                        RichText::new("Instalar")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(37, 99, 235))
                    .min_size(Vec2::new(104.0, 30.0));
                    if ui
                        .add(install_btn)
                        .on_hover_text(spec.install_cmd())
                        .clicked()
                    {
                        self.trigger_action(spec, AgentAction::Install);
                    }

                    let update_fill = if installed {
                        Color32::from_rgb(13, 148, 136)
                    } else {
                        Color32::from_rgb(39, 46, 61)
                    };
                    let update_btn = egui::Button::new(
                        RichText::new("Actualizar")
                            .strong()
                            .color(if installed {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(100, 116, 139)
                            }),
                    )
                    .fill(update_fill)
                    .min_size(Vec2::new(104.0, 30.0));
                    if ui
                        .add_enabled(installed, update_btn)
                        .on_hover_text(spec.update_cmd())
                        .on_disabled_hover_text("Instala primero este agente para poder actualizarlo.")
                        .clicked()
                    {
                        self.trigger_action(spec, AgentAction::Update);
                    }

                    let launch_fill = if installed {
                        Color32::from_rgb(22, 163, 74)
                    } else {
                        Color32::from_rgb(39, 46, 61)
                    };
                    let launch_btn = egui::Button::new(
                        RichText::new("Lanzar")
                            .strong()
                            .color(if installed {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(100, 116, 139)
                            }),
                    )
                    .fill(launch_fill)
                    .min_size(Vec2::new(104.0, 30.0));
                    if ui
                        .add_enabled(installed, launch_btn)
                        .on_hover_text(format!(
                            "Comando: {}\n{}",
                            spec.launch_cmd, spec.context_note
                        ))
                        .on_disabled_hover_text("Agente no detectado. Pulsa Instalar o Redetectar.")
                        .clicked()
                    {
                        self.trigger_action(spec, AgentAction::Launch);
                    }
                });
            });
    }
}

impl eframe::App for AgentHubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.poll_scan(ctx);

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(15, 18, 25))
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                self.render_header(ui);
                ui.add_space(10.0);
                self.render_controls(ui);
            });

        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 15, 22))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 41, 56)))
                    .inner_margin(Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err)) = &self.feedback {
                        let color = if *is_err {
                            Color32::from_rgb(248, 113, 113)
                        } else {
                            Color32::from_rgb(148, 163, 184)
                        };
                        ui.label(RichText::new(msg).size(12.0).color(color));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(cfg_path) = AppConfig::config_path() {
                            ui.label(
                                RichText::new(format!("Config: {}", cfg_path.display()))
                                    .size(11.0)
                                    .color(Color32::from_rgb(71, 85, 105)),
                            );
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(15, 18, 25))
                    .inner_margin(Margin::symmetric(18, 10)),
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

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible.is_empty() {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("No hay agentes que coincidan con el filtro.")
                                        .color(Color32::from_rgb(148, 163, 184)),
                                );
                            });
                            return;
                        }

                        for spec in &visible {
                            self.render_agent_card(ui, spec);
                            ui.add_space(10.0);
                        }
                    });
            });

        self.persist_if_dirty();
    }
}

fn badge(ui: &mut egui::Ui, text: &str, fill: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}
