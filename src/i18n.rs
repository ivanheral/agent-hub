use crate::catalog::AgentCategory;
use serde::{Deserialize, Serialize};

/// Idiomas soportados por la interfaz de Agent Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Es,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "ES",
            Self::En => "EN",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
        }
    }

    pub fn detect_system() -> Self {
        if let Some(locale) = system_locale_string() {
            return from_locale_tag(&locale);
        }
        Self::En
    }
}

/// Convierte una etiqueta de idioma del SO (`es-ES`, `es_MX.UTF-8`, `en-US`, etc.) en `Language`.
pub fn from_locale_tag(tag: &str) -> Language {
    let lower = tag.trim().to_ascii_lowercase();
    if lower.starts_with("es") {
        Language::Es
    } else {
        Language::En
    }
}

fn system_locale_string() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("C") {
                return Some(trimmed.to_string());
            }
        }
    }

    #[cfg(windows)]
    {
        if let Some(lang) = windows_ui_language() {
            return Some(lang);
        }
    }

    None
}

#[cfg(windows)]
fn windows_ui_language() -> Option<String> {
    // GetUserDefaultUILanguage devuelve un LANGID; el byte bajo (PRIMARYLANGID) 0x0A es español.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x03FF;
    match primary {
        0x0A => Some("es".to_string()),
        _ => Some("en".to_string()),
    }
}

/// Textos localizados de la interfaz.
pub struct Strings {
    pub lang: Language,
}

impl Strings {
    pub fn new(lang: Language) -> Self {
        Self { lang }
    }

    fn t<'a>(&self, es: &'a str, en: &'a str) -> &'a str {
        match self.lang {
            Language::Es => es,
            Language::En => en,
        }
    }

    pub fn scanning(&self) -> &'static str {
        match self.lang {
            Language::Es => "Escaneando agentes instalados...",
            Language::En => "Scanning installed agents...",
        }
    }

    pub fn scan_error(&self) -> &'static str {
        match self.lang {
            Language::Es => "Error al escanear los agentes.",
            Language::En => "Error scanning agents.",
        }
    }

    pub fn scan_checking(&self, installed: usize, total: usize) -> String {
        match self.lang {
            Language::Es => format!("{installed}/{total} instalados · comprobando actualizaciones..."),
            Language::En => format!("{installed}/{total} installed · checking for updates..."),
        }
    }

    pub fn scan_none(&self, total: usize) -> String {
        match self.lang {
            Language::Es => format!("0/{total} instalados."),
            Language::En => format!("0/{total} installed."),
        }
    }

    pub fn scan_done_outdated(&self, installed: usize, total: usize, outdated: usize) -> String {
        match self.lang {
            Language::Es => format!("{installed}/{total} instalados · {outdated} con actualización disponible"),
            Language::En => format!("{installed}/{total} installed · {outdated} update(s) available"),
        }
    }

    pub fn scan_done_ok(&self, installed: usize, total: usize) -> String {
        match self.lang {
            Language::Es => format!("{installed}/{total} instalados · todo al día"),
            Language::En => format!("{installed}/{total} installed · all up to date"),
        }
    }

    pub fn action_completed(&self, action: &str, name: &str) -> String {
        match self.lang {
            Language::Es => format!("{action} de {name} completado · redetectando..."),
            Language::En => format!("{action} for {name} completed · rescanning..."),
        }
    }

    pub fn action_failed(&self, action: &str, name: &str) -> String {
        match self.lang {
            Language::Es => format!("{action} de {name} finalizó con error · revisa la terminal."),
            Language::En => format!("{action} for {name} exited with an error · check the terminal."),
        }
    }

    pub fn pending_expired(&self, count: usize) -> String {
        match self.lang {
            Language::Es => format!("Se agotó la espera de {count} acción(es) en terminal. Pulsa refrescar si ya terminaron."),
            Language::En => format!("Stopped waiting for {count} terminal action(s). Click refresh if they finished."),
        }
    }

    pub fn action_label(&self, key: ActionKey) -> &'static str {
        match key {
            ActionKey::Install => self.t("Instalar", "Install"),
            ActionKey::Update => self.t("Actualizar", "Update"),
            ActionKey::Uninstall => self.t("Desinstalar", "Uninstall"),
            ActionKey::Launch => self.t("Lanzar", "Launch"),
        }
    }

    pub fn filter_all(&self, n: usize) -> String {
        format!("{} {n}", self.t("Todos", "All"))
    }

    pub fn filter_installed(&self, n: usize) -> String {
        format!("{} {n}", self.t("Activos", "Active"))
    }

    pub fn filter_updates(&self, n: usize) -> String {
        format!("{} {n}", self.t("Updates", "Updates"))
    }

    pub fn filter_missing(&self, n: usize) -> String {
        format!("{} {n}", self.t("Faltan", "Missing"))
    }

    pub fn tip_filter_updates(&self) -> &'static str {
        match self.lang {
            Language::Es => "Mostrar solo agentes con actualización disponible",
            Language::En => "Show only agents with an update available",
        }
    }

    pub fn update_all(&self, n: usize) -> String {
        match self.lang {
            Language::Es => format!("Actualizar ({n})"),
            Language::En => format!("Update all ({n})"),
        }
    }

    pub fn tip_update_all(&self) -> &'static str {
        match self.lang {
            Language::Es => "Abrir terminal de actualización para todos los agentes desactualizados",
            Language::En => "Open update terminals for all outdated agents",
        }
    }

    pub fn updating_all_started(&self, n: usize) -> String {
        match self.lang {
            Language::Es => format!("Actualizando {n} agente(s) en terminales externas..."),
            Language::En => format!("Updating {n} agent(s) in external terminals..."),
        }
    }

    pub fn category_all(&self) -> &'static str {
        match self.lang {
            Language::Es => "Todas",
            Language::En => "All",
        }
    }

    pub fn category_autonomous(&self) -> &'static str {
        match self.lang {
            Language::Es => "Autónomo",
            Language::En => "Autonomous",
        }
    }

    pub fn category_label(&self, cat: AgentCategory) -> &'static str {
        match cat {
            AgentCategory::CodingCli => "Coding CLI",
            AgentCategory::PersonalGateway => "Personal / Gateway",
            AgentCategory::Autonomous => self.category_autonomous(),
        }
    }

    pub fn sort_catalog(&self) -> &'static str {
        self.t("Catálogo", "Catalog")
    }

    pub fn sort_installed(&self) -> &'static str {
        self.t("Activos", "Active")
    }

    pub fn sort_outdated(&self) -> &'static str {
        self.t("Updates", "Updates")
    }

    pub fn sort_name(&self) -> &'static str {
        self.t("A-Z", "A-Z")
    }

    pub fn tip_sort(&self) -> &'static str {
        self.t("Orden de los agentes", "Agent sort order")
    }

    pub fn layout_label(&self) -> &'static str {
        self.t("Vista:", "View:")
    }

    pub fn layout_auto(&self) -> &'static str {
        self.t("Auto", "Auto")
    }

    pub fn layout_one(&self) -> &'static str {
        self.t("1 col", "1 col")
    }

    pub fn layout_two(&self) -> &'static str {
        self.t("2 col", "2 col")
    }

    pub fn tip_layout(&self) -> &'static str {
        self.t("Distribución en columnas", "Column layout")
    }

    pub fn search_hint(&self) -> &'static str {
        match self.lang {
            Language::Es => "Buscar (Ctrl+F)...",
            Language::En => "Search (Ctrl+F)...",
        }
    }

    pub fn tip_refresh(&self) -> &'static str {
        match self.lang {
            Language::Es => "Recargar agents.json, redetectar y comprobar actualizaciones (F5)",
            Language::En => "Reload agents.json, rescan, and check for updates (F5)",
        }
    }

    pub fn tip_scanning(&self) -> &'static str {
        match self.lang {
            Language::Es => "Escaneando y comprobando actualizaciones...",
            Language::En => "Scanning and checking for updates...",
        }
    }

    pub fn tip_folder(&self, dir: &str) -> String {
        match self.lang {
            Language::Es => format!("Opciones y carpeta de trabajo: {dir}"),
            Language::En => format!("Options and working folder: {dir}"),
        }
    }

    pub fn tip_ctx_label(&self) -> &'static str {
        match self.lang {
            Language::Es => "Contexto global aplicado a todos los agentes al pulsar Lanzar",
            Language::En => "Global context applied to all agents on Launch",
        }
    }

    pub fn tip_ctx_slider(&self) -> &'static str {
        match self.lang {
            Language::Es => "Sincroniza Pi, Hermes, OpenCode, Codex, Claude Code y Qwen al lanzar\nAdemás exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS",
            Language::En => "Syncs Pi, Hermes, OpenCode, Codex, Claude Code, and Qwen on launch\nAlso exports OLLAMA_CONTEXT_LENGTH, NUM_CTX, and AGENT_HUB_CONTEXT_TOKENS",
        }
    }

    pub fn sync_ctx_label(&self) -> &'static str {
        self.t("Sincronizar configs", "Sync configs")
    }

    pub fn tip_sync_ctx(&self) -> &'static str {
        match self.lang {
            Language::Es => "Actualizar automáticamente el contexto en los archivos de configuración de cada agente al lanzar (con copia .bak)",
            Language::En => "Automatically update context in each agent's config file on launch (with .bak backup)",
        }
    }

    pub fn global_ctx_changed(&self, formatted: &str, tokens: u64) -> String {
        match self.lang {
            Language::Es => format!("Contexto global: {formatted} ({tokens} tokens)"),
            Language::En => format!("Global context: {formatted} ({tokens} tokens)"),
        }
    }

    pub fn cwd_hint(&self) -> &'static str {
        match self.lang {
            Language::Es => "Carpeta donde se abrirá la terminal al lanzar",
            Language::En => "Folder where the terminal opens on launch",
        }
    }

    pub fn browse(&self) -> &'static str {
        match self.lang {
            Language::Es => "Examinar...",
            Language::En => "Browse...",
        }
    }

    pub fn tip_browse(&self) -> &'static str {
        match self.lang {
            Language::Es => "Abrir selector nativo de carpetas",
            Language::En => "Open native folder picker",
        }
    }

    pub fn cwd_selected(&self, dir: &str) -> String {
        match self.lang {
            Language::Es => format!("Carpeta de trabajo: {dir}"),
            Language::En => format!("Working folder: {dir}"),
        }
    }

    #[cfg(windows)]
    pub fn launch_in(&self) -> &'static str {
        match self.lang {
            Language::Es => "Shell:",
            Language::En => "Shell:",
        }
    }

    #[cfg(windows)]
    pub fn tip_pwsh(&self) -> &'static str {
        match self.lang {
            Language::Es => "Usar PowerShell (pwsh / powershell) para lanzar agentes",
            Language::En => "Use PowerShell (pwsh / powershell) to launch agents",
        }
    }

    #[cfg(windows)]
    pub fn tip_cmd(&self) -> &'static str {
        match self.lang {
            Language::Es => "Usar cmd.exe para lanzar agentes (Instalar/Actualizar usan PowerShell)",
            Language::En => "Use cmd.exe to launch agents (Install/Update use PowerShell)",
        }
    }

    pub fn tip_agents_json(&self) -> &'static str {
        match self.lang {
            Language::Es => "Abrir o crear catálogo externo de agentes personalizados",
            Language::En => "Open or create external custom agents catalog",
        }
    }

    pub fn editing_agents_json(&self, path: &str) -> String {
        match self.lang {
            Language::Es => format!("Editando {path} (pulsa refrescar al guardar)."),
            Language::En => format!("Editing {path} (click refresh after saving)."),
        }
    }

    pub fn tip_lang(&self) -> &'static str {
        match self.lang {
            Language::Es => "Idioma de la interfaz (auto-detectado del SO)",
            Language::En => "Interface language (auto-detected from OS)",
        }
    }

    pub fn tip_theme_dark(&self) -> &'static str {
        match self.lang {
            Language::Es => "Cambiar a tema oscuro",
            Language::En => "Switch to dark theme",
        }
    }

    pub fn tip_theme_light(&self) -> &'static str {
        match self.lang {
            Language::Es => "Cambiar a tema claro",
            Language::En => "Switch to light theme",
        }
    }

    pub fn dot_outdated(&self) -> &'static str {
        match self.lang {
            Language::Es => "Instalado · actualización disponible",
            Language::En => "Installed · update available",
        }
    }

    pub fn dot_installed(&self) -> &'static str {
        match self.lang {
            Language::Es => "Instalado",
            Language::En => "Installed",
        }
    }

    pub fn dot_missing(&self) -> &'static str {
        match self.lang {
            Language::Es => "No instalado",
            Language::En => "Not installed",
        }
    }

    pub fn up_to_date(&self, latest: &str) -> String {
        match self.lang {
            Language::Es => format!("Al día ({latest})"),
            Language::En => format!("Up to date ({latest})"),
        }
    }

    pub fn update_error(&self, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo comprobar actualización: {err}"),
            Language::En => format!("Could not check for updates: {err}"),
        }
    }

    pub fn self_update_available(&self, latest: &str) -> String {
        match self.lang {
            Language::Es => format!("Agent Hub v{latest}"),
            Language::En => format!("Agent Hub v{latest}"),
        }
    }

    pub fn tip_self_update(&self, latest: &str) -> String {
        match self.lang {
            Language::Es => format!("Nueva versión v{latest} disponible en GitHub Releases"),
            Language::En => format!("New version v{latest} available on GitHub Releases"),
        }
    }

    pub fn tip_launch(&self, ctx_label: &str, cmd: &str, note: &str) -> String {
        match self.lang {
            Language::Es => format!("Lanzar ({ctx_label})\n{cmd}\n{note}"),
            Language::En => format!("Launch ({ctx_label})\n{cmd}\n{note}"),
        }
    }

    pub fn tip_launch_disabled(&self) -> &'static str {
        match self.lang {
            Language::Es => "Lanzar (no detectado)",
            Language::En => "Launch (not detected)",
        }
    }

    pub fn tip_update_disabled(&self) -> &'static str {
        match self.lang {
            Language::Es => "Actualizar (instala primero)",
            Language::En => "Update (install first)",
        }
    }

    pub fn tip_update_available(&self, latest: &str, cmd: &str) -> String {
        match self.lang {
            Language::Es => format!("Actualizar a {latest}\n{cmd}"),
            Language::En => format!("Update to {latest}\n{cmd}"),
        }
    }

    pub fn tip_update(&self, cmd: &str) -> String {
        match self.lang {
            Language::Es => format!("Actualizar\n{cmd}"),
            Language::En => format!("Update\n{cmd}"),
        }
    }

    pub fn tip_install(&self, cmd: &str) -> String {
        match self.lang {
            Language::Es => format!("Instalar\n{cmd}"),
            Language::En => format!("Install\n{cmd}"),
        }
    }

    pub fn tip_already_installed(&self) -> &'static str {
        match self.lang {
            Language::Es => "Ya instalado",
            Language::En => "Already installed",
        }
    }

    pub fn tip_uninstall(&self, cmd: &str) -> String {
        match self.lang {
            Language::Es => format!("Desinstalar\n{cmd}"),
            Language::En => format!("Uninstall\n{cmd}"),
        }
    }

    pub fn tip_copy_cmd(&self) -> &'static str {
        self.t("Copiar comando", "Copy command")
    }

    pub fn copied_cmd(&self, cmd: &str) -> String {
        match self.lang {
            Language::Es => format!("Copiado al portapapeles: {cmd}"),
            Language::En => format!("Copied to clipboard: {cmd}"),
        }
    }

    pub fn confirm_uninstall_title(&self) -> &'static str {
        match self.lang {
            Language::Es => "Desinstalar agente",
            Language::En => "Uninstall agent",
        }
    }

    pub fn confirm_uninstall_body(&self, name: &str) -> String {
        match self.lang {
            Language::Es => format!("¿Quieres desinstalar {name}?"),
            Language::En => format!("Do you want to uninstall {name}?"),
        }
    }

    pub fn cancel(&self) -> &'static str {
        self.t("Cancelar", "Cancel")
    }

    pub fn tip_extra_args(&self) -> &'static str {
        match self.lang {
            Language::Es => "Argumentos extra ({context})",
            Language::En => "Extra arguments ({context})",
        }
    }

    pub fn extra_args_hint(&self) -> &'static str {
        match self.lang {
            Language::Es => "Args extra, ej: --max-tokens {context}",
            Language::En => "Extra args, e.g. --max-tokens {context}",
        }
    }

    pub fn tip_reset_args(&self) -> &'static str {
        self.t("Limpiar argumentos extra", "Clear extra arguments")
    }

    pub fn tip_web(&self, url: &str) -> String {
        match self.lang {
            Language::Es => format!("Web · {url}"),
            Language::En => format!("Website · {url}"),
        }
    }

    pub fn synced_note(&self, formatted: &str, file: &str, clamped: bool, backup: bool) -> String {
        let mut extra = String::new();
        if clamped {
            extra.push_str(self.t(" · output ajustado", " · output clamped"));
        }
        if backup {
            extra.push_str(self.t(" · .bak creado", " · .bak created"));
        }
        match self.lang {
            Language::Es => format!(" ({formatted} aplicado en {file}{extra})"),
            Language::En => format!(" ({formatted} applied to {file}{extra})"),
        }
    }

    pub fn sync_skipped_warn(&self, err: &str) -> String {
        match self.lang {
            Language::Es => format!(" · sync omitido ({err})"),
            Language::En => format!(" · sync skipped ({err})"),
        }
    }

    pub fn empty_filter(&self) -> &'static str {
        match self.lang {
            Language::Es => "Sin agentes que coincidan con el filtro.",
            Language::En => "No agents match the current filter.",
        }
    }

    pub fn config_corrupt_warning(&self, path: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("Config dañada en {path} (respaldada en .corrupt.bak): {err}"),
            Language::En => format!("Corrupt config at {path} (backed up to .corrupt.bak): {err}"),
        }
    }

    pub fn err_no_config_dir(&self) -> &'static str {
        self.t(
            "No se pudo determinar la carpeta de configuración.",
            "Could not determine configuration directory.",
        )
    }

    pub fn err_serialize_config(&self, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo serializar la configuración: {err}"),
            Language::En => format!("Could not serialize configuration: {err}"),
        }
    }

    pub fn err_save_config(&self, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo guardar {err}"),
            Language::En => format!("Could not save {err}"),
        }
    }

    pub fn err_read_file(&self, path: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo leer {path}: {err}"),
            Language::En => format!("Could not read {path}: {err}"),
        }
    }

    pub fn err_write_file(&self, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo escribir {err}"),
            Language::En => format!("Could not write {err}"),
        }
    }

    pub fn err_invalid_json(&self, label: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("JSON inválido en {label}: {err}"),
            Language::En => format!("Invalid JSON in {label}: {err}"),
        }
    }

    pub fn err_open(&self, target: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo abrir {target}: {err}"),
            Language::En => format!("Could not open {target}: {err}"),
        }
    }

    pub fn err_spawn_terminal(&self, term: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("No se pudo abrir {term}: {err}"),
            Language::En => format!("Could not open {term}: {err}"),
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn err_no_linux_terminal(&self) -> &'static str {
        self.t(
            "No se encontró un emulador de terminal compatible en Linux.",
            "No compatible Linux terminal emulator was found.",
        )
    }

    pub fn banner_text(&self, action: &str, name: &str, context_tokens: u64) -> String {
        match self.lang {
            Language::Es => format!("[Agent Hub] {action} -> {name} (contexto: {context_tokens} tokens)"),
            Language::En => format!("[Agent Hub] {action} -> {name} (context: {context_tokens} tokens)"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ActionKey {
    Install,
    Update,
    Uninstall,
    Launch,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_locale_tags() {
        assert_eq!(from_locale_tag("es-ES"), Language::Es);
        assert_eq!(from_locale_tag("es_MX.UTF-8"), Language::Es);
        assert_eq!(from_locale_tag("EN_US.UTF-8"), Language::En);
        assert_eq!(from_locale_tag("fr-FR"), Language::En);
    }

    #[test]
    fn system_detection_returns_supported_language() {
        let lang = Language::detect_system();
        assert!(matches!(lang, Language::Es | Language::En));
    }
}
