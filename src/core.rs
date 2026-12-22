//! Núcleo puro de RH Salud: sin interfaz, sin red y sin datos reales.
//!
//! Reglas que este módulo protege desde el primer día:
//! - El dinero se maneja en centavos enteros, nunca en flotantes.
//! - El carnet de identidad (CI) se guarda como texto, nunca como número.
//! - Las reglas de auditoría devuelven hallazgos explicables, no solo conteos.
//! - Los datos incluidos aquí son 100 % ficticios para demostración.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

pub const ACTIVE_MONTH: &str = "Febrero 2026";
pub const PREV_MONTH: &str = "Enero 2026";

/// Formatea centavos enteros como importe con dos decimales y separador de miles.
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    let whole_str = whole.to_string();
    let mut grouped = String::new();
    for (i, ch) in whole_str.chars().enumerate() {
        if i > 0 && (whole_str.len() - i).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(ch);
    }
    format!("{sign}{grouped}.{frac:02}")
}

/// Convierte un texto decimal opcional (ej. "4500.50" o "4 500") a centavos enteros.
pub fn parse_cents(input: &str) -> Option<i64> {
    let cleaned = input.trim().replace(' ', "").replace(',', ".");
    if cleaned.is_empty() {
        return None;
    }
    if cleaned.starts_with('-') {
        return None;
    }
    let mut parts = cleaned.split('.');
    let whole_str = parts.next()?;
    let frac_str = parts.next();
    if parts.next().is_some() {
        return None;
    }
    if whole_str.is_empty() || !whole_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let whole: i64 = whole_str.parse().ok()?;
    let frac: i64 = match frac_str {
        None | Some("") => 0,
        Some(f) if f.len() == 1 && f.chars().all(|c| c.is_ascii_digit()) => {
            f.parse::<i64>().ok()? * 10
        }
        Some(f) if f.len() == 2 && f.chars().all(|c| c.is_ascii_digit()) => {
            f.parse::<i64>().ok()?
        }
        _ => return None,
    };
    whole.checked_mul(100)?.checked_add(frac)
}

/// Un hallazgo de auditoría listo para mostrarse en lenguaje llano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "ERROR",
            Severity::Warning => "AVISO",
        }
    }
}

/// Detecta CI repetidos entre trabajadores activos.
/// Un CI vacío no cuenta como duplicado: eso es otro hallazgo.
pub fn duplicate_ci_findings(cis: &[&str]) -> Vec<AuditFinding> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for ci in cis {
        let ci = ci.trim();
        if !ci.is_empty() {
            *counts.entry(ci).or_insert(0) += 1;
        }
    }
    let mut findings: Vec<AuditFinding> = counts
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(ci, n)| AuditFinding {
            rule: "ci-duplicado",
            severity: Severity::Error,
            message: format!("El CI {ci} aparece {n} veces en la plantilla activa."),
        })
        .collect();
    findings.sort_by(|a, b| a.message.cmp(&b.message));
    findings
}

/// Valida la forma básica de un CI cubano: 11 dígitos.
pub fn ci_shape_ok(ci: &str) -> bool {
    let ci = ci.trim();
    ci.len() == 11 && ci.chars().all(|c| c.is_ascii_digit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Reader,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Administrador",
            Role::Reader => "Solo lectura",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UserAccount {
    pub username: String,
    pub display_name: String,
    pub password_demo: String,
    pub role: Role,
    pub can_export: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Dashboard = 0,
    Plantilla = 1,
    Auditoria = 2,
    Comparativo = 3,
    Escalas = 4,
    ImportarExportar = 5,
    Usuarios = 6,
    Ajustes = 7,
}

impl NavPage {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => NavPage::Plantilla,
            2 => NavPage::Auditoria,
            3 => NavPage::Comparativo,
            4 => NavPage::Escalas,
            5 => NavPage::ImportarExportar,
            6 => NavPage::Usuarios,
            7 => NavPage::Ajustes,
            _ => NavPage::Dashboard,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            NavPage::Dashboard => "Dashboard ejecutivo",
            NavPage::Plantilla => "Plantilla / Nómina",
            NavPage::Auditoria => "Auditoría de calidad",
            NavPage::Comparativo => "Comparativo mensual",
            NavPage::Escalas => "Escalas salariales IV–XXV",
            NavPage::ImportarExportar => "Importar / Exportar",
            NavPage::Usuarios => "Usuarios y permisos",
            NavPage::Ajustes => "Ajustes y apariencia",
        }
    }
}

/// Determina si un rol puede ver una pantalla en la barra lateral y acceder a ella.
pub fn can_access_page(role: Role, page: NavPage) -> bool {
    match (role, page) {
        (Role::Admin, _) => true,
        (Role::Reader, NavPage::ImportarExportar | NavPage::Usuarios) => false,
        (Role::Reader, _) => true,
    }
}

/// Determina si el usuario activo puede ejecutar la exportación de demostración.
pub fn can_user_export(user: &UserAccount) -> bool {
    match user.role {
        Role::Admin => true,
        Role::Reader => user.can_export,
    }
}

/// Determina si el usuario activo puede crear trabajadores nuevos.
pub fn can_user_add_worker(user: &UserAccount) -> bool {
    user.role == Role::Admin
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light = 0,
    Dark = 1,
    Auto = 2,
}

impl ThemeMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            0 => ThemeMode::Light,
            1 => ThemeMode::Dark,
            _ => ThemeMode::Auto,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            ThemeMode::Light => "claro",
            ThemeMode::Dark => "oscuro",
            ThemeMode::Auto => "auto",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "claro" => ThemeMode::Light,
            "oscuro" => ThemeMode::Dark,
            _ => ThemeMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    System = 0,
    SaludGreen = 1,
    Blue = 2,
    Teal = 3,
    Violet = 4,
    Amber = 5,
}

impl AccentPreset {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => AccentPreset::SaludGreen,
            2 => AccentPreset::Blue,
            3 => AccentPreset::Teal,
            4 => AccentPreset::Violet,
            5 => AccentPreset::Amber,
            _ => AccentPreset::System,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            AccentPreset::System => "sistema",
            AccentPreset::SaludGreen => "verde",
            AccentPreset::Blue => "azul",
            AccentPreset::Teal => "teal",
            AccentPreset::Violet => "violeta",
            AccentPreset::Amber => "ambar",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "verde" => AccentPreset::SaludGreen,
            "azul" => AccentPreset::Blue,
            "teal" => AccentPreset::Teal,
            "violeta" => AccentPreset::Violet,
            "ambar" => AccentPreset::Amber,
            _ => AccentPreset::System,
        }
    }

    pub fn rgb(self, system_rgb: Option<(u8, u8, u8)>) -> (u8, u8, u8) {
        match self {
            AccentPreset::System => system_rgb.unwrap_or((23, 122, 82)),
            AccentPreset::SaludGreen => (23, 122, 82),
            AccentPreset::Blue => (0, 103, 192),
            AccentPreset::Teal => (15, 123, 120),
            AccentPreset::Violet => (107, 79, 187),
            AccentPreset::Amber => (184, 110, 0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AccentPreset::System => "Sistema",
            AccentPreset::SaludGreen => "Verde salud",
            AccentPreset::Blue => "Azul",
            AccentPreset::Teal => "Teal",
            AccentPreset::Violet => "Violeta",
            AccentPreset::Amber => "Ámbar",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityMode {
    Comfortable = 0,
    Compact = 1,
}

impl DensityMode {
    pub fn from_index(idx: i32) -> Self {
        if idx == 1 {
            DensityMode::Compact
        } else {
            DensityMode::Comfortable
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            DensityMode::Comfortable => "comoda",
            DensityMode::Compact => "compacta",
        }
    }

    pub fn from_key(key: &str) -> Self {
        if key.trim() == "compacta" {
            DensityMode::Compact
        } else {
            DensityMode::Comfortable
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextScale {
    Normal = 0,
    Large = 1,
}

impl TextScale {
    pub fn from_index(idx: i32) -> Self {
        if idx == 1 {
            TextScale::Large
        } else {
            TextScale::Normal
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            TextScale::Normal => "normal",
            TextScale::Large => "grande",
        }
    }

    pub fn from_key(key: &str) -> Self {
        if key.trim() == "grande" {
            TextScale::Large
        } else {
            TextScale::Normal
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub density: DensityMode,
    pub text_scale: TextScale,
    pub reduce_transparency: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Auto,
            accent: AccentPreset::System,
            density: DensityMode::Comfortable,
            text_scale: TextScale::Normal,
            reduce_transparency: false,
        }
    }
}

impl Preferences {
    pub fn to_conf(&self) -> String {
        format!(
            "theme={}\naccent={}\ndensity={}\ntext_scale={}\nreduce_transparency={}\n",
            self.theme.as_key(),
            self.accent.as_key(),
            self.density.as_key(),
            self.text_scale.as_key(),
            self.reduce_transparency,
        )
    }

    pub fn from_conf(text: &str) -> Self {
        let mut prefs = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "theme" => prefs.theme = ThemeMode::from_key(v),
                "accent" => prefs.accent = AccentPreset::from_key(v),
                "density" => prefs.density = DensityMode::from_key(v),
                "text_scale" => prefs.text_scale = TextScale::from_key(v),
                "reduce_transparency" => prefs.reduce_transparency = v.trim() == "true",
                _ => {}
            }
        }
        prefs
    }
}

pub fn app_data_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("RH-Salud");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("rh-salud");
    }
    std::env::temp_dir().join("rh-salud")
}

pub fn preferences_path() -> PathBuf {
    app_data_dir().join("preferencias.conf")
}

pub fn load_preferences() -> Preferences {
    match fs::read_to_string(preferences_path()) {
        Ok(contents) => Preferences::from_conf(&contents),
        Err(_) => Preferences::default(),
    }
}

pub fn save_preferences(prefs: &Preferences) -> Result<PathBuf, String> {
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear la carpeta de ajustes: {e}"))?;
    let path = dir.join("preferencias.conf");
    fs::write(&path, prefs.to_conf())
        .map_err(|e| format!("No se pudieron guardar los ajustes: {e}"))?;
    Ok(path)
}

/// Lee el color de acento activo de Windows (HKCU\...\DWM\AccentColor) sin abrir consola.
#[cfg(windows)]
pub fn read_system_accent_rgb() -> Option<(u8, u8, u8)> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\DWM",
            "/v",
            "AccentColor",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_reg_accent_color(&text)
}

#[cfg(not(windows))]
pub fn read_system_accent_rgb() -> Option<(u8, u8, u8)> {
    None
}

/// Extrae (R, G, B) de una salida `reg query` con valor REG_DWORD en formato ABGR.
pub fn parse_reg_accent_color(reg_output: &str) -> Option<(u8, u8, u8)> {
    let token = reg_output
        .split_whitespace()
        .find(|t| t.starts_with("0x") || t.starts_with("0X"))?;
    let value = u32::from_str_radix(&token[2..], 16).ok()?;
    let r = (value & 0xFF) as u8;
    let g = ((value >> 8) & 0xFF) as u8;
    let b = ((value >> 16) & 0xFF) as u8;
    Some((r, g, b))
}

#[derive(Debug, Clone)]
pub struct WorkerRecord {
    pub plaza: String,
    pub full_name: String,
    pub ci: String,
    pub cargo: String,
    pub estamento: String,
    pub salary_group: String,
    pub sex: &'static str,
    pub age_bracket: &'static str,
    pub basic_cents: i64,
    pub seniority_cents: i64,
    pub night_cents: i64,
    pub other_cents: i64,
    pub vacant: bool,
    pub in_mission: bool,
    pub secondary_plaza: bool,
}

impl WorkerRecord {
    pub fn total_cents(&self) -> i64 {
        self.basic_cents + self.seniority_cents + self.night_cents + self.other_cents
    }

    pub fn group_bucket(&self) -> &'static str {
        group_bucket_for(&self.salary_group)
    }

    pub fn status_label(&self) -> &'static str {
        if self.vacant {
            "Vacante"
        } else if self.in_mission {
            "En misión"
        } else if self.secondary_plaza {
            "Doble plaza"
        } else {
            "Activa"
        }
    }
}

pub fn group_bucket_for(group: &str) -> &'static str {
    match group {
        "IV" | "V" | "VI" | "VII" | "VIII" | "IX" => "IV–IX",
        "X" | "XI" | "XII" | "XIII" | "XIV" => "X–XIV",
        "XV" | "XVI" | "XVII" | "XVIII" | "XIX" => "XV–XIX",
        _ => "XX–XXV",
    }
}

#[derive(Debug, Clone)]
pub struct AuditItem {
    pub id: usize,
    pub rule: String,
    pub severity: Severity,
    pub plaza: String,
    pub worker_name: String,
    pub message: String,
    pub detail: String,
    pub resolved: bool,
}

#[derive(Debug, Clone)]
pub struct ScaleRow {
    pub group: String,
    pub base_cents: i64,
    pub seniority_cents: i64,
    pub night_cents: i64,
    pub extra_cents: i64,
}

impl ScaleRow {
    pub fn total_cents(&self) -> i64 {
        self.base_cents + self.seniority_cents + self.night_cents + self.extra_cents
    }
}

#[derive(Debug, Clone)]
pub struct ComparisonRow {
    pub estamento: &'static str,
    pub jan_covered: usize,
    pub feb_covered: usize,
    pub jan_payroll_cents: i64,
    pub feb_payroll_cents: i64,
}

#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub timestamp: String,
    pub actor: String,
    pub action: String,
}

#[derive(Debug, Clone)]
pub struct DashboardStats {
    pub total_plazas: usize,
    pub covered_plazas: usize,
    pub vacant_plazas: usize,
    pub unique_persons: usize,
    pub in_mission_count: usize,
    pub women_pct_tenths: usize,
    pub total_payroll_cents: i64,
    pub basic_total_cents: i64,
    pub seniority_total_cents: i64,
    pub night_total_cents: i64,
    pub other_total_cents: i64,
    pub active_errors: usize,
    pub active_warnings: usize,
}

impl DashboardStats {
    pub fn active_alerts(&self) -> usize {
        self.active_errors + self.active_warnings
    }

    pub fn women_pct_label(&self) -> String {
        format!(
            "{}.{} %",
            self.women_pct_tenths / 10,
            self.women_pct_tenths % 10
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct PlantillaFilter {
    pub query: String,
    pub status: String,
    pub estamento: String,
    pub group_bucket: String,
    pub age_bracket: String,
}

impl PlantillaFilter {
    pub fn clear(&mut self) {
        self.query.clear();
        self.status.clear();
        self.estamento.clear();
        self.group_bucket.clear();
        self.age_bracket.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.query.trim().is_empty()
            && self.status.is_empty()
            && self.estamento.is_empty()
            && self.group_bucket.is_empty()
            && self.age_bracket.is_empty()
    }

    pub fn matches(&self, w: &WorkerRecord) -> bool {
        if !self.status.is_empty() {
            let ok = match self.status.as_str() {
                "Cubiertas" => !w.vacant,
                "Vacantes" => w.vacant,
                "En misión" => w.in_mission,
                "Doble plaza" => w.secondary_plaza,
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        if !self.estamento.is_empty() && w.estamento != self.estamento {
            return false;
        }
        if !self.group_bucket.is_empty() && w.group_bucket() != self.group_bucket {
            return false;
        }
        if !self.age_bracket.is_empty() && (w.vacant || w.age_bracket != self.age_bracket) {
            return false;
        }
        let q = self.query.trim().to_lowercase();
        if !q.is_empty() {
            let hit = w.full_name.to_lowercase().contains(&q)
                || w.ci.to_lowercase().contains(&q)
                || w.plaza.to_lowercase().contains(&q)
                || w.cargo.to_lowercase().contains(&q)
                || w.estamento.to_lowercase().contains(&q);
            if !hit {
                return false;
            }
        }
        true
    }
}

pub fn demo_users() -> Vec<UserAccount> {
    vec![
        UserAccount {
            username: "admin".to_string(),
            display_name: "Ana Mendoza (Admin)".to_string(),
            password_demo: "admin123".to_string(),
            role: Role::Admin,
            can_export: true,
        },
        UserAccount {
            username: "lector".to_string(),
            display_name: "Luis Paredes (Lector)".to_string(),
            password_demo: "lector123".to_string(),
            role: Role::Reader,
            can_export: false,
        },
        UserAccount {
            username: "consulta".to_string(),
            display_name: "Marta Silva (Consulta)".to_string(),
            password_demo: "consulta123".to_string(),
            role: Role::Reader,
            can_export: true,
        },
    ]
}

pub fn authenticate<'a>(
    users: &'a [UserAccount],
    username: &str,
    password: &str,
) -> Option<&'a UserAccount> {
    let uname = username.trim().to_lowercase();
    users
        .iter()
        .find(|u| u.username.to_lowercase() == uname && u.password_demo == password)
}

#[allow(clippy::too_many_lines)]
pub fn demo_workers() -> Vec<WorkerRecord> {
    type Seed<'a> = (
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        bool,
        bool,
    );

    // 41 personas únicas (P-001..P-041), 3 segundas plazas (P-042..P-044) y 3 vacantes.
    let seeds: [Seed<'_>; 44] = [
        // Médicos (11 cubiertas)
        (
            "P-001",
            "Elena Morales Vega",
            "78031245671",
            "Médico Especialista",
            "Médicos",
            "XXII",
            "F",
            "45–59",
            false,
            false,
        ),
        (
            "P-002",
            "Carlos Pérez Díaz",
            "86051412340",
            "Médico Intensivista",
            "Médicos",
            "XXIII",
            "M",
            "30–44",
            true,
            false,
        ),
        (
            "P-003",
            "Laura Núñez Soto",
            "89072133451",
            "Médico General",
            "Médicos",
            "XX",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-004",
            "Jorge Herrera Cruz",
            "74090855662",
            "Cirujano General",
            "Médicos",
            "XXIV",
            "M",
            "45–59",
            false,
            false,
        ),
        (
            "P-005",
            "Rosa Jiménez Blanco",
            "62021977883",
            "Pediatra Consultante",
            "Médicos",
            "XXII",
            "F",
            "60+",
            false,
            false,
        ),
        (
            "P-006",
            "Héctor Navarro Gil",
            "60110566774",
            "Cardiólogo",
            "Médicos",
            "XXV",
            "M",
            "60+",
            false,
            false,
        ),
        (
            "P-007",
            "Claudia Romero León",
            "88041699005",
            "Anestesióloga",
            "Médicos",
            "XXI",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-008",
            "Miguel Torres Lara",
            "85082711226",
            "Ortopédico",
            "Médicos",
            "XXI",
            "M",
            "30–44",
            false,
            false,
        ),
        (
            "P-009",
            "Valeria Soto Ríos",
            "98061344557",
            "Médico Residente",
            "Médicos",
            "XX",
            "F",
            "<30",
            false,
            false,
        ),
        (
            "P-010",
            "Andrés Molina Pez",
            "75012388998",
            "Internista",
            "Médicos",
            "XXII",
            "M",
            "45–59",
            false,
            false,
        ),
        (
            "P-011",
            "Beatriz Peña Alba",
            "76093022339",
            "Neuróloga",
            "Médicos",
            "XXIII",
            "F",
            "45–59",
            false,
            false,
        ),
        // Enfermería (11 cubiertas)
        (
            "P-012",
            "Sofía Reyes Pardo",
            "87021534561",
            "Lic. en Enfermería",
            "Enfermería",
            "XVII",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-013",
            "Isabel Campos Mora",
            "79040465432",
            "Jefa de Enfermería",
            "Enfermería",
            "XIX",
            "F",
            "45–59",
            true,
            false,
        ),
        (
            "P-014",
            "David Vargas Cano",
            "99031876543",
            "Enfermero Clínico",
            "Enfermería",
            "XV",
            "M",
            "<30",
            false,
            false,
        ),
        (
            "P-015",
            "Lucía Serrano Sol",
            "97102287654",
            "Enfermera Pediátrica",
            "Enfermería",
            "XV",
            "F",
            "<30",
            false,
            false,
        ),
        (
            "P-016",
            "Patricia Ortega Paz",
            "84070998765",
            "Enfermera de Salón",
            "Enfermería",
            "XVI",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-017",
            "Raúl Medina Flores",
            "88091219876",
            "Enfermero de Guardia",
            "Enfermería",
            "XVI",
            "M",
            "30–44",
            false,
            false,
        ),
        (
            "P-018",
            "Carmen Bravo Vela",
            "73052521987",
            "Enfermera Especialista",
            "Enfermería",
            "XVIII",
            "F",
            "45–59",
            false,
            false,
        ),
        (
            "P-019",
            "Óscar Delgado Luna",
            "72081132198",
            "Enfermero Intensivista",
            "Enfermería",
            "XVIII",
            "M",
            "45–59",
            false,
            false,
        ),
        (
            "P-020",
            "Teresa Fuentes Oro",
            "63060743219",
            "Supervisora Enfermería",
            "Enfermería",
            "XIX",
            "F",
            "60+",
            false,
            false,
        ),
        (
            "P-021",
            "Natalia Acosta Luz",
            "96120154321",
            "Enfermera General",
            "Enfermería",
            "XV",
            "F",
            "<30",
            false,
            false,
        ),
        (
            "P-022",
            "Tomás Guerrero Mar",
            "90031965430",
            "Lic. en Enfermería",
            "Enfermería",
            "XVII",
            "M",
            "30–44",
            false,
            false,
        ),
        // Tecnólogos (9 cubiertas)
        (
            "P-023",
            "Diego Castro León",
            "85062078901",
            "Tecnólogo Imagenología",
            "Tecnólogos",
            "XV",
            "M",
            "30–44",
            false,
            false,
        ),
        (
            "P-024",
            "Daniela Suárez Eco",
            "89011889012",
            "Tecnóloga Laboratorio",
            "Tecnólogos",
            "XVI",
            "F",
            "30–44",
            true,
            false,
        ),
        (
            "P-025",
            "Iván Ramos Nube",
            "98090990123",
            "Técnico Farmacia",
            "Tecnólogos",
            "XIII",
            "M",
            "<30",
            false,
            false,
        ),
        (
            "P-026",
            "Mónica Vidal Flor",
            "77041410234",
            "Lic. Laboratorio Clínico",
            "Tecnólogos",
            "XVII",
            "F",
            "45–59",
            false,
            false,
        ),
        (
            "P-027",
            "Sergio Ibarra Pino",
            "74112221345",
            "Tecnólogo Electromed.",
            "Tecnólogos",
            "XVI",
            "M",
            "45–59",
            false,
            false,
        ),
        (
            "P-028",
            "Camila Peña Brisa",
            "99050532456",
            "Técnica Óptica",
            "Tecnólogos",
            "XII",
            "F",
            "<30",
            false,
            false,
        ),
        (
            "P-029",
            "Pablo Aguirre Sur",
            "61072843567",
            "Radiólogo Senior",
            "Tecnólogos",
            "XVIII",
            "M",
            "60+",
            false,
            false,
        ),
        // CI de 10 dígitos intencional para demostrar la regla ci_shape_ok
        (
            "P-030",
            "Paula Ortiz Luna",
            "9108152345",
            "Tecnóloga Rehabilitación",
            "Tecnólogos",
            "XIV",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-031",
            "Marcos Rubio Cima",
            "86101065789",
            "Técnico Estadística",
            "Tecnólogos",
            "XIII",
            "M",
            "30–44",
            false,
            false,
        ),
        // Servicios (7 cubiertas)
        (
            "P-032",
            "Bruno Paredes Ola",
            "97070776890",
            "Camillero",
            "Servicios",
            "V",
            "M",
            "<30",
            false,
            false,
        ),
        (
            "P-033",
            "Alicia León Roca",
            "88022487901",
            "Auxiliar de Limpieza",
            "Servicios",
            "IV",
            "F",
            "30–44",
            false,
            false,
        ),
        (
            "P-034",
            "Víctor Márquez Sol",
            "84121298012",
            "Operario Mantenimiento",
            "Servicios",
            "VII",
            "M",
            "30–44",
            false,
            false,
        ),
        (
            "P-035",
            "Nuria Gil Montes",
            "76030309123",
            "Cocinera Dietética",
            "Servicios",
            "VI",
            "F",
            "45–59",
            false,
            false,
        ),
        (
            "P-036",
            "Fabián Cruz Lago",
            "71061619234",
            "Chofer Ambulancia",
            "Servicios",
            "IX",
            "M",
            "45–59",
            false,
            false,
        ),
        (
            "P-037",
            "Julia Mora Prado",
            "64082929345",
            "Encargada Lavandería",
            "Servicios",
            "VI",
            "F",
            "60+",
            false,
            false,
        ),
        (
            "P-038",
            "Emilio Vega Norte",
            "62091739456",
            "Custodio de Turno",
            "Servicios",
            "V",
            "M",
            "60+",
            false,
            false,
        ),
        // Administrativo (3 personas únicas)
        (
            "P-039",
            "Irene Santos Nido",
            "98042149567",
            "Técnica RH",
            "Administrativo",
            "XI",
            "F",
            "<30",
            false,
            false,
        ),
        (
            "P-040",
            "Mateo Rivas Polo",
            "96011559678",
            "Especialista Contable",
            "Administrativo",
            "XIV",
            "M",
            "<30",
            false,
            false,
        ),
        (
            "P-041",
            "Sonia Benítez Alba",
            "89080869789",
            "Analista de Nómina",
            "Administrativo",
            "XII",
            "F",
            "30–44",
            false,
            false,
        ),
        // 3 segundas plazas (doble contratación): mismas 3 personas de arriba
        (
            "P-042",
            "Elena Morales Vega",
            "78031245671",
            "Docente Asistencial",
            "Administrativo",
            "XIV",
            "F",
            "45–59",
            false,
            true,
        ),
        (
            "P-043",
            "Sofía Reyes Pardo",
            "87021534561",
            "Coord. Turno Nocturno",
            "Administrativo",
            "XIII",
            "F",
            "30–44",
            false,
            true,
        ),
        (
            "P-044",
            "Diego Castro León",
            "85062078901",
            "Resp. Control Calidad",
            "Administrativo",
            "XIV",
            "M",
            "30–44",
            false,
            true,
        ),
    ];

    let mut rows: Vec<WorkerRecord> = seeds
        .iter()
        .enumerate()
        .map(
            |(
                idx,
                &(
                    plaza,
                    name,
                    ci,
                    cargo,
                    estamento,
                    group,
                    sex,
                    age_bracket,
                    in_mission,
                    secondary_plaza,
                ),
            )| {
                let (basic, seniority, night, other) = match estamento {
                    "Médicos" => (520_000, 90_000, 100_000, 50_000),
                    "Enfermería" => (390_000, 70_000, 80_000, 50_000),
                    "Tecnólogos" => (350_000, 60_000, 50_000, 50_000),
                    "Servicios" => (260_000, 50_000, 30_000, 50_000),
                    _ if idx == 43 => (310_000, 70_000, 29_000, 50_000),
                    _ => (310_000, 80_000, 20_000, 50_000),
                };
                WorkerRecord {
                    plaza: plaza.to_string(),
                    full_name: name.to_string(),
                    ci: ci.to_string(),
                    cargo: cargo.to_string(),
                    estamento: estamento.to_string(),
                    salary_group: group.to_string(),
                    sex,
                    age_bracket,
                    basic_cents: basic,
                    seniority_cents: seniority,
                    night_cents: night,
                    other_cents: other,
                    vacant: false,
                    in_mission,
                    secondary_plaza,
                }
            },
        )
        .collect();

    // 3 plazas vacantes para completar 47 plazas totales.
    let vacancies = [
        ("P-045", "Médico de Guardia", "Médicos", "XXII"),
        ("P-046", "Enfermera Clínica", "Enfermería", "XVI"),
        ("P-047", "Auxiliar de Servicios", "Servicios", "V"),
    ];
    for (plaza, cargo, estamento, group) in vacancies {
        rows.push(WorkerRecord {
            plaza: plaza.to_string(),
            full_name: "— Vacante —".to_string(),
            ci: String::new(),
            cargo: cargo.to_string(),
            estamento: estamento.to_string(),
            salary_group: group.to_string(),
            sex: "—",
            age_bracket: "—",
            basic_cents: 0,
            seniority_cents: 0,
            night_cents: 0,
            other_cents: 0,
            vacant: true,
            in_mission: false,
            secondary_plaza: false,
        });
    }

    rows
}

/// Construye las 8 alertas ficticias iniciales (7 errores y 1 aviso) usando las reglas reales.
pub fn demo_audit_items(workers: &[WorkerRecord]) -> Vec<AuditItem> {
    let cis: Vec<&str> = workers
        .iter()
        .filter(|w| !w.vacant)
        .map(|w| w.ci.as_str())
        .collect();
    let dup_findings = duplicate_ci_findings(&cis);

    let mut items = Vec::new();
    let mut next_id = 1usize;

    for finding in dup_findings {
        let (plaza, worker_name) = workers
            .iter()
            .rev()
            .find(|w| !w.vacant && !w.ci.is_empty() && finding.message.contains(&w.ci))
            .map_or_else(
                || ("—".to_string(), "—".to_string()),
                |w| (w.plaza.clone(), w.full_name.clone()),
            );
        items.push(AuditItem {
            id: next_id,
            rule: finding.rule.to_string(),
            severity: finding.severity,
            plaza,
            worker_name,
            message: finding.message,
            detail: "Verifique si corresponde a una doble plaza autorizada o a un registro repetido accidentalmente.".to_string(),
            resolved: false,
        });
        next_id += 1;
    }

    for w in workers.iter().filter(|w| !w.vacant && !ci_shape_ok(&w.ci)) {
        items.push(AuditItem {
            id: next_id,
            rule: "ci-formato".to_string(),
            severity: Severity::Error,
            plaza: w.plaza.clone(),
            worker_name: w.full_name.clone(),
            message: format!(
                "El CI «{}» de {} no tiene exactamente 11 dígitos numéricos.",
                w.ci, w.full_name
            ),
            detail: "El carnet de identidad debe guardarse siempre como texto de 11 dígitos para derivar edad y sexo sin errores.".to_string(),
            resolved: false,
        });
        next_id += 1;
    }

    let extra_cases = [
        (
            "vacante-sin-presupuesto",
            Severity::Error,
            "P-045",
            "— Vacante —",
            "La plaza vacante P-045 no tiene partida presupuestaria asignada para febrero 2026.",
            "Asigne un presupuesto referencial o marque la plaza como congelada antes de cerrar el período.",
        ),
        (
            "cuenta-bancaria",
            Severity::Error,
            "P-016",
            "Patricia Ortega Paz",
            "Falta registrar la cuenta bancaria para acreditar la nómina de Patricia Ortega Paz.",
            "Sin cuenta bancaria validada, el pago mensual quedará retenido en el fichero de exportación.",
        ),
        (
            "contrato-vencido",
            Severity::Error,
            "P-036",
            "Fabián Cruz Lago",
            "El contrato temporal de Fabián Cruz Lago venció el 31/01/2026 sin prórroga cargada.",
            "Registre la renovación del contrato o tramítelo como baja en el comparativo mensual.",
        ),
        (
            "antiguedad-alta",
            Severity::Warning,
            "P-005",
            "Rosa Jiménez Blanco",
            "La antigüedad declarada supera el rango habitual del grupo XXII; conviene confirmar expediente.",
            "Este aviso no bloquea la exportación, pero ayuda a prevenir diferencias en revisiones futuras.",
        ),
    ];

    for (rule, severity, plaza, worker_name, message, detail) in extra_cases {
        items.push(AuditItem {
            id: next_id,
            rule: rule.to_string(),
            severity,
            plaza: plaza.to_string(),
            worker_name: worker_name.to_string(),
            message: message.to_string(),
            detail: detail.to_string(),
            resolved: false,
        });
        next_id += 1;
    }

    items
}

/// Genera las 22 escalas salariales ficticias desde el grupo IV hasta el XXV.
pub fn demo_scales() -> Vec<ScaleRow> {
    let groups = [
        "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII",
        "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV", "XXV",
    ];
    groups
        .iter()
        .enumerate()
        .map(|(i, group)| {
            let idx = i as i64;
            ScaleRow {
                group: (*group).to_string(),
                base_cents: 230_000 + idx * 18_500,
                seniority_cents: 30_000 + idx * 4_500,
                night_cents: if i >= 11 {
                    50_000 + (idx - 10) * 5_000
                } else {
                    20_000 + idx * 2_000
                },
                extra_cents: 25_000 + (idx / 2) * 5_000,
            }
        })
        .collect()
}

pub fn demo_comparison() -> Vec<ComparisonRow> {
    vec![
        ComparisonRow {
            estamento: "Médicos",
            jan_covered: 10,
            feb_covered: 11,
            jan_payroll_cents: 7_600_000,
            feb_payroll_cents: 8_360_000,
        },
        ComparisonRow {
            estamento: "Enfermería",
            jan_covered: 11,
            feb_covered: 11,
            jan_payroll_cents: 6_410_000,
            feb_payroll_cents: 6_490_000,
        },
        ComparisonRow {
            estamento: "Tecnólogos",
            jan_covered: 9,
            feb_covered: 9,
            jan_payroll_cents: 4_540_000,
            feb_payroll_cents: 4_590_000,
        },
        ComparisonRow {
            estamento: "Servicios",
            jan_covered: 8,
            feb_covered: 7,
            jan_payroll_cents: 3_120_000,
            feb_payroll_cents: 2_730_000,
        },
        ComparisonRow {
            estamento: "Administrativo",
            jan_covered: 5,
            feb_covered: 6,
            jan_payroll_cents: 2_299_000,
            feb_payroll_cents: 2_759_000,
        },
    ]
}

pub fn compute_dashboard_stats(workers: &[WorkerRecord], audit: &[AuditItem]) -> DashboardStats {
    let total_plazas = workers.len();
    let covered_plazas = workers.iter().filter(|w| !w.vacant).count();
    let vacant_plazas = total_plazas - covered_plazas;

    let mut seen_ci: HashSet<String> = HashSet::new();
    let mut women = 0usize;
    let mut in_mission = 0usize;

    for w in workers.iter().filter(|w| !w.vacant) {
        let key = if w.ci.trim().is_empty() {
            w.plaza.clone()
        } else {
            w.ci.trim().to_string()
        };
        if seen_ci.insert(key) {
            if w.sex == "F" {
                women += 1;
            }
            if w.in_mission {
                in_mission += 1;
            }
        }
    }
    let unique_persons = seen_ci.len();
    let women_pct_tenths = if unique_persons == 0 {
        0
    } else {
        (women * 1000 + unique_persons / 2) / unique_persons
    };

    let basic_total_cents: i64 = workers.iter().map(|w| w.basic_cents).sum();
    let seniority_total_cents: i64 = workers.iter().map(|w| w.seniority_cents).sum();
    let night_total_cents: i64 = workers.iter().map(|w| w.night_cents).sum();
    let other_total_cents: i64 = workers.iter().map(|w| w.other_cents).sum();
    let total_payroll_cents =
        basic_total_cents + seniority_total_cents + night_total_cents + other_total_cents;

    let active_errors = audit
        .iter()
        .filter(|a| !a.resolved && a.severity == Severity::Error)
        .count();
    let active_warnings = audit
        .iter()
        .filter(|a| !a.resolved && a.severity == Severity::Warning)
        .count();

    DashboardStats {
        total_plazas,
        covered_plazas,
        vacant_plazas,
        unique_persons,
        in_mission_count: in_mission,
        women_pct_tenths,
        total_payroll_cents,
        basic_total_cents,
        seniority_total_cents,
        night_total_cents,
        other_total_cents,
        active_errors,
        active_warnings,
    }
}

pub fn suggest_next_plaza(workers: &[WorkerRecord]) -> String {
    let max_num = workers
        .iter()
        .filter_map(|w| w.plaza.strip_prefix("P-"))
        .filter_map(|n| n.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    format!("P-{:03}", max_num + 1)
}

/// Cuenta personas únicas por rango de edad y sexo (devuelve `(label, mujeres, hombres)`).
pub fn age_sex_distribution(workers: &[WorkerRecord]) -> Vec<(&'static str, usize, usize)> {
    let brackets = ["<30", "30–44", "45–59", "60+"];
    let mut seen: HashSet<String> = HashSet::new();
    let mut counts: HashMap<&'static str, (usize, usize)> = HashMap::new();
    for b in brackets {
        counts.insert(b, (0, 0));
    }
    for w in workers.iter().filter(|w| !w.vacant) {
        let key = if w.ci.trim().is_empty() {
            w.plaza.clone()
        } else {
            w.ci.trim().to_string()
        };
        if seen.insert(key) {
            if let Some(entry) = counts.get_mut(w.age_bracket) {
                if w.sex == "F" {
                    entry.0 += 1;
                } else {
                    entry.1 += 1;
                }
            }
        }
    }
    brackets
        .iter()
        .map(|&b| {
            let (f, m) = counts.get(b).copied().unwrap_or((0, 0));
            (b, f, m)
        })
        .collect()
}

pub fn build_demo_export_tsv(workers: &[WorkerRecord]) -> String {
    let mut out = String::from(
        "Plaza\tNombre\tCI\tCargo\tEstamento\tGrupo\tEstado\tBasico\tAntiguedad\tNocturnidad\tOtros\tTotal\n",
    );
    for w in workers {
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            w.plaza,
            w.full_name,
            w.ci,
            w.cargo,
            w.estamento,
            w.salary_group,
            w.status_label(),
            format_cents(w.basic_cents),
            format_cents(w.seniority_cents),
            format_cents(w.night_cents),
            format_cents(w.other_cents),
            format_cents(w.total_cents()),
        );
    }
    out
}

pub fn write_demo_export(workers: &[WorkerRecord]) -> Result<PathBuf, String> {
    let dir = app_data_dir().join("exportaciones");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("No se pudo crear la carpeta de exportación: {e}"))?;
    let path = dir.join("RH-Salud-Febrero-2026-demo.xls.tsv");
    fs::write(&path, build_demo_export_tsv(workers))
        .map_err(|e| format!("No se pudo escribir el archivo de exportación: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_cents_groups_thousands() {
        assert_eq!(format_cents(24_929_000), "249 290.00");
        assert_eq!(format_cents(0), "0.00");
        assert_eq!(format_cents(-12_345), "-123.45");
        assert_eq!(format_cents(5), "0.05");
    }

    #[test]
    fn parse_cents_accepts_integers_and_decimals() {
        assert_eq!(parse_cents("5200"), Some(520_000));
        assert_eq!(parse_cents("4 500.50"), Some(450_050));
        assert_eq!(parse_cents("120,5"), Some(12_050));
        assert_eq!(parse_cents("-100"), None);
        assert_eq!(parse_cents("abc"), None);
    }

    #[test]
    fn duplicate_ci_detected_once_per_ci() {
        let findings = duplicate_ci_findings(&["85010112345", "90020254321", "85010112345", ""]);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Error);
    }

    #[test]
    fn ci_shape_requires_eleven_digits() {
        assert!(ci_shape_ok("85010112345"));
        assert!(!ci_shape_ok("8501011234"));
        assert!(!ci_shape_ok("8501011234a"));
        assert!(!ci_shape_ok(""));
    }

    #[test]
    fn demo_dataset_matches_dashboard_invariants() {
        let workers = demo_workers();
        let audit = demo_audit_items(&workers);
        let stats = compute_dashboard_stats(&workers, &audit);

        assert_eq!(stats.total_plazas, 47);
        assert_eq!(stats.covered_plazas, 44);
        assert_eq!(stats.vacant_plazas, 3);
        assert_eq!(stats.unique_persons, 41);
        assert_eq!(stats.in_mission_count, 3);
        assert_eq!(stats.total_payroll_cents, 24_929_000);
        assert_eq!(format_cents(stats.total_payroll_cents), "249 290.00");
        assert_eq!(stats.active_errors, 7);
        assert_eq!(stats.active_warnings, 1);
        assert_eq!(stats.active_alerts(), 8);
    }

    #[test]
    fn age_sex_distribution_sums_unique_persons() {
        let workers = demo_workers();
        let dist = age_sex_distribution(&workers);
        let total_f: usize = dist.iter().map(|(_, f, _)| *f).sum();
        let total_m: usize = dist.iter().map(|(_, _, m)| *m).sum();
        assert_eq!(total_f, 22);
        assert_eq!(total_m, 19);
        assert_eq!(total_f + total_m, 41);
    }

    #[test]
    fn scales_cover_groups_iv_through_xxv() {
        let scales = demo_scales();
        assert_eq!(scales.len(), 22);
        assert_eq!(scales[0].group, "IV");
        assert_eq!(scales[21].group, "XXV");
        assert!(scales.iter().all(|s| s.total_cents() > s.base_cents));
    }

    #[test]
    fn auth_navigation_and_export_permissions() {
        let mut users = demo_users();
        assert!(authenticate(&users, "admin", "admin123").is_some());
        assert!(authenticate(&users, "admin", "wrong").is_none());
        assert!(authenticate(&users, "lector", "lector123").is_some());

        // Admin accede a todo y puede exportar / añadir.
        assert!(can_access_page(Role::Admin, NavPage::ImportarExportar));
        assert!(can_access_page(Role::Admin, NavPage::Usuarios));
        assert!(can_user_export(&users[0]));
        assert!(can_user_add_worker(&users[0]));

        // Lector no ve Importar/Exportar ni Usuarios, ni puede añadir.
        assert!(!can_access_page(Role::Reader, NavPage::ImportarExportar));
        assert!(!can_access_page(Role::Reader, NavPage::Usuarios));
        assert!(can_access_page(Role::Reader, NavPage::Dashboard));
        assert!(can_access_page(Role::Reader, NavPage::Plantilla));
        assert!(can_access_page(Role::Reader, NavPage::Auditoria));
        assert!(can_access_page(Role::Reader, NavPage::Comparativo));
        assert!(can_access_page(Role::Reader, NavPage::Escalas));
        assert!(can_access_page(Role::Reader, NavPage::Ajustes));
        assert!(!can_user_add_worker(&users[1]));

        // Permiso «Permitir exportar» por usuario lector.
        assert!(!can_user_export(&users[1]));
        users[1].can_export = true;
        assert!(can_user_export(&users[1]));
    }

    #[test]
    fn preferences_round_trip() {
        let prefs = Preferences {
            theme: ThemeMode::Dark,
            accent: AccentPreset::Violet,
            density: DensityMode::Compact,
            text_scale: TextScale::Large,
            reduce_transparency: true,
        };
        let encoded = prefs.to_conf();
        let decoded = Preferences::from_conf(&encoded);
        assert_eq!(decoded, prefs);

        let defaults = Preferences::default();
        assert_eq!(defaults.accent, AccentPreset::System);
        assert_eq!(defaults.theme, ThemeMode::Auto);
    }

    #[test]
    fn plantilla_filter_and_plaza_suggestion() {
        let workers = demo_workers();
        assert_eq!(suggest_next_plaza(&workers), "P-048");

        let filter = PlantillaFilter {
            status: "Vacantes".to_string(),
            ..PlantillaFilter::default()
        };
        assert_eq!(workers.iter().filter(|w| filter.matches(w)).count(), 3);

        let search = PlantillaFilter {
            query: "85062078901".to_string(),
            ..PlantillaFilter::default()
        };
        assert_eq!(workers.iter().filter(|w| search.matches(w)).count(), 2);

        let none = PlantillaFilter {
            query: "zzzz-inexistente".to_string(),
            ..PlantillaFilter::default()
        };
        assert_eq!(workers.iter().filter(|w| none.matches(w)).count(), 0);
    }

    #[test]
    fn reg_accent_color_parses_abgr_dword() {
        let sample = "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\DWM\n    AccentColor    REG_DWORD    0xffd47800\n";
        assert_eq!(parse_reg_accent_color(sample), Some((0x00, 0x78, 0xd4)));
        assert_eq!(parse_reg_accent_color("invalid"), None);
    }
}
