use crate::catalog::{
    AgentCategory, AgentSpec, CONTEXT_PRESETS, builtin_catalog, format_tokens, nearest_preset_index,
};
use crate::config::AppConfig;
use crate::detector::{AgentStatus, scan_catalog};
use crate::icons::LogoCache;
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
    logos: LogoCache,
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
            logos: LogoCache::default(),
            config,
            search: String::new(),
            status_filter: StatusFilter::All,
            category_filter: CategoryFilter::All,
            expanded_advanced: HashSet::new(),
            scan_rx: None,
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

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(12, 14, 19);
        visuals.window_fill = Color32::from_rgb(17, 20, 27);
        visuals.extreme_bg_color = Color32::from_rgb(9, 11, 16);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 22, 30);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(33, 39, 52));
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 29, 39);
        visuals.widgets.inactive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(38, 45, 60));
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(34, 41, 56);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = Color32::from_rgb(44, 53, 72);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = Color32::from_rgb(56, 132, 244);
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(147, 197, 253));

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(8.0, 3.0);
        style.spacing.slider_width = 110.0;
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
                        format!("{installed} de {total} agentes instalados."),
                        false,
                    ));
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
        let total = self.catalog.len();

        // Línea principal compacta: marca + filtros + estado + redetectar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Agent Hub")
                    .font(FontId::proportional(17.0))
                    .strong()
                    .color(Color32::from_rgb(241, 245, 249)),
            );

            ui.label(
                RichText::new(format!("{installed_count}/{total}"))
                    .size(11.5)
                    .monospace()
                    .color(Color32::from_rgb(110, 231, 183)),
            );

            ui.add_space(6.0);
            ui.separator();

            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Buscar agente...")
                    .desired_width(155.0),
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
                .width(102.0)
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
                let btn = if self.scanning { "..." } else { "Redetectar" };
                if ui
                    .add_enabled(!self.scanning, egui::Button::new(btn))
                    .clicked()
                {
                    self.start_scan();
                }
                if self.scanning {
                    ui.add(egui::Spinner::new().size(13.0));
                }

                // Carpeta de trabajo en la misma barra para ahorrar altura vertical
                let dir_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.config.working_dir)
                        .desired_width((ui.available_width() - 32.0).clamp(120.0, 290.0))
                        .hint_text("Carpeta de trabajo"),
                );
                if dir_resp.on_hover_text("Carpeta donde se abre la terminal al lanzar").changed() {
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

    fn render_agent_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, spec: &AgentSpec, width: f32) {
        let status = self.statuses.get(spec.id).cloned();
        let installed = status.as_ref().is_some_and(|s| s.installed);
        let version = status.as_ref().and_then(|s| s.version.clone());
        let exe_path = status
            .as_ref()
            .and_then(|s| s.executable.as_ref())
            .map(|p| p.to_string_lossy().into_owned());

        let border_color = if installed {
            Color32::from_rgb(35, 92, 66)
        } else {
            Color32::from_rgb(31, 37, 49)
        };

        let bg_color = if installed {
            Color32::from_rgb(18, 25, 29)
        } else {
            Color32::from_rgb(17, 20, 27)
        };

        egui::Frame::new()
            .fill(bg_color)
            .stroke(Stroke::new(1.0_f32, border_color))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(width - 22.0);
                ui.horizontal(|ui| {
                    // Imagen/logotipo cuadrado compacto
                    let logo_size = 38.0;
                    let texture_id = self.logos.get(ctx, spec.id).map(|t| t.id());
                    egui::Frame::new()
                        .fill(Color32::from_rgb(240, 243, 248))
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

                    ui.add_space(4.0);

                    // Bloque principal derecho: 3 líneas compactas
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;

                        // Línea 1: punto de estado + nombre + versión/categoría + enlaces
                        ui.horizontal(|ui| {
                            let dot_color = if installed {
                                Color32::from_rgb(52, 211, 153)
                            } else {
                                Color32::from_rgb(71, 85, 105)
                            };
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot_rect.center(), 3.2, dot_color);

                            ui.label(
                                RichText::new(spec.name)
                                    .size(13.5)
                                    .strong()
                                    .color(Color32::from_rgb(241, 245, 249)),
                            );

                            let meta = if installed {
                                version
                                    .as_deref()
                                    .map(|v| {
                                        let short: String = v.chars().take(18).collect();
                                        short
                                    })
                                    .unwrap_or_else(|| "instalado".to_string())
                            } else {
                                spec.category.label().to_string()
                            };
                            let meta_resp = ui.label(
                                RichText::new(meta)
                                    .size(10.5)
                                    .monospace()
                                    .color(Color32::from_rgb(100, 116, 139)),
                            );
                            if let Some(ref p) = exe_path {
                                meta_resp.on_hover_text(p);
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let is_expanded = self.expanded_advanced.contains(spec.id);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("args").size(10.0).color(if is_expanded {
                                                Color32::from_rgb(147, 197, 253)
                                            } else {
                                                Color32::from_rgb(100, 116, 139)
                                            }),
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
                                            RichText::new("GH")
                                                .size(10.0)
                                                .color(Color32::from_rgb(125, 145, 175)),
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
                                                    .color(Color32::from_rgb(125, 145, 175)),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(web)
                                        .clicked()
                                    {
                                        let _ = open::that(web);
                                    }
                                }
                            });
                        });

                        // Línea 2: descripción minimalista de una sola línea
                        ui.add(
                            egui::Label::new(
                                RichText::new(spec.description)
                                    .size(11.0)
                                    .color(Color32::from_rgb(138, 152, 174)),
                            )
                            .truncate(),
                        )
                        .on_hover_text(spec.description);

                        // Línea 3: slider de contexto + 3 botones en una sola fila
                        let current_tokens = self.config.context_for(spec.id, spec.default_context);
                        let mut preset_idx = nearest_preset_index(current_tokens);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;

                            let slider_w = (ui.available_width() - 238.0).clamp(64.0, 145.0);
                            ui.spacing_mut().slider_width = slider_w;

                            let slider =
                                egui::Slider::new(&mut preset_idx, 0..=(CONTEXT_PRESETS.len() - 1))
                                    .show_value(false)
                                    .trailing_fill(true);
                            if ui.add(slider).on_hover_text(spec.context_note).changed() {
                                let selected = CONTEXT_PRESETS[preset_idx];
                                self.config.set_context(spec.id, selected);
                                self.config_dirty = true;
                            }

                            let selected_tokens = CONTEXT_PRESETS[preset_idx];
                            ui.add_sized(
                                [36.0, 18.0],
                                egui::Label::new(
                                    RichText::new(format_tokens(selected_tokens))
                                        .size(10.8)
                                        .monospace()
                                        .strong()
                                        .color(Color32::from_rgb(147, 197, 253)),
                                ),
                            )
                            .on_hover_text(format!("{selected_tokens} tokens"));

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                let launch_btn = egui::Button::new(
                                    RichText::new("Lanzar")
                                        .size(11.0)
                                        .strong()
                                        .color(if installed {
                                            Color32::from_rgb(240, 253, 244)
                                        } else {
                                            Color32::from_rgb(90, 100, 118)
                                        }),
                                )
                                .fill(if installed {
                                    Color32::from_rgb(22, 128, 65)
                                } else {
                                    Color32::from_rgb(27, 32, 42)
                                })
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(56.0, 22.0));
                                if ui
                                    .add_enabled(installed, launch_btn)
                                    .on_hover_text(format!("{}\n{}", spec.launch_cmd, spec.context_note))
                                    .on_disabled_hover_text("No detectado")
                                    .clicked()
                                {
                                    self.trigger_action(spec, AgentAction::Launch);
                                }

                                let update_btn = egui::Button::new(
                                    RichText::new("Actualizar")
                                        .size(11.0)
                                        .color(if installed {
                                            Color32::from_rgb(204, 251, 241)
                                        } else {
                                            Color32::from_rgb(90, 100, 118)
                                        }),
                                )
                                .fill(if installed {
                                    Color32::from_rgb(19, 78, 74)
                                } else {
                                    Color32::from_rgb(27, 32, 42)
                                })
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(66.0, 22.0));
                                if ui
                                    .add_enabled(installed, update_btn)
                                    .on_hover_text(spec.update_cmd())
                                    .on_disabled_hover_text("Instala primero")
                                    .clicked()
                                {
                                    self.trigger_action(spec, AgentAction::Update);
                                }

                                let install_btn = egui::Button::new(
                                    RichText::new("Instalar")
                                        .size(11.0)
                                        .color(Color32::from_rgb(219, 234, 254)),
                                )
                                .fill(Color32::from_rgb(30, 64, 138))
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(56.0, 22.0));
                                if ui
                                    .add(install_btn)
                                    .on_hover_text(spec.install_cmd())
                                    .clicked()
                                {
                                    self.trigger_action(spec, AgentAction::Install);
                                }
                            });
                        });

                        // Args extra opcionales (solo cuando se expande)
                        if self.expanded_advanced.contains(spec.id) {
                            let mut extra = self.config.extra_args_for(spec.id).to_string();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut extra)
                                        .desired_width(ui.available_width())
                                        .hint_text("Args extra, ej: --max-tokens {context}"),
                                )
                                .changed()
                            {
                                self.config
                                    .set_extra_args(spec.id, spec.default_context, extra);
                                self.config_dirty = true;
                            }
                        }
                    });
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
                    .fill(Color32::from_rgb(14, 17, 23))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46)))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                self.render_toolbar(ui);
            });

        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(11, 13, 18))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(25, 30, 41)))
                    .inner_margin(Margin::symmetric(14, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err)) = &self.feedback {
                        let color = if *is_err {
                            Color32::from_rgb(248, 113, 113)
                        } else {
                            Color32::from_rgb(120, 134, 158)
                        };
                        ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(color)).truncate());
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 14, 19))
                    .inner_margin(Margin::symmetric(14, 10)),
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
                let gap = 8.0_f32;
                let cols: usize = if avail_w >= 1460.0 {
                    3
                } else if avail_w >= 880.0 {
                    2
                } else {
                    1
                };
                let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(320.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Sin agentes que coincidan con el filtro.")
                                        .size(12.5)
                                        .color(Color32::from_rgb(120, 134, 158)),
                                );
                            });
                            return;
                        }

                        for row in visible.chunks(cols) {
                            ui.horizontal(|ui| {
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
