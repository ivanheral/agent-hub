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
        system_locale_string()
            .as_deref()
            .map(from_locale_tag)
            .unwrap_or(Self::En)
    }
}

/// Convierte una etiqueta de idioma del SO (`es-ES`, `es_MX.UTF-8`, `en-US`, etc.) en `Language`.
pub fn from_locale_tag(tag: &str) -> Language {
    if tag.trim().to_ascii_lowercase().starts_with("es") {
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
        windows_ui_language()
    }
    #[cfg(not(windows))]
    None
}

#[cfg(windows)]
fn windows_ui_language() -> Option<String> {
    // GetUserDefaultUILanguage devuelve un LANGID; PRIMARYLANGID 0x0A es español.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let primary = unsafe { GetUserDefaultUILanguage() } & 0x03FF;
    Some(if primary == 0x0A { "es" } else { "en" }.to_string())
}

/// Declara cadenas estáticas localizadas evitando bloques `match` repetitivos.
macro_rules! static_str {
    ($($name:ident => ($es:expr, $en:expr);)*) => {
        $(
            pub fn $name(&self) -> &'static str {
                self.t($es, $en)
            }
        )*
    };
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

    static_str! {
        scanning => ("Escaneando agentes instalados...", "Scanning installed agents...");
        scan_error => ("Error al escanear los agentes.", "Error scanning agents.");
        tip_filter_updates => ("Mostrar solo agentes con actualización disponible", "Show only agents with an update available");
        tip_update_all => ("Abrir terminal de actualización para todos los agentes desactualizados", "Open update terminals for all outdated agents");
        category_all => ("Todas", "All");
        category_autonomous => ("Autónomo", "Autonomous");
        sort_catalog => ("Catálogo", "Catalog");
        sort_installed => ("Activos", "Active");
        sort_outdated => ("Updates", "Updates");
        sort_name => ("A-Z", "A-Z");
        tip_sort => ("Orden de los agentes", "Agent sort order");
        layout_label => ("Vista:", "View:");
        layout_auto => ("Auto", "Auto");
        layout_one => ("1 col", "1 col");
        layout_two => ("2 col", "2 col");
        tip_layout => ("Distribución en columnas", "Column layout");
        search_hint => ("Buscar (Ctrl+F)...", "Search (Ctrl+F)...");
        tip_refresh => ("Recargar agents.json, redetectar y comprobar actualizaciones (F5)", "Reload agents.json, rescan, and check for updates (F5)");
        tip_scanning => ("Escaneando y comprobando actualizaciones...", "Scanning and checking for updates...");
        tip_ctx_label => ("Contexto global aplicado a todos los agentes al pulsar Lanzar", "Global context applied to all agents on Launch");
        tip_ctx_slider => (
            "Sincroniza Pi, Hermes, OpenCode, Codex, Claude Code y Qwen al lanzar\nAdemás exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS",
            "Syncs Pi, Hermes, OpenCode, Codex, Claude Code, and Qwen on launch\nAlso exports OLLAMA_CONTEXT_LENGTH, NUM_CTX, and AGENT_HUB_CONTEXT_TOKENS"
        );
        sync_ctx_label => ("Sincronizar configs", "Sync configs");
        tip_sync_ctx => (
            "Actualizar automáticamente el contexto en los archivos de configuración de cada agente al lanzar (con copia .bak)",
            "Automatically update context in each agent's config file on launch (with .bak backup)"
        );
        cwd_hint => ("Carpeta donde se abrirá la terminal al lanzar", "Folder where the terminal opens on launch");
        browse => ("Examinar...", "Browse...");
        tip_browse => ("Abrir selector nativo de carpetas", "Open native folder picker");
        tip_agents_json => ("Abrir o crear catálogo externo de agentes personalizados", "Open or create external custom agents catalog");
        tip_lang => ("Idioma de la interfaz (auto-detectado del SO)", "Interface language (auto-detected from OS)");
        tip_theme_dark => ("Cambiar a tema oscuro", "Switch to dark theme");
        tip_theme_light => ("Cambiar a tema claro", "Switch to light theme");
        dot_outdated => ("Instalado · actualización disponible", "Installed · update available");
        dot_installed => ("Instalado", "Installed");
        dot_missing => ("No instalado", "Not installed");
        tip_launch_disabled => ("Lanzar (no detectado)", "Launch (not detected)");
        tip_update_disabled => ("Actualizar (instala primero)", "Update (install first)");
        tip_already_installed => ("Ya instalado", "Already installed");
        tip_copy_cmd => ("Copiar comando", "Copy command");
        confirm_uninstall_title => ("Desinstalar agente", "Uninstall agent");
        cancel => ("Cancelar", "Cancel");
        tip_extra_args => ("Argumentos extra ({context})", "Extra arguments ({context})");
        extra_args_hint => ("Args extra, ej: --max-tokens {context}", "Extra args, e.g. --max-tokens {context}");
        tip_reset_args => ("Limpiar argumentos extra", "Clear extra arguments");
        empty_filter => ("Sin agentes que coincidan con el filtro.", "No agents match the current filter.");
        err_no_config_dir => ("No se pudo determinar la carpeta de configuración.", "Could not determine configuration directory.");
        tab_agents => ("Agentes", "Agents");
        tab_mcps => ("MCPs", "MCPs");
        mcp_sub_installed => ("Instalados", "Installed");
        mcp_sub_discover => ("Buscar", "Discover");
        mcp_manual_btn => ("+ Manual", "+ Manual");
        mcp_tip_manual => ("Añadir un servidor MCP manualmente (stdio / HTTP / SSE)", "Add an MCP server manually (stdio / HTTP / SSE)");
        mcp_search_hint => ("Buscar MCP (ej. github, sql, playwright)...", "Search MCP (e.g. github, sql, playwright)...");
        mcp_search_btn => ("Buscar", "Search");
        mcp_include_npm => ("Incluir npm", "Include npm");
        mcp_tip_include_npm => ("Ampliar la búsqueda remota con paquetes de npm", "Expand remote search with npm packages");
        mcp_source_curated => ("Popular", "Popular");
        mcp_source_registry => ("Registry", "Registry");
        mcp_source_npm => ("npm", "npm");
        mcp_filter_all_sources => ("Todos", "All");
        mcp_filter_agent_all => ("Todos", "All");
        mcp_tip_refresh => ("Reescanear configuraciones MCP de los 12 agentes", "Rescan MCP configs across all 12 agents");
        mcp_tip_open_config => ("Abrir archivo de configuración MCP", "Open MCP configuration file");
        mcp_no_servers_agent => ("Sin MCPs configurados todavía.", "No MCP servers configured yet.");
        mcp_no_servers_all => ("No se encontraron MCPs configurados en los agentes seleccionados.", "No configured MCP servers found for the selected agents.");
        mcp_config_missing => ("El archivo aún no existe (se creará al instalar).", "Config file does not exist yet (created on install).");
        mcp_install_btn => ("Instalar", "Install");
        mcp_manage_btn => ("Gestionar", "Manage");
        mcp_edit_tip => ("Editar o sincronizar en varios agentes", "Edit or sync across multiple agents");
        mcp_remove_tip => ("Quitar MCP de este agente", "Remove MCP from this agent");
        mcp_confirm_remove_title => ("Quitar servidor MCP", "Remove MCP server");
        mcp_remove_action => ("Quitar", "Remove");
        mcp_modal_install_title => ("Instalar servidor MCP", "Install MCP server");
        mcp_modal_edit_title => ("Editar / sincronizar MCP", "Edit / sync MCP");
        mcp_modal_manual_title => ("Añadir MCP manual", "Add manual MCP");
        mcp_field_id => ("ID / nombre:", "ID / name:");
        mcp_field_transport => ("Transporte:", "Transport:");
        mcp_field_command => ("Comando:", "Command:");
        mcp_field_args => ("Args:", "Args:");
        mcp_field_url => ("URL:", "URL:");
        mcp_field_env => ("Variables de entorno", "Environment variables");
        mcp_field_headers => ("Cabeceras HTTP", "HTTP headers");
        mcp_add_kv => ("+ Variable", "+ Variable");
        mcp_kv_key_hint => ("CLAVE", "KEY");
        mcp_kv_val_hint => ("valor", "value");
        mcp_target_agents => ("Agentes destino", "Target agents");
        mcp_select_detected => ("Detectados", "Detected");
        mcp_select_all => ("Todos", "All");
        mcp_select_none => ("Ninguno", "None");
        mcp_save_apply => ("Aplicar", "Apply");
        mcp_empty_search => ("Sin resultados MCP para esta búsqueda.", "No MCP results match this search.");
        mcp_searching => ("Buscando en MCP Registry...", "Searching MCP Registry...");
        mcp_err_empty_id => ("Indica un nombre/ID válido para el MCP.", "Enter a valid MCP name/ID.");
        mcp_err_empty_cmd => ("Indica el comando del servidor stdio.", "Enter the stdio server command.");
        mcp_err_empty_url => ("Indica una URL válida para el servidor remoto.", "Enter a valid URL for the remote server.");
        mcp_err_no_agents => ("Selecciona al menos un agente destino (o mantén alguno previo para quitar).", "Select at least one target agent.");
        mcp_toggle_secrets => ("Mostrar/ocultar secretos", "Show/hide secrets");
        mcp_installed_badge => ("Instalado", "Installed");
        mcp_detected_short => ("activo", "active");
        mcp_tip_card_btn => ("Gestionar MCPs de este agente", "Manage MCPs for this agent");
    }

    #[cfg(windows)]
    static_str! {
        launch_in => ("Shell:", "Shell:");
        tip_pwsh => ("Usar PowerShell (pwsh / powershell) para lanzar agentes", "Use PowerShell (pwsh / powershell) to launch agents");
        tip_cmd => ("Usar cmd.exe para lanzar agentes (Instalar/Actualizar usan PowerShell)", "Use cmd.exe to launch agents (Install/Update use PowerShell)");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn err_no_linux_terminal(&self) -> &'static str {
        self.t(
            "No se encontró un emulador de terminal compatible en Linux.",
            "No compatible Linux terminal emulator was found.",
        )
    }

    pub fn scan_checking(&self, installed: usize, total: usize) -> String {
        match self.lang {
            Language::Es => {
                format!("{installed}/{total} instalados · comprobando actualizaciones...")
            }
            Language::En => format!("{installed}/{total} installed · checking for updates..."),
        }
    }

    pub fn scan_none(&self, total: usize) -> String {
        format!("0/{total} {}.", self.t("instalados", "installed"))
    }

    pub fn scan_done_outdated(&self, installed: usize, total: usize, outdated: usize) -> String {
        match self.lang {
            Language::Es => {
                format!("{installed}/{total} instalados · {outdated} con actualización disponible")
            }
            Language::En => {
                format!("{installed}/{total} installed · {outdated} update(s) available")
            }
        }
    }

    pub fn scan_done_ok(&self, installed: usize, total: usize) -> String {
        format!(
            "{installed}/{total} {}",
            self.t("instalados · todo al día", "installed · all up to date")
        )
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
            Language::En => {
                format!("{action} for {name} exited with an error · check the terminal.")
            }
        }
    }

    pub fn pending_expired(&self, count: usize) -> String {
        match self.lang {
            Language::Es => format!(
                "Se agotó la espera de {count} acción(es) en terminal. Pulsa refrescar si ya terminaron."
            ),
            Language::En => format!(
                "Stopped waiting for {count} terminal action(s). Click refresh if they finished."
            ),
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
        format!("Updates {n}")
    }

    pub fn filter_missing(&self, n: usize) -> String {
        format!("{} {n}", self.t("Faltan", "Missing"))
    }

    pub fn update_all(&self, n: usize) -> String {
        format!("{} ({n})", self.t("Actualizar", "Update all"))
    }

    pub fn updating_all_started(&self, n: usize) -> String {
        match self.lang {
            Language::Es => format!("Actualizando {n} agente(s) en terminales externas..."),
            Language::En => format!("Updating {n} agent(s) in external terminals..."),
        }
    }

    pub fn category_label(&self, cat: AgentCategory) -> &'static str {
        match cat {
            AgentCategory::CodingCli => "Coding CLI",
            AgentCategory::PersonalGateway => "Personal / Gateway",
            AgentCategory::Autonomous => self.category_autonomous(),
        }
    }

    pub fn tip_folder(&self, dir: &str) -> String {
        format!(
            "{}: {dir}",
            self.t(
                "Opciones y carpeta de trabajo",
                "Options and working folder"
            )
        )
    }

    pub fn global_ctx_changed(&self, formatted: &str, tokens: u64) -> String {
        format!(
            "{}: {formatted} ({tokens} tokens)",
            self.t("Contexto global", "Global context")
        )
    }

    pub fn cwd_selected(&self, dir: &str) -> String {
        format!("{}: {dir}", self.t("Carpeta de trabajo", "Working folder"))
    }

    pub fn editing_agents_json(&self, path: &str) -> String {
        match self.lang {
            Language::Es => format!("Editando {path} (pulsa refrescar al guardar)."),
            Language::En => format!("Editing {path} (click refresh after saving)."),
        }
    }

    pub fn up_to_date(&self, latest: &str) -> String {
        format!("{} ({latest})", self.t("Al día", "Up to date"))
    }

    pub fn update_error(&self, err: &str) -> String {
        format!(
            "{}: {err}",
            self.t(
                "No se pudo comprobar actualización",
                "Could not check for updates"
            )
        )
    }

    pub fn self_update_available(&self, latest: &str) -> String {
        format!("Agent Hub v{latest}")
    }

    pub fn tip_self_update(&self, latest: &str) -> String {
        match self.lang {
            Language::Es => format!("Nueva versión v{latest} disponible en GitHub Releases"),
            Language::En => format!("New version v{latest} available on GitHub Releases"),
        }
    }

    pub fn tip_launch(&self, ctx_label: &str, cmd: &str, note: &str) -> String {
        format!(
            "{} ({ctx_label})\n{cmd}\n{note}",
            self.t("Lanzar", "Launch")
        )
    }

    pub fn tip_update_available(&self, latest: &str, cmd: &str) -> String {
        format!("{} {latest}\n{cmd}", self.t("Actualizar a", "Update to"))
    }

    pub fn tip_update(&self, cmd: &str) -> String {
        format!("{}\n{cmd}", self.t("Actualizar", "Update"))
    }

    pub fn tip_install(&self, cmd: &str) -> String {
        format!("{}\n{cmd}", self.t("Instalar", "Install"))
    }

    pub fn tip_uninstall(&self, cmd: &str) -> String {
        format!("{}\n{cmd}", self.t("Desinstalar", "Uninstall"))
    }

    pub fn copied_cmd(&self, cmd: &str) -> String {
        format!(
            "{}: {cmd}",
            self.t("Copiado al portapapeles", "Copied to clipboard")
        )
    }

    pub fn confirm_uninstall_body(&self, name: &str) -> String {
        match self.lang {
            Language::Es => format!("¿Quieres desinstalar {name}?"),
            Language::En => format!("Do you want to uninstall {name}?"),
        }
    }

    pub fn mcp_confirm_remove_body(&self, server: &str, agent: &str) -> String {
        match self.lang {
            Language::Es => format!("¿Quieres quitar el MCP '{server}' de {agent}?"),
            Language::En => format!("Remove MCP '{server}' from {agent}?"),
        }
    }

    pub fn mcp_applied_summary(
        &self,
        server: &str,
        installed_on: &[String],
        removed_from: &[String],
        errors: &[String],
    ) -> String {
        let mut parts = Vec::new();
        if !installed_on.is_empty() {
            parts.push(match self.lang {
                Language::Es => format!("'{server}' guardado en {}", installed_on.join(", ")),
                Language::En => format!("'{server}' saved to {}", installed_on.join(", ")),
            });
        }
        if !removed_from.is_empty() {
            parts.push(match self.lang {
                Language::Es => format!("quitado de {}", removed_from.join(", ")),
                Language::En => format!("removed from {}", removed_from.join(", ")),
            });
        }
        if !errors.is_empty() {
            parts.push(match self.lang {
                Language::Es => format!("errores: {}", errors.join(" | ")),
                Language::En => format!("errors: {}", errors.join(" | ")),
            });
        }
        if parts.is_empty() {
            self.t("Sin cambios MCP.", "No MCP changes.").to_string()
        } else {
            parts.join(" · ")
        }
    }

    pub fn mcp_removed_msg(&self, server: &str, agent: &str) -> String {
        match self.lang {
            Language::Es => format!("MCP '{server}' quitado de {agent} (backup .bak preservado)."),
            Language::En => format!("MCP '{server}' removed from {agent} (.bak backup preserved)."),
        }
    }

    pub fn mcp_search_done(&self, count: usize, warnings: &[String]) -> String {
        let base = match self.lang {
            Language::Es => format!("{count} MCP(s) encontrados en remoto"),
            Language::En => format!("{count} remote MCP(s) found"),
        };
        if warnings.is_empty() {
            base
        } else {
            format!("{base} · {}", warnings.join(" | "))
        }
    }

    pub fn mcp_card_tooltip(&self, count: usize, agent: &str) -> String {
        match self.lang {
            Language::Es => format!("MCPs en {agent}: {count} · clic para gestionar"),
            Language::En => format!("MCPs in {agent}: {count} · click to manage"),
        }
    }

    pub fn mcp_required_note(&self, desc: &str) -> String {
        if desc.trim().is_empty() {
            self.t("Requerida", "Required").to_string()
        } else {
            format!("{desc} ({})", self.t("requerida", "required"))
        }
    }

    pub fn tip_web(&self, url: &str) -> String {
        format!("{} · {url}", self.t("Web", "Website"))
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
        format!(" · {} ({err})", self.t("sync omitido", "sync skipped"))
    }

    pub fn config_corrupt_warning(&self, path: &str, err: &str) -> String {
        match self.lang {
            Language::Es => format!("Config dañada en {path} (respaldada en .corrupt.bak): {err}"),
            Language::En => format!("Corrupt config at {path} (backed up to .corrupt.bak): {err}"),
        }
    }

    pub fn err_serialize_config(&self, err: &str) -> String {
        format!(
            "{}: {err}",
            self.t(
                "No se pudo serializar la configuración",
                "Could not serialize configuration"
            )
        )
    }

    pub fn err_save_config(&self, err: &str) -> String {
        format!("{} {err}", self.t("No se pudo guardar", "Could not save"))
    }

    pub fn err_read_file(&self, path: &str, err: &str) -> String {
        format!(
            "{} {path}: {err}",
            self.t("No se pudo leer", "Could not read")
        )
    }

    pub fn err_write_file(&self, err: &str) -> String {
        format!("{} {err}", self.t("No se pudo escribir", "Could not write"))
    }

    pub fn err_invalid_json(&self, label: &str, err: &str) -> String {
        format!(
            "{} {label}: {err}",
            self.t("JSON inválido en", "Invalid JSON in")
        )
    }

    pub fn err_open(&self, target: &str, err: &str) -> String {
        format!(
            "{} {target}: {err}",
            self.t("No se pudo abrir", "Could not open")
        )
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub fn err_spawn_terminal(&self, term: &str, err: &str) -> String {
        format!(
            "{} {term}: {err}",
            self.t("No se pudo abrir", "Could not open")
        )
    }

    pub fn banner_text(&self, action: &str, name: &str, context_tokens: u64) -> String {
        format!(
            "[Agent Hub] {action} -> {name} ({}: {context_tokens} tokens)",
            self.t("contexto", "context")
        )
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
