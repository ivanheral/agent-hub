use eframe::egui::Color32;

/// Escala tipográfica unificada del sistema visual Paper & Ink.
#[allow(dead_code)]
pub const FONT_MICRO: f32 = 9.5;
pub const FONT_CAPTION: f32 = 10.5;
pub const FONT_BODY: f32 = 12.0;
pub const FONT_TITLE: f32 = 13.0;
pub const FONT_BRAND: f32 = 14.8;

/// Paleta editorial minimalista "Paper & Ink": papel cálido, tinta carbón
/// y naranja técnico para señales de actualización o foco (con variante oscura).
#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color32,
    pub top_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub card_installed_border: Color32,
    pub card_outdated_bg: Color32,
    pub card_outdated_border: Color32,
    pub bar_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub surface_subtle: Color32,
    pub surface_subtle_border: Color32,
    pub surface_hover: Color32,
    pub input_bg: Color32,
    pub input_border: Color32,
    pub ctx_label: Color32,
    pub ctx_value: Color32,
    pub update_idle_fg: Color32,
    pub update_idle_border: Color32,
    pub warning_bg: Color32,
    pub warning_border: Color32,
    pub warning_fg: Color32,
    pub icon_fg: Color32,
    pub icon_active_bg: Color32,
    pub pill_idle_fg: Color32,
    pub pill_idle_hover: Color32,
    pub active_neutral_bg: Color32,
    pub active_neutral_fg: Color32,
    pub accent_blue: Color32,
    pub accent_green: Color32,
    pub accent_green_dot: Color32,
    pub accent_orange: Color32,
    pub accent_red: Color32,
    pub dot_missing: Color32,
    pub rail_track: Color32,
    pub rail_tick: Color32,
    pub modal_backdrop: Color32,
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    /// Papel hueso cálido, superficies blancas planas y tinta `#111110`.
    pub fn light() -> Self {
        let ink = Color32::from_rgb(17, 17, 16);
        let white = Color32::WHITE;
        Self {
            canvas: Color32::from_rgb(245, 245, 242),
            top_bg: white,
            card_bg: white,
            card_border: Color32::from_rgb(228, 228, 223),
            card_installed_border: Color32::from_rgb(214, 214, 208),
            card_outdated_bg: Color32::from_rgb(255, 253, 250),
            card_outdated_border: Color32::from_rgb(236, 196, 176),
            bar_border: Color32::from_rgb(226, 226, 220),
            text_primary: ink,
            text_secondary: Color32::from_rgb(94, 94, 89),
            text_muted: Color32::from_rgb(148, 148, 141),
            surface_subtle: Color32::from_rgb(242, 242, 238),
            surface_subtle_border: Color32::from_rgb(224, 224, 218),
            surface_hover: Color32::from_rgb(235, 235, 230),
            input_bg: Color32::from_rgb(245, 245, 242),
            input_border: Color32::from_rgb(222, 222, 216),
            ctx_label: Color32::from_rgb(94, 94, 89),
            ctx_value: ink,
            update_idle_fg: Color32::from_rgb(64, 64, 60),
            update_idle_border: Color32::from_rgb(214, 214, 208),
            warning_bg: Color32::from_rgb(254, 242, 242),
            warning_border: Color32::from_rgb(236, 190, 190),
            warning_fg: Color32::from_rgb(168, 30, 30),
            icon_fg: Color32::from_rgb(122, 122, 115),
            icon_active_bg: Color32::from_rgb(234, 234, 228),
            pill_idle_fg: Color32::from_rgb(94, 94, 89),
            pill_idle_hover: Color32::from_rgb(237, 237, 232),
            active_neutral_bg: ink,
            active_neutral_fg: white,
            accent_blue: ink,
            accent_green: Color32::from_rgb(22, 138, 66),
            accent_green_dot: Color32::from_rgb(22, 163, 74),
            accent_orange: Color32::from_rgb(217, 72, 15),
            accent_red: Color32::from_rgb(198, 40, 40),
            dot_missing: Color32::from_rgb(208, 208, 201),
            rail_track: Color32::from_rgb(220, 220, 213),
            rail_tick: Color32::from_rgb(196, 196, 189),
            modal_backdrop: Color32::from_rgba_unmultiplied(17, 17, 16, 86),
        }
    }

    /// Variante nocturna "Ink & Paper": carbón cálido, texto hueso y naranja técnico.
    pub fn dark() -> Self {
        let paper = Color32::from_rgb(236, 236, 231);
        let card = Color32::from_rgb(28, 28, 26);
        Self {
            canvas: Color32::from_rgb(20, 20, 19),
            top_bg: Color32::from_rgb(24, 24, 22),
            card_bg: card,
            card_border: Color32::from_rgb(46, 46, 42),
            card_installed_border: Color32::from_rgb(64, 64, 58),
            card_outdated_bg: Color32::from_rgb(36, 29, 24),
            card_outdated_border: Color32::from_rgb(118, 66, 40),
            bar_border: Color32::from_rgb(44, 44, 40),
            text_primary: paper,
            text_secondary: Color32::from_rgb(168, 168, 160),
            text_muted: Color32::from_rgb(118, 118, 111),
            surface_subtle: Color32::from_rgb(34, 34, 31),
            surface_subtle_border: Color32::from_rgb(50, 50, 46),
            surface_hover: Color32::from_rgb(44, 44, 40),
            input_bg: Color32::from_rgb(20, 20, 19),
            input_border: Color32::from_rgb(54, 54, 49),
            ctx_label: Color32::from_rgb(168, 168, 160),
            ctx_value: paper,
            update_idle_fg: Color32::from_rgb(200, 200, 192),
            update_idle_border: Color32::from_rgb(62, 62, 57),
            warning_bg: Color32::from_rgb(48, 24, 24),
            warning_border: Color32::from_rgb(122, 48, 48),
            warning_fg: Color32::from_rgb(248, 178, 178),
            icon_fg: Color32::from_rgb(154, 154, 146),
            icon_active_bg: Color32::from_rgb(52, 52, 47),
            pill_idle_fg: Color32::from_rgb(168, 168, 160),
            pill_idle_hover: Color32::from_rgb(40, 40, 36),
            active_neutral_bg: paper,
            active_neutral_fg: Color32::from_rgb(18, 18, 16),
            accent_blue: paper,
            accent_green: Color32::from_rgb(64, 196, 114),
            accent_green_dot: Color32::from_rgb(56, 196, 108),
            accent_orange: Color32::from_rgb(240, 100, 42),
            accent_red: Color32::from_rgb(235, 92, 92),
            dot_missing: Color32::from_rgb(76, 76, 70),
            rail_track: Color32::from_rgb(56, 56, 50),
            rail_tick: Color32::from_rgb(80, 80, 73),
            modal_backdrop: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
        }
    }
}
