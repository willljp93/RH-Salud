//! Núcleo puro de RH Salud: sin interfaz, sin red y sin datos reales.
//!
//! Reglas que este módulo protege desde el primer día:
//! - El dinero se maneja en centavos enteros, nunca en flotantes.
//! - El carnet de identidad (CI) se guarda como texto, nunca como número.
//! - Las reglas de auditoría devuelven hallazgos explicables y corregibles.
//! - Los datos incluidos aquí son 100 % ficticios para demostración.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const ACTIVE_MONTH: &str = "Febrero 2026";
pub const ACTIVE_PERIOD: &str = "2026-02";
pub const PREV_MONTH: &str = "Enero 2026";
pub const PREV_PERIOD: &str = "2026-01";
pub const OLDER_MONTH: &str = "Diciembre 2025";
pub const OLDER_PERIOD: &str = "2025-12";

pub const ESTAMENTOS: [&str; 10] = [
    "Cuadros",
    "Médicos",
    "Estomatólogos",
    "Enfermería Superior",
    "Enfermería Técnica",
    "Tecnólogos",
    "Técnicos",
    "Operarios",
    "Servicios",
    "Administrativos",
];

pub const CATEGORIES: [&str; 5] = ["A", "C", "T", "O", "S"];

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

/// Convierte un texto decimal opcional (ej. "4500.50", "4,500.50" o "4.500,50") a centavos.
pub fn parse_cents(input: &str) -> Option<i64> {
    let mut s = input
        .trim()
        .replace(['\u{a0}', ' ', '$'], "")
        .to_ascii_uppercase();
    for unit in ["CUP", "MLC", "MN"] {
        s = s.replace(unit, "");
    }
    let s = s.trim();
    if s.is_empty() || s.starts_with('-') {
        return None;
    }
    let normalized = match (s.rfind(','), s.rfind('.')) {
        (Some(c), Some(d)) if c > d => s.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => s.replace(',', ""),
        (Some(c), None) => {
            let after = s.len().saturating_sub(c + 1);
            if after == 3 && s.chars().filter(|&ch| ch == ',').count() >= 1 {
                s.replace(',', "")
            } else {
                s.replace(',', ".")
            }
        }
        (None, Some(d)) => {
            if s.chars().filter(|&ch| ch == '.').count() > 1 {
                let (head, tail) = s.split_at(d);
                format!("{}{}", head.replace('.', ""), tail)
            } else {
                s.to_string()
            }
        }
        (None, None) => s.to_string(),
    };
    let mut parts = normalized.split('.');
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
        Some(f) if f.len() > 2 && f.chars().all(|c| c.is_ascii_digit()) => {
            f[..2].parse::<i64>().ok()?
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

/// Devuelve etiqueta con concordancia exacta de singular/plural en español.
pub fn plural_es(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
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
    pub active: bool,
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
            NavPage::Usuarios => "Administración",
            NavPage::Ajustes => "Ajustes y apariencia",
        }
    }
}

/// Determina si un rol puede ver una pantalla en la barra lateral y acceder a ella.
pub fn can_access_page(role: Role, page: NavPage) -> bool {
    match (role, page) {
        (Role::Admin, _) => true,
        (Role::Reader, NavPage::Escalas | NavPage::ImportarExportar | NavPage::Usuarios) => false,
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

/// Determina si el usuario activo puede crear o editar trabajadores.
pub fn can_user_edit_workers(user: &UserAccount) -> bool {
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
            AccentPreset::System => system_rgb.unwrap_or((15, 118, 84)),
            AccentPreset::SaludGreen => (15, 118, 84),
            AccentPreset::Blue => (2, 106, 198),
            AccentPreset::Teal => (13, 128, 122),
            AccentPreset::Violet => (109, 74, 204),
            AccentPreset::Amber => (194, 114, 12),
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

/// Deriva un tono armonioso y accesible manteniendo el matiz del acento del sistema.
/// Evita que tonos marrones/apagados de Windows pierdan contraste en modo oscuro o claro.
pub fn harmonize_accent_rgb(raw: (u8, u8, u8), is_dark: bool) -> (u8, u8, u8) {
    let (h, s, l) = rgb_to_hsl(raw);
    let balanced_s = if s < 0.25 { 0.38 } else { s.clamp(0.42, 0.78) };
    let balanced_l = if is_dark {
        l.clamp(0.56, 0.68)
    } else {
        l.clamp(0.32, 0.44)
    };
    hsl_to_rgb(h, balanced_s, balanced_l)
}

fn rgb_to_hsl((r, g, b): (u8, u8, u8)) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let l = (max + min) / 2.0;

    if delta <= f32::EPSILON {
        return (0.0, 0.0, l);
    }

    let s = if l > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let h_raw = if (max - rf).abs() <= f32::EPSILON {
        ((gf - bf) / delta).rem_euclid(6.0)
    } else if (max - gf).abs() <= f32::EPSILON {
        (bf - rf) / delta + 2.0
    } else {
        (rf - gf) / delta + 4.0
    };
    (h_raw * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match hp as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to_u8 = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityMode {
    Comfortable = 0,
    Compact = 1,
}

impl DensityMode {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColAlign {
    Left = 0,
    Center = 1,
    Right = 2,
}

impl ColAlign {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => ColAlign::Center,
            2 => ColAlign::Right,
            _ => ColAlign::Left,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            ColAlign::Left => "l",
            ColAlign::Center => "c",
            ColAlign::Right => "r",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "c" => ColAlign::Center,
            "r" => ColAlign::Right,
            _ => ColAlign::Left,
        }
    }
}

// Columnas: 0 Plaza, 1 Nombre y apellidos, 2 CI, 3 Estamento, 4 Cat., 5 Grupo,
// 6 Cargo actual, 7 Salario escala, 8 Antigüedad, 9 Adicionales, 10 Vínculo, 11 Total a cobrar.
pub const DEFAULT_NOMINA_ALIGN: [ColAlign; 12] = [
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Center,
    ColAlign::Right,
];

// Columnas: 0 Estamento, 1 Ene cub., 2 Feb cub., 3 Nómina ene, 4 Nómina feb, 5 Diferencia.
pub const DEFAULT_COMP_ALIGN: [ColAlign; 6] = [
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Right,
];

// Columnas: 0 Grupo, 1 Salario básico, 2 Antigüedad, 3 Nocturnidad, 4 Otros, 5 Total escala.
pub const DEFAULT_SCALE_ALIGN: [ColAlign; 6] = [
    ColAlign::Center,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Right,
    ColAlign::Right,
];

// Columnas: 0 Hora, 1 Usuario, 2 Acción.
pub const DEFAULT_ACTIVITY_ALIGN: [ColAlign; 3] =
    [ColAlign::Center, ColAlign::Center, ColAlign::Left];

// Columnas Auditoría: 0 Estado, 1 Plaza, 2 Trabajador, 3 Hallazgo, 4 Actual → Sugerencia.
pub const DEFAULT_AUDIT_ALIGN: [ColAlign; 5] = [
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Left,
    ColAlign::Left,
];

// Columnas Usuarios: 0 Usuario, 1 Rol, 2 Exportar, 3 Activo.
pub const DEFAULT_USERS_ALIGN: [ColAlign; 4] = [
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Center,
];

// Columnas Mapeo: 0 Encabezado Excel, 1 Columna fija BD, 2 Tipo, 3 Función/Origen, 4 Estado.
pub const DEFAULT_MAPPING_ALIGN: [ColAlign; 5] = [
    ColAlign::Left,
    ColAlign::Left,
    ColAlign::Left,
    ColAlign::Left,
    ColAlign::Center,
];

// Columnas Esquema editable: 0 Ord., 1 Nombre visible, 2 Tipo, 3 Excel, 4 Visible, 5 Suma total.
pub const DEFAULT_SCHEMA_ALIGN: [ColAlign; 6] = [
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Center,
];

pub const DEFAULT_NOMINA_WIDTHS: [i32; 12] = [74, 220, 114, 150, 54, 68, 175, 96, 88, 96, 98, 112];

pub const DEFAULT_COMP_WIDTHS: [i32; 6] = [180, 96, 96, 118, 118, 118];

pub const DEFAULT_SCALE_WIDTHS: [i32; 6] = [90, 126, 118, 118, 108, 126];

pub const DEFAULT_ACTIVITY_WIDTHS: [i32; 3] = [80, 126, 360];

pub const DEFAULT_AUDIT_WIDTHS: [i32; 5] = [96, 78, 185, 290, 190];

pub const DEFAULT_USERS_WIDTHS: [i32; 4] = [240, 130, 108, 96];

pub const DEFAULT_MAPPING_WIDTHS: [i32; 5] = [190, 200, 130, 190, 102];

pub const DEFAULT_SCHEMA_WIDTHS: [i32; 6] = [54, 248, 114, 96, 76, 86];

fn encode_aligns(aligns: &[ColAlign]) -> String {
    aligns
        .iter()
        .map(|a| a.as_key())
        .collect::<Vec<_>>()
        .join(",")
}

fn decode_aligns<const N: usize>(raw: &str, defaults: [ColAlign; N]) -> [ColAlign; N] {
    let mut out = defaults;
    for (i, part) in raw.split(',').enumerate() {
        if i >= N {
            break;
        }
        out[i] = ColAlign::from_key(part);
    }
    out
}

fn encode_widths(widths: &[i32]) -> String {
    widths
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn decode_widths<const N: usize>(raw: &str, defaults: [i32; N]) -> [i32; N] {
    let mut out = defaults;
    for (i, part) in raw.split(',').enumerate() {
        if i >= N {
            break;
        }
        if let Ok(w) = part.trim().parse::<i32>() {
            out[i] = w.clamp(48, 520);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub density: DensityMode,
    pub text_scale: TextScale,
    pub reduce_transparency: bool,
    pub nomina_sort_col: i32,
    pub nomina_sort_asc: bool,
    pub nomina_align: [ColAlign; 12],
    pub nomina_widths: [i32; 12],
    pub nomina_extra_cols: u8,
    pub comp_sort_col: i32,
    pub comp_sort_asc: bool,
    pub comp_align: [ColAlign; 6],
    pub comp_widths: [i32; 6],
    pub scale_sort_col: i32,
    pub scale_sort_asc: bool,
    pub scale_align: [ColAlign; 6],
    pub scale_widths: [i32; 6],
    pub activity_sort_col: i32,
    pub activity_sort_asc: bool,
    pub activity_align: [ColAlign; 3],
    pub activity_widths: [i32; 3],
    pub audit_sort_col: i32,
    pub audit_sort_asc: bool,
    pub audit_align: [ColAlign; 5],
    pub audit_widths: [i32; 5],
    pub users_sort_col: i32,
    pub users_sort_asc: bool,
    pub users_align: [ColAlign; 4],
    pub users_widths: [i32; 4],
    pub mapping_sort_col: i32,
    pub mapping_sort_asc: bool,
    pub mapping_align: [ColAlign; 5],
    pub mapping_widths: [i32; 5],
    pub schema_sort_col: i32,
    pub schema_sort_asc: bool,
    pub schema_align: [ColAlign; 6],
    pub schema_widths: [i32; 6],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Auto,
            accent: AccentPreset::System,
            density: DensityMode::Comfortable,
            text_scale: TextScale::Normal,
            reduce_transparency: false,
            nomina_sort_col: 0,
            nomina_sort_asc: true,
            nomina_align: DEFAULT_NOMINA_ALIGN,
            nomina_widths: DEFAULT_NOMINA_WIDTHS,
            nomina_extra_cols: 0,
            comp_sort_col: 0,
            comp_sort_asc: true,
            comp_align: DEFAULT_COMP_ALIGN,
            comp_widths: DEFAULT_COMP_WIDTHS,
            scale_sort_col: 0,
            scale_sort_asc: true,
            scale_align: DEFAULT_SCALE_ALIGN,
            scale_widths: DEFAULT_SCALE_WIDTHS,
            activity_sort_col: 0,
            activity_sort_asc: false,
            activity_align: DEFAULT_ACTIVITY_ALIGN,
            activity_widths: DEFAULT_ACTIVITY_WIDTHS,
            audit_sort_col: 0,
            audit_sort_asc: true,
            audit_align: DEFAULT_AUDIT_ALIGN,
            audit_widths: DEFAULT_AUDIT_WIDTHS,
            users_sort_col: 0,
            users_sort_asc: true,
            users_align: DEFAULT_USERS_ALIGN,
            users_widths: DEFAULT_USERS_WIDTHS,
            mapping_sort_col: 0,
            mapping_sort_asc: true,
            mapping_align: DEFAULT_MAPPING_ALIGN,
            mapping_widths: DEFAULT_MAPPING_WIDTHS,
            schema_sort_col: 0,
            schema_sort_asc: true,
            schema_align: DEFAULT_SCHEMA_ALIGN,
            schema_widths: DEFAULT_SCHEMA_WIDTHS,
        }
    }
}

impl Preferences {
    pub fn reset_table_prefs(&mut self, table_idx: i32) {
        match table_idx {
            1 => {
                self.comp_sort_col = 0;
                self.comp_sort_asc = true;
                self.comp_align = DEFAULT_COMP_ALIGN;
                self.comp_widths = DEFAULT_COMP_WIDTHS;
            }
            2 => {
                self.scale_sort_col = 0;
                self.scale_sort_asc = true;
                self.scale_align = DEFAULT_SCALE_ALIGN;
                self.scale_widths = DEFAULT_SCALE_WIDTHS;
            }
            3 => {
                self.activity_sort_col = 0;
                self.activity_sort_asc = false;
                self.activity_align = DEFAULT_ACTIVITY_ALIGN;
                self.activity_widths = DEFAULT_ACTIVITY_WIDTHS;
            }
            4 => {
                self.audit_sort_col = 0;
                self.audit_sort_asc = true;
                self.audit_align = DEFAULT_AUDIT_ALIGN;
                self.audit_widths = DEFAULT_AUDIT_WIDTHS;
            }
            5 => {
                self.users_sort_col = 0;
                self.users_sort_asc = true;
                self.users_align = DEFAULT_USERS_ALIGN;
                self.users_widths = DEFAULT_USERS_WIDTHS;
            }
            6 => {
                self.mapping_sort_col = 0;
                self.mapping_sort_asc = true;
                self.mapping_align = DEFAULT_MAPPING_ALIGN;
                self.mapping_widths = DEFAULT_MAPPING_WIDTHS;
            }
            7 => {
                self.schema_sort_col = 0;
                self.schema_sort_asc = true;
                self.schema_align = DEFAULT_SCHEMA_ALIGN;
                self.schema_widths = DEFAULT_SCHEMA_WIDTHS;
            }
            _ => {
                self.nomina_sort_col = 0;
                self.nomina_sort_asc = true;
                self.nomina_align = DEFAULT_NOMINA_ALIGN;
                self.nomina_widths = DEFAULT_NOMINA_WIDTHS;
                self.nomina_extra_cols = 0;
            }
        }
    }

    pub fn to_conf(&self) -> String {
        format!(
            concat!(
                "theme={}\naccent={}\ndensity={}\ntext_scale={}\nreduce_transparency={}\n",
                "nomina_sort_col={}\nnomina_sort_asc={}\nnomina_align={}\nnomina_widths={}\n",
                "nomina_extra_cols={}\n",
                "comp_sort_col={}\ncomp_sort_asc={}\ncomp_align={}\ncomp_widths={}\n",
                "scale_sort_col={}\nscale_sort_asc={}\nscale_align={}\nscale_widths={}\n",
                "activity_sort_col={}\nactivity_sort_asc={}\nactivity_align={}\n",
                "activity_widths={}\n",
                "audit_sort_col={}\naudit_sort_asc={}\naudit_align={}\naudit_widths={}\n",
                "users_sort_col={}\nusers_sort_asc={}\nusers_align={}\nusers_widths={}\n",
                "mapping_sort_col={}\nmapping_sort_asc={}\nmapping_align={}\nmapping_widths={}\n",
                "schema_sort_col={}\nschema_sort_asc={}\nschema_align={}\nschema_widths={}\n",
            ),
            self.theme.as_key(),
            self.accent.as_key(),
            self.density.as_key(),
            self.text_scale.as_key(),
            self.reduce_transparency,
            self.nomina_sort_col,
            self.nomina_sort_asc,
            encode_aligns(&self.nomina_align),
            encode_widths(&self.nomina_widths),
            self.nomina_extra_cols,
            self.comp_sort_col,
            self.comp_sort_asc,
            encode_aligns(&self.comp_align),
            encode_widths(&self.comp_widths),
            self.scale_sort_col,
            self.scale_sort_asc,
            encode_aligns(&self.scale_align),
            encode_widths(&self.scale_widths),
            self.activity_sort_col,
            self.activity_sort_asc,
            encode_aligns(&self.activity_align),
            encode_widths(&self.activity_widths),
            self.audit_sort_col,
            self.audit_sort_asc,
            encode_aligns(&self.audit_align),
            encode_widths(&self.audit_widths),
            self.users_sort_col,
            self.users_sort_asc,
            encode_aligns(&self.users_align),
            encode_widths(&self.users_widths),
            self.mapping_sort_col,
            self.mapping_sort_asc,
            encode_aligns(&self.mapping_align),
            encode_widths(&self.mapping_widths),
            self.schema_sort_col,
            self.schema_sort_asc,
            encode_aligns(&self.schema_align),
            encode_widths(&self.schema_widths),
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
                "nomina_sort_col" => {
                    prefs.nomina_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 11);
                }
                "nomina_sort_asc" => prefs.nomina_sort_asc = v.trim() != "false",
                "nomina_align" => prefs.nomina_align = decode_aligns(v, DEFAULT_NOMINA_ALIGN),
                "nomina_widths" => prefs.nomina_widths = decode_widths(v, DEFAULT_NOMINA_WIDTHS),
                "nomina_extra_cols" => {
                    prefs.nomina_extra_cols = v.trim().parse().unwrap_or(0) & 0b0001_1111;
                }
                "comp_sort_col" => {
                    prefs.comp_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 5);
                }
                "comp_sort_asc" => prefs.comp_sort_asc = v.trim() != "false",
                "comp_align" => prefs.comp_align = decode_aligns(v, DEFAULT_COMP_ALIGN),
                "comp_widths" => prefs.comp_widths = decode_widths(v, DEFAULT_COMP_WIDTHS),
                "scale_sort_col" => {
                    prefs.scale_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 5);
                }
                "scale_sort_asc" => prefs.scale_sort_asc = v.trim() != "false",
                "scale_align" => prefs.scale_align = decode_aligns(v, DEFAULT_SCALE_ALIGN),
                "scale_widths" => prefs.scale_widths = decode_widths(v, DEFAULT_SCALE_WIDTHS),
                "activity_sort_col" => {
                    prefs.activity_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 2);
                }
                "activity_sort_asc" => prefs.activity_sort_asc = v.trim() == "true",
                "activity_align" => prefs.activity_align = decode_aligns(v, DEFAULT_ACTIVITY_ALIGN),
                "activity_widths" => {
                    prefs.activity_widths = decode_widths(v, DEFAULT_ACTIVITY_WIDTHS);
                }
                "audit_sort_col" => {
                    prefs.audit_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 4);
                }
                "audit_sort_asc" => prefs.audit_sort_asc = v.trim() != "false",
                "audit_align" => prefs.audit_align = decode_aligns(v, DEFAULT_AUDIT_ALIGN),
                "audit_widths" => prefs.audit_widths = decode_widths(v, DEFAULT_AUDIT_WIDTHS),
                "users_sort_col" => {
                    prefs.users_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 3);
                }
                "users_sort_asc" => prefs.users_sort_asc = v.trim() != "false",
                "users_align" => prefs.users_align = decode_aligns(v, DEFAULT_USERS_ALIGN),
                "users_widths" => prefs.users_widths = decode_widths(v, DEFAULT_USERS_WIDTHS),
                "mapping_sort_col" => {
                    prefs.mapping_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 4);
                }
                "mapping_sort_asc" => prefs.mapping_sort_asc = v.trim() != "false",
                "mapping_align" => prefs.mapping_align = decode_aligns(v, DEFAULT_MAPPING_ALIGN),
                "mapping_widths" => prefs.mapping_widths = decode_widths(v, DEFAULT_MAPPING_WIDTHS),
                "schema_sort_col" => {
                    prefs.schema_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 5);
                }
                "schema_sort_asc" => prefs.schema_sort_asc = v.trim() != "false",
                "schema_align" => prefs.schema_align = decode_aligns(v, DEFAULT_SCHEMA_ALIGN),
                "schema_widths" => prefs.schema_widths = decode_widths(v, DEFAULT_SCHEMA_WIDTHS),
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

/// Registro permanente con los campos fijos del esquema de base de datos.
/// El Excel se mapea siempre hacia esta estructura; la tabla nunca cambia de forma.
#[derive(Debug, Clone)]
pub struct WorkerRecord {
    pub period: String,
    pub plaza: String,
    pub full_name: String,
    pub ci: String,
    pub cargo: String,
    pub estamento: String,
    pub category: String,
    pub salary_group: String,
    pub vinculo: String,
    pub sex: &'static str,
    pub age_bracket: &'static str,
    pub basic_cents: i64,
    pub seniority_years: u16,
    pub seniority_cents: i64,
    pub special_conditions_cents: i64,
    pub sium_cents: i64,
    pub maestria_cents: i64,
    pub teaching_cat_cents: i64,
    pub as_doc_cents: i64,
    pub hospitalized_patients_cents: i64,
    pub c_espc_cents: i64,
    pub g_elec_cents: i64,
    pub ptes_hosp_cents: i64,
    pub guayabo_cents: i64,
    pub reported_total_cents: Option<i64>,
    pub vacant: bool,
    pub in_mission: bool,
    pub estamento_id: Option<i64>,
    pub category_id: Option<i64>,
    pub vinculo_id: Option<i64>,
    pub cargo_id: Option<i64>,
    pub extra_cents: HashMap<String, i64>,
}

impl WorkerRecord {
    pub fn additional_fixed_cents(&self) -> i64 {
        self.sium_cents
            + self.maestria_cents
            + self.teaching_cat_cents
            + self.as_doc_cents
            + self.hospitalized_patients_cents
            + self.c_espc_cents
            + self.g_elec_cents
            + self.ptes_hosp_cents
            + self.guayabo_cents
            + self.extra_cents.values().sum::<i64>()
    }

    pub fn additionals_total_cents(&self) -> i64 {
        self.special_conditions_cents + self.additional_fixed_cents()
    }

    pub fn computed_total_cents(&self) -> i64 {
        self.basic_cents + self.seniority_cents + self.additionals_total_cents()
    }

    pub fn total_cents(&self) -> i64 {
        self.computed_total_cents()
    }

    pub fn column_money_cents(&self, key: &str) -> i64 {
        match key {
            "salario_escala_cents" => self.basic_cents,
            "antiguedad_cents" => self.seniority_cents,
            "cond_laborales_especiales_cents" => self.special_conditions_cents,
            "sium_cents" => self.sium_cents,
            "maestria_cents" => self.maestria_cents,
            "categoria_docente_cents" => self.teaching_cat_cents,
            "as_doc_cents" => self.as_doc_cents,
            "pacientes_hosp_cents" => self.hospitalized_patients_cents,
            "c_espc_cents" => self.c_espc_cents,
            "g_elec_cents" => self.g_elec_cents,
            "ptes_hosp_cents" => self.ptes_hosp_cents,
            "guayabo_cents" => self.guayabo_cents,
            "total_a_cobrar_cents" => self.computed_total_cents(),
            other => self.extra_cents.get(other).copied().unwrap_or(0),
        }
    }

    pub fn column_numeric_value(&self, key: &str, schema: &[SchemaColumnDef]) -> f64 {
        self.column_numeric_depth(key, schema, 0)
    }

    fn column_numeric_depth(&self, key: &str, schema: &[SchemaColumnDef], depth: usize) -> f64 {
        if depth > 8 {
            return 0.0;
        }
        if key == "antiguedad_anos" {
            return f64::from(self.seniority_years);
        }
        if let Some(col) = schema.iter().find(|c| c.key == key) {
            if col.data_type == SchemaDataType::Calculated
                && !col.formula_expr.trim().is_empty()
                && key != "total_a_cobrar_cents"
            {
                return eval_safe_formula(&col.formula_expr, &|ref_key| {
                    self.column_numeric_depth(ref_key, schema, depth + 1)
                })
                .unwrap_or(0.0);
            }
        }
        self.column_money_cents(key) as f64 / 100.0
    }

    /// Calcula el total canónico respetando `sum_in_total` (incluye ocultas y calculadas).
    pub fn total_cents_with_schema(&self, schema: &[SchemaColumnDef]) -> i64 {
        if schema.is_empty() {
            return self.computed_total_cents();
        }
        schema
            .iter()
            .filter(|c| c.sum_in_total && c.key != "total_a_cobrar_cents")
            .map(|c| {
                if c.data_type == SchemaDataType::Calculated && !c.formula_expr.trim().is_empty() {
                    let val = self.column_numeric_depth(&c.key, schema, 0);
                    (val * 100.0).round() as i64
                } else {
                    self.column_money_cents(&c.key)
                }
            })
            .sum()
    }

    pub fn group_bucket(&self) -> &'static str {
        group_bucket_for(&self.salary_group)
    }

    pub fn status_label(&self) -> &'static str {
        if self.vacant {
            "Vacante"
        } else if self.in_mission {
            "En misión"
        } else if self.vinculo == "Pluriempleo" {
            "Pluriempleo"
        } else if self.vinculo == "Contrato" {
            "Contrato"
        } else {
            "Cubierta"
        }
    }
}

/// Definición permanente de una columna del esquema fijo mapeada desde el Excel original.
#[derive(Debug, Clone, Copy)]
pub struct FixedSchemaField {
    pub excel_header: &'static str,
    pub db_column: &'static str,
    pub data_type: &'static str,
    pub role: &'static str,
}

pub const FIXED_EXCEL_COLUMNS: &[FixedSchemaField] = &[
    FixedSchemaField {
        excel_header: "Mes / Snapshot",
        db_column: "period",
        data_type: "TEXT (YYYY-MM)",
        role: "Snapshot mensual",
    },
    FixedSchemaField {
        excel_header: "Plaza",
        db_column: "plaza",
        data_type: "TEXT",
        role: "Organización",
    },
    FixedSchemaField {
        excel_header: "Estamento",
        db_column: "estamento",
        data_type: "TEXT",
        role: "Agrupación fija",
    },
    FixedSchemaField {
        excel_header: "Vínculo / Misión",
        db_column: "vinculo / in_mission",
        data_type: "TEXT / BOOL",
        role: "Relación laboral",
    },
    FixedSchemaField {
        excel_header: "Nombre y apellidos",
        db_column: "nombre_apellidos",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cat",
        db_column: "categoria",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Grupo salarial",
        db_column: "grupo_salarial",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "CI",
        db_column: "ci",
        data_type: "TEXT (11 dígitos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cargo actual",
        db_column: "cargo_actual",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Salario escala",
        db_column: "salario_escala_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Antigüedad (años)",
        db_column: "antiguedad_anios",
        data_type: "INTEGER",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Antigüedad (importe)",
        db_column: "antiguedad_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cond. lab. especiales",
        db_column: "cond_laborales_especiales_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "SIUM",
        db_column: "sium_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Maestría",
        db_column: "maestria_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Categoría docente",
        db_column: "categoria_docente_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "A.S. DOC",
        db_column: "as_doc_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Pacientes hosp.",
        db_column: "pacientes_hosp_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "C. ESPC",
        db_column: "c_espc_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "G. ELEC",
        db_column: "g_elec_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Ptes. Hosp.",
        db_column: "ptes_hosp_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Guayabo",
        db_column: "guayabo_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Total a cobrar",
        db_column: "total_a_cobrar_cents",
        data_type: "BIGINT (NULL)",
        role: "Excel / Auditoría",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogKind {
    Estamento,
    Categoria,
    Vinculo,
    Cargo,
}

impl CatalogKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Estamento => "estamento",
            Self::Categoria => "categoria",
            Self::Vinculo => "vinculo",
            Self::Cargo => "cargo",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Estamento => "Estamentos",
            Self::Categoria => "Categorías",
            Self::Vinculo => "Vínculos",
            Self::Cargo => "Cargos",
        }
    }

    pub fn table_name(self) -> &'static str {
        match self {
            Self::Estamento => "cat_estamentos",
            Self::Categoria => "cat_categorias",
            Self::Vinculo => "cat_vinculos",
            Self::Cargo => "cat_cargos",
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Categoria,
            2 => Self::Vinculo,
            3 => Self::Cargo,
            _ => Self::Estamento,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: i64,
    pub kind: CatalogKind,
    pub code: String,
    pub name: String,
    pub plaza_prefix: String,
    pub match_aliases: String,
    pub default_estamento_id: Option<i64>,
    pub sort_order: i32,
    pub active: bool,
    pub note: String,
    pub is_system: bool,
}

pub fn default_catalog_entries() -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    let estamentos = [
        ("C", "Cuadros", "C", "cuadro,cuadros,dirigente", 1),
        ("M", "Médicos", "M", "medico,medicos", 2),
        ("E", "Estomatólogos", "E", "estomatologo,estomatologos", 3),
        (
            "ES",
            "Enfermería Superior",
            "ES",
            "enfermeria superior,enfermera superior,enfermeras superiores",
            4,
        ),
        (
            "ET",
            "Enfermería Técnica",
            "ET",
            "enfermeria tecnica,enfermera tecnica,enfermeras tecnicas",
            5,
        ),
        ("TG", "Tecnólogos", "TG", "tecnologo,tecnologos", 6),
        ("TC", "Técnicos", "TC", "tecnico,tecnicos", 7),
        ("OP", "Operarios", "OP", "operario,operarios", 8),
        ("SE", "Servicios", "SE", "servicio,servicios", 9),
        (
            "AD",
            "Administrativos",
            "AD",
            "administrativo,administrativos",
            10,
        ),
    ];
    for (code, name, prefix, aliases, ord) in estamentos {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Estamento,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: prefix.to_string(),
            match_aliases: aliases.to_string(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Estamento base del sistema".to_string(),
            is_system: true,
        });
    }
    let categorias = [
        ("C", "Cuadro", 1),
        ("T", "Técnico / Profesional", 2),
        ("O", "Operario", 3),
        ("S", "Servicios", 4),
        ("A", "Administrativo", 5),
    ];
    for (code, name, ord) in categorias {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Categoria,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Categoría ocupacional".to_string(),
            is_system: true,
        });
    }
    let vinculos = [
        ("PL", "Plantilla", 1),
        ("PE", "Pluriempleo", 2),
        ("CD", "Contrato", 3),
    ];
    for (code, name, ord) in vinculos {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Vinculo,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Vínculo laboral".to_string(),
            is_system: true,
        });
    }
    let cargos = [
        "Director General",
        "Jefe de Servicio",
        "Médico Especialista",
        "Médico de Guardia",
        "Estomatólogo General",
        "Estomatólogo de Guardia",
        "Lic. Enfermería",
        "Enfermera Técnica de Sala",
        "Tecnólogo de Laboratorio",
        "Técnico en Farmacia",
        "Operario de Mantenimiento",
        "Auxiliar de Servicios",
        "Especialista en Recursos Humanos",
        "Contadora Principal",
    ];
    for (idx, name) in cargos.iter().enumerate() {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Cargo,
            code: format!("CRG-{:02}", idx + 1),
            name: (*name).to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: (idx + 1) as i32,
            active: true,
            note: String::new(),
            is_system: false,
        });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaDataType {
    Text,
    LongText,
    Ci11,
    Integer,
    Decimal,
    Money,
    Boolean,
    Date,
    Catalog,
    Calculated,
}

impl SchemaDataType {
    pub fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::LongText => "longtext",
            Self::Ci11 => "ci",
            Self::Integer => "int",
            Self::Decimal => "decimal",
            Self::Money => "money",
            Self::Boolean => "bool",
            Self::Date => "date",
            Self::Catalog => "catalog",
            Self::Calculated => "calc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Texto",
            Self::LongText => "Texto largo",
            Self::Ci11 => "CI 11 díg.",
            Self::Integer => "Entero",
            Self::Decimal => "Decimal / %",
            Self::Money => "Dinero",
            Self::Boolean => "Sí / No",
            Self::Date => "Fecha",
            Self::Catalog => "Catálogo",
            Self::Calculated => "Calculado",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "longtext" | "texto_largo" => Self::LongText,
            "ci" => Self::Ci11,
            "int" | "integer" | "entero" => Self::Integer,
            "decimal" | "pct" | "porcentaje" => Self::Decimal,
            "money" | "dinero" => Self::Money,
            "bool" | "boolean" | "booleano" | "si_no" => Self::Boolean,
            "date" | "fecha" => Self::Date,
            "catalog" | "lista" | "catalogo" => Self::Catalog,
            "calc" | "calculado" => Self::Calculated,
            _ => Self::Text,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SchemaColumnDef {
    pub key: String,
    pub display_name: String,
    pub data_type: SchemaDataType,
    pub note: String,
    pub sort_order: i32,
    pub visible: bool,
    pub sum_in_total: bool,
    pub excel_source: String,
    pub is_provisional: bool,
    pub is_system: bool,
    pub required: bool,
    pub is_unique: bool,
    pub default_value: String,
    pub catalog_key: String,
    pub formula_expr: String,
    pub format_hint: String,
    pub suggested_width: i32,
    pub editable_role: String,
    pub exportable: bool,
    pub is_locked: bool,
}

fn is_critical_schema_key(key: &str) -> bool {
    matches!(
        key,
        "nombre_apellidos"
            | "ci"
            | "estamento"
            | "categoria"
            | "grupo"
            | "salario_escala_cents"
            | "total_a_cobrar_cents"
    )
}

#[allow(clippy::too_many_arguments)]
fn make_col(
    key: &str,
    display_name: &str,
    data_type: SchemaDataType,
    note: &str,
    sort_order: i32,
    visible: bool,
    sum_in_total: bool,
    excel_source: &str,
    is_provisional: bool,
    is_system: bool,
) -> SchemaColumnDef {
    let catalog_key = match key {
        "estamento" => "estamento",
        "categoria" => "categoria",
        "vinculo" => "vinculo",
        "cargo" => "cargo",
        _ => "",
    };
    let is_locked = is_critical_schema_key(key);
    let required = matches!(
        key,
        "nombre_apellidos" | "estamento" | "salario_escala_cents"
    );
    let is_unique = key == "ci";
    let format_hint = match data_type {
        SchemaDataType::Money | SchemaDataType::Calculated => "CUP".to_string(),
        SchemaDataType::Decimal => "0.00".to_string(),
        SchemaDataType::Date => "YYYY-MM-DD".to_string(),
        _ => String::new(),
    };
    let suggested_width = match data_type {
        SchemaDataType::Text | SchemaDataType::LongText => 190,
        SchemaDataType::Ci11 => 114,
        SchemaDataType::Integer => 68,
        SchemaDataType::Boolean => 70,
        SchemaDataType::Money | SchemaDataType::Calculated => 112,
        SchemaDataType::Decimal => 92,
        SchemaDataType::Date => 104,
        SchemaDataType::Catalog => 136,
    };
    SchemaColumnDef {
        key: key.to_string(),
        display_name: display_name.to_string(),
        data_type,
        note: note.to_string(),
        sort_order,
        visible,
        sum_in_total,
        excel_source: excel_source.to_string(),
        is_provisional,
        is_system,
        required,
        is_unique,
        default_value: String::new(),
        catalog_key: catalog_key.to_string(),
        formula_expr: String::new(),
        format_hint,
        suggested_width,
        editable_role: "admin".to_string(),
        exportable: true,
        is_locked,
    }
}

/// Evaluador seguro de fórmulas aritméticas básicas (`+ - * /` y paréntesis) sobre claves.
struct FormulaParser<'a> {
    src: &'a [u8],
    pos: usize,
    lookup: &'a dyn Fn(&str) -> f64,
    refs: Vec<String>,
}

impl<'a> FormulaParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut val = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.src.get(self.pos) {
                Some(b'+') => {
                    self.pos += 1;
                    val += self.parse_term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    val -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut val = self.parse_factor()?;
        loop {
            self.skip_ws();
            match self.src.get(self.pos) {
                Some(b'*') => {
                    self.pos += 1;
                    val *= self.parse_factor()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let denom = self.parse_factor()?;
                    val = if denom.abs() < f64::EPSILON {
                        0.0
                    } else {
                        val / denom
                    };
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_factor(&mut self) -> Result<f64, String> {
        self.skip_ws();
        match self.src.get(self.pos) {
            Some(b'+') => {
                self.pos += 1;
                self.parse_factor()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_factor()?)
            }
            Some(b'(') => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                self.skip_ws();
                if self.src.get(self.pos) == Some(&b')') {
                    self.pos += 1;
                    Ok(inner)
                } else {
                    Err("Falta paréntesis de cierre ')' en la fórmula.".to_string())
                }
            }
            Some(b'0'..=b'9' | b'.') => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.')
                {
                    self.pos += 1;
                }
                let tok = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| "Número inválido en la fórmula.".to_string())?;
                tok.parse::<f64>()
                    .map_err(|_| format!("Número inválido en la fórmula: {tok}"))
            }
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_alphanumeric() || self.src[self.pos] == b'_')
                {
                    self.pos += 1;
                }
                let ident = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| "Identificador inválido en la fórmula.".to_string())?;
                self.refs.push(ident.to_string());
                Ok((self.lookup)(ident))
            }
            Some(&ch) => Err(format!(
                "Carácter no permitido en la fórmula: '{}'",
                ch as char
            )),
            None => Err("La fórmula está incompleta.".to_string()),
        }
    }
}

pub fn eval_safe_formula(expr: &str, lookup: &dyn Fn(&str) -> f64) -> Result<f64, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok(0.0);
    }
    let mut parser = FormulaParser {
        src: trimmed.as_bytes(),
        pos: 0,
        lookup,
        refs: Vec::new(),
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos < parser.src.len() {
        return Err("La fórmula contiene texto inesperado al final.".to_string());
    }
    if val.is_finite() {
        Ok(val)
    } else {
        Ok(0.0)
    }
}

pub fn extract_formula_refs(expr: &str) -> Result<Vec<String>, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let noop = |_k: &str| 0.0;
    let mut parser = FormulaParser {
        src: trimmed.as_bytes(),
        pos: 0,
        lookup: &noop,
        refs: Vec::new(),
    };
    let _ = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos < parser.src.len() {
        return Err("La fórmula contiene texto inesperado al final.".to_string());
    }
    Ok(parser.refs)
}

pub fn validate_formula_no_cycles(
    target_key: &str,
    expr: &str,
    schema: &[SchemaColumnDef],
) -> Result<(), String> {
    let refs = extract_formula_refs(expr)?;
    let mut stack: Vec<String> = refs.clone();
    let mut visited: HashSet<String> = HashSet::new();
    while let Some(r) = stack.pop() {
        if r == target_key {
            return Err("Referencia circular detectada en la fórmula.".to_string());
        }
        if !visited.insert(r.clone()) {
            continue;
        }
        if let Some(col) = schema.iter().find(|c| c.key == r) {
            if col.data_type == SchemaDataType::Calculated && !col.formula_expr.trim().is_empty() {
                if let Ok(sub_refs) = extract_formula_refs(&col.formula_expr) {
                    stack.extend(sub_refs);
                }
            }
        }
    }
    Ok(())
}

pub fn default_schema_columns() -> Vec<SchemaColumnDef> {
    use SchemaDataType as T;
    vec![
        make_col(
            "nombre_apellidos",
            "Nombre y apellidos",
            T::Text,
            "Sin encabezado; separadores de estamento y vínculo",
            1,
            true,
            false,
            "A",
            false,
            true,
        ),
        make_col(
            "categoria",
            "Cat",
            T::Text,
            "Categoría ocupacional (fila 2)",
            2,
            true,
            false,
            "B",
            false,
            true,
        ),
        make_col(
            "grupo_salarial",
            "Grupo salarial",
            T::Text,
            "Escala IV–XXV (normaliza X1/x)",
            3,
            true,
            false,
            "C",
            false,
            true,
        ),
        make_col(
            "ci",
            "CI (11 dígitos)",
            T::Ci11,
            "Conserva ceros iniciales como texto",
            4,
            true,
            false,
            "D",
            false,
            true,
        ),
        make_col(
            "cargo_actual",
            "Cargo actual",
            T::Text,
            "Denominación oficial del cargo",
            5,
            true,
            false,
            "E",
            false,
            true,
        ),
        make_col(
            "salario_escala_cents",
            "Salario escala",
            T::Money,
            "Importe base según grupo",
            6,
            true,
            true,
            "F",
            false,
            true,
        ),
        make_col(
            "antiguedad_anios",
            "Antigüedad (años)",
            T::Integer,
            "Oculta si viene sin datos",
            7,
            false,
            false,
            "G",
            false,
            true,
        ),
        make_col(
            "antiguedad_cents",
            "Antigüedad (importe)",
            T::Money,
            "Pago mensual de antigüedad",
            8,
            true,
            true,
            "H",
            false,
            true,
        ),
        make_col(
            "antiguedad_1_cents",
            "Antigüedad 1",
            T::Money,
            "Columna sin encabezado; renombrable",
            9,
            true,
            true,
            "I",
            true,
            false,
        ),
        make_col(
            "antiguedad_2_cents",
            "Antigüedad 2",
            T::Money,
            "Columna sin encabezado; renombrable",
            10,
            true,
            true,
            "J",
            true,
            false,
        ),
        make_col(
            "antiguedad_3_cents",
            "Antigüedad 3",
            T::Money,
            "Columna sin encabezado; renombrable",
            11,
            true,
            true,
            "K",
            true,
            false,
        ),
        make_col(
            "antiguedad_4_cents",
            "Antigüedad 4",
            T::Money,
            "Columna sin encabezado; renombrable",
            12,
            true,
            true,
            "L",
            true,
            false,
        ),
        make_col(
            "cond_laborales_especiales_cents",
            "Cond. lab. especiales",
            T::Money,
            "Celdas combinadas M+N",
            13,
            true,
            true,
            "M+N",
            false,
            true,
        ),
        make_col(
            "sium_cents",
            "SIUM",
            T::Money,
            "Oculta por defecto; suma al total",
            14,
            false,
            true,
            "O",
            false,
            true,
        ),
        make_col(
            "maestria_cents",
            "Maestría",
            T::Money,
            "Adicional por maestría",
            15,
            true,
            true,
            "P",
            false,
            true,
        ),
        make_col(
            "categoria_docente_cents",
            "Categoría docente",
            T::Money,
            "Adicional docente",
            16,
            true,
            true,
            "Q",
            false,
            true,
        ),
        make_col(
            "extra_r_cents",
            "Provisional R",
            T::Money,
            "Sin encabezado; nombre editable",
            17,
            true,
            true,
            "R",
            true,
            false,
        ),
        make_col(
            "extra_s_cents",
            "Provisional S",
            T::Money,
            "Sin encabezado; nombre editable",
            18,
            true,
            true,
            "S",
            true,
            false,
        ),
        make_col(
            "as_doc_cents",
            "A.S.DOC",
            T::Money,
            "Oculta por defecto; suma al total",
            19,
            false,
            true,
            "T",
            false,
            true,
        ),
        make_col(
            "pacientes_hosp_cents",
            "Pacientes Hospitalizados",
            T::Money,
            "Importe mensual",
            20,
            true,
            true,
            "U",
            false,
            true,
        ),
        make_col(
            "c_espc_cents",
            "C.ESPC",
            T::Money,
            "Importe mensual",
            21,
            true,
            true,
            "V",
            false,
            true,
        ),
        make_col(
            "g_elec_cents",
            "G.ELEC",
            T::Money,
            "Oculta por defecto; suma al total",
            22,
            false,
            true,
            "W",
            false,
            true,
        ),
        make_col(
            "ptes_hosp_cents",
            "Ptes.Hosp",
            T::Money,
            "Oculta por defecto; suma al total",
            23,
            false,
            true,
            "X",
            false,
            true,
        ),
        make_col(
            "guayabo_cents",
            "Guayabo",
            T::Money,
            "Importe mensual",
            24,
            true,
            true,
            "Y",
            false,
            true,
        ),
        make_col(
            "total_a_cobrar_cents",
            "Total a cobrar (Excel)",
            T::Calculated,
            "Se audita contra el calculado",
            25,
            true,
            false,
            "Z",
            false,
            true,
        ),
    ]
}

#[derive(Debug, Clone)]
pub struct DashboardWidget {
    pub id: usize,
    pub kind: String,
    pub title: String,
    pub source_col: String,
    pub group_by: String,
    pub metric: String,
    pub sort_order: i32,
    pub visible: bool,
}

pub fn default_dashboard_widgets() -> Vec<DashboardWidget> {
    vec![
        DashboardWidget {
            id: 1,
            kind: "kpi".to_string(),
            title: "Nómina calculada".to_string(),
            source_col: "total_a_cobrar_cents".to_string(),
            group_by: "todos".to_string(),
            metric: "sum".to_string(),
            sort_order: 1,
            visible: true,
        },
        DashboardWidget {
            id: 2,
            kind: "kpi".to_string(),
            title: "Salario escala prom.".to_string(),
            source_col: "salario_escala_cents".to_string(),
            group_by: "todos".to_string(),
            metric: "avg".to_string(),
            sort_order: 2,
            visible: true,
        },
        DashboardWidget {
            id: 3,
            kind: "bar".to_string(),
            title: "Nómina por estamento".to_string(),
            source_col: "total_a_cobrar_cents".to_string(),
            group_by: "estamento".to_string(),
            metric: "sum".to_string(),
            sort_order: 3,
            visible: true,
        },
        DashboardWidget {
            id: 4,
            kind: "pie".to_string(),
            title: "Distribución por vínculo".to_string(),
            source_col: "nombre_apellidos".to_string(),
            group_by: "vinculo".to_string(),
            metric: "count".to_string(),
            sort_order: 4,
            visible: true,
        },
        DashboardWidget {
            id: 5,
            kind: "line".to_string(),
            title: "Promedio salarial por grupo".to_string(),
            source_col: "salario_escala_cents".to_string(),
            group_by: "grupo".to_string(),
            metric: "avg".to_string(),
            sort_order: 5,
            visible: true,
        },
    ]
}

pub fn human_metric_label(code: &str) -> &'static str {
    match code {
        "sum" => "Suma",
        "avg" => "Promedio",
        "count" => "Conteo",
        _ => "Suma",
    }
}

pub fn human_group_label(code: &str) -> &'static str {
    match code {
        "todos" => "Toda la plantilla",
        "estamento" => "Estamento",
        "categoria" => "Categoría",
        "grupo" => "Grupo salarial",
        "vinculo" => "Vínculo",
        "sexo" => "Sexo",
        "edad" => "Edad",
        "mes" => "Mes",
        _ => "Estamento",
    }
}

pub fn human_col_label(key: &str, schema: &[SchemaColumnDef]) -> String {
    if let Some(col) = schema.iter().find(|c| c.key == key) {
        return col.display_name.clone();
    }
    match key {
        "total_a_cobrar_cents" => "Total a cobrar".to_string(),
        "salario_escala_cents" => "Salario escala".to_string(),
        "nombre_apellidos" => "Plazas cubiertas".to_string(),
        other => other.replace('_', " "),
    }
}

pub fn compute_widget_kpi(
    widget: &DashboardWidget,
    workers: &[WorkerRecord],
    schema: &[SchemaColumnDef],
) -> String {
    let active: Vec<&WorkerRecord> = workers.iter().filter(|w| !w.vacant).collect();
    if widget.metric == "count" {
        return active.len().to_string();
    }
    if workers.is_empty() {
        return "0".to_string();
    }
    let is_money = widget.source_col.ends_with("_cents")
        || schema.iter().any(|c| {
            c.key == widget.source_col
                && matches!(
                    c.data_type,
                    SchemaDataType::Money | SchemaDataType::Calculated
                )
        });
    let value_for = |w: &WorkerRecord| -> i64 {
        if widget.source_col == "total_a_cobrar_cents" {
            w.total_cents_with_schema(schema)
        } else {
            w.column_money_cents(&widget.source_col)
        }
    };
    match widget.metric.as_str() {
        "avg" => {
            if active.is_empty() {
                return "0".to_string();
            }
            let sum: i64 = active.iter().map(|w| value_for(w)).sum();
            let avg = sum / active.len() as i64;
            if is_money {
                format_cents(avg)
            } else {
                avg.to_string()
            }
        }
        _ => {
            // Suma canónica sobre todas las plazas (Dashboard, Plantilla y Comparativo).
            let sum: i64 = workers.iter().map(value_for).sum();
            if is_money {
                format_cents(sum)
            } else {
                sum.to_string()
            }
        }
    }
}

pub fn compute_widget_series(
    widget: &DashboardWidget,
    workers: &[WorkerRecord],
    schema: &[SchemaColumnDef],
) -> (Vec<String>, Vec<f32>) {
    let mut buckets: Vec<(String, i64, usize)> = Vec::new();
    for w in workers.iter().filter(|w| !w.vacant) {
        let label = match widget.group_by.as_str() {
            "categoria" => w.category.clone(),
            "grupo" => w.group_bucket().to_string(),
            "vinculo" => w.vinculo.clone(),
            "sexo" => w.sex.to_string(),
            "edad" => w.age_bracket.to_string(),
            "mes" => w.period.clone(),
            _ => short_estamento_label(&w.estamento).to_string(),
        };
        let val = if widget.source_col == "total_a_cobrar_cents" {
            w.total_cents_with_schema(schema)
        } else {
            w.column_money_cents(&widget.source_col)
        };
        if let Some(entry) = buckets.iter_mut().find(|(k, _, _)| k == &label) {
            entry.1 += val;
            entry.2 += 1;
        } else {
            buckets.push((label, val, 1));
        }
    }
    let is_money = widget.source_col.ends_with("_cents")
        || schema.iter().any(|c| {
            c.key == widget.source_col
                && matches!(
                    c.data_type,
                    SchemaDataType::Money | SchemaDataType::Calculated
                )
        });
    let mut labels = Vec::with_capacity(buckets.len());
    let mut values = Vec::with_capacity(buckets.len());
    for (lbl, sum, cnt) in buckets {
        labels.push(lbl);
        let raw = match widget.metric.as_str() {
            "count" => cnt as f32,
            "avg" => {
                let v = sum as f32 / cnt.max(1) as f32;
                if is_money {
                    v / 100.0
                } else {
                    v
                }
            }
            _ => {
                if is_money {
                    sum as f32 / 100.0
                } else {
                    sum as f32
                }
            }
        };
        values.push(raw);
    }
    (labels, values)
}

fn short_estamento_label(est: &str) -> &str {
    match est {
        "Enfermería Superior" => "Enf. Sup.",
        "Enfermería Técnica" => "Enf. Téc.",
        "Administrativos" => "Admin.",
        "Estomatólogos" => "Estomat.",
        other => other,
    }
}

pub fn normalize_roman_group(raw: &str) -> String {
    let cleaned = raw
        .trim()
        .to_ascii_uppercase()
        .replace('1', "I")
        .replace([' ', '.'], "");
    if cleaned.is_empty() {
        return "—".to_string();
    }
    cleaned
}

pub fn infer_period_from_sheet_name(name: &str) -> (String, String, bool) {
    let upper = name.trim().to_ascii_uppercase();
    let months = [
        ("ENERO", "01", "Enero"),
        ("FEBRERO", "02", "Febrero"),
        ("MARZO", "03", "Marzo"),
        ("ABRIL", "04", "Abril"),
        ("MAYO", "05", "Mayo"),
        ("JUNIO", "06", "Junio"),
        ("JULIO", "07", "Julio"),
        ("AGOSTO", "08", "Agosto"),
        ("SEPTIEMBRE", "09", "Septiembre"),
        ("SETIEMBRE", "09", "Septiembre"),
        ("OCTUBRE", "10", "Octubre"),
        ("NOVIEMBRE", "11", "Noviembre"),
        ("DICIEMBRE", "12", "Diciembre"),
    ];
    let mut month_num = "02";
    let mut month_lbl = name.trim().to_string();
    for (needle, num, pretty) in months {
        if upper.contains(needle) {
            month_num = num;
            month_lbl = pretty.to_string();
            break;
        }
    }
    let year = upper
        .split(|c: char| !c.is_ascii_digit())
        .find(|t| t.len() == 4 && t.starts_with("20"));
    if let Some(y) = year {
        (
            format!("{y}-{month_num}"),
            format!("{month_lbl} {y}"),
            false,
        )
    } else {
        (
            format!("2026-{month_num}"),
            format!("{month_lbl} 2026"),
            true,
        )
    }
}

#[derive(Debug, Clone)]
pub struct SheetPreviewInfo {
    pub sheet_name: String,
    pub target_period: String,
    pub target_label: String,
    pub needs_year: bool,
    pub selected: bool,
    pub plazas_count: usize,
    pub covered_count: usize,
    pub vacant_count: usize,
    pub total_cents: i64,
    pub audit_diff_count: usize,
    pub workers: Vec<WorkerRecord>,
    pub skipped_separators: usize,
    pub separator_summary: String,
}

#[derive(Debug, Clone)]
pub struct EstamentoGroupSummary {
    pub estamento: String,
    pub plazas: usize,
    pub covered: usize,
    pub vacant: usize,
    pub in_mission: usize,
    pub pluriempleo: usize,
}

pub fn summarize_estamento_groups(workers: &[WorkerRecord]) -> Vec<EstamentoGroupSummary> {
    let mut out: Vec<EstamentoGroupSummary> = Vec::new();
    for w in workers {
        if let Some(g) = out.iter_mut().find(|g| g.estamento == w.estamento) {
            g.plazas += 1;
            if w.vacant {
                g.vacant += 1;
            } else {
                g.covered += 1;
            }
            if w.in_mission {
                g.in_mission += 1;
            }
            if w.vinculo == "Pluriempleo" {
                g.pluriempleo += 1;
            }
        } else {
            out.push(EstamentoGroupSummary {
                estamento: w.estamento.clone(),
                plazas: 1,
                covered: usize::from(!w.vacant),
                vacant: usize::from(w.vacant),
                in_mission: usize::from(w.in_mission),
                pluriempleo: usize::from(w.vinculo == "Pluriempleo"),
            });
        }
    }
    out
}

pub fn group_bucket_for(group: &str) -> &'static str {
    match group {
        "IV" | "V" | "VI" | "VII" | "VIII" | "IX" => "IV–IX",
        "X" | "XI" | "X1" | "XII" | "XIII" | "XIV" => "X–XIV",
        "XV" | "XVI" | "XVII" | "XVIII" | "XIX" => "XV–XIX",
        _ => "XX–XXV",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditFixKind {
    FillTotal,
    PrependZero,
    FixGroupXi,
    RecalculateSum,
    VerifyLink,
    ConfirmNote,
}

#[derive(Debug, Clone)]
pub struct AuditItem {
    pub id: usize,
    pub rule: String,
    pub title: String,
    pub severity: Severity,
    pub plaza: String,
    pub worker_name: String,
    pub message: String,
    pub actual_value: String,
    pub suggested_value: String,
    pub fix_label: String,
    pub fix_kind: AuditFixKind,
    pub resolved: bool,
    pub ignored: bool,
    pub ignore_reason: String,
}

impl AuditItem {
    pub fn is_open(&self) -> bool {
        !self.resolved && !self.ignored
    }
}

pub fn apply_audit_fix(workers: &mut [WorkerRecord], item: &mut AuditItem) {
    if let Some(w) = workers.iter_mut().find(|w| w.plaza == item.plaza) {
        match item.fix_kind {
            AuditFixKind::FillTotal | AuditFixKind::RecalculateSum => {
                w.reported_total_cents = None;
            }
            AuditFixKind::PrependZero => {
                let trimmed = w.ci.trim();
                if trimmed.len() == 10 && trimmed.chars().all(|c| c.is_ascii_digit()) {
                    w.ci = format!("0{trimmed}");
                }
            }
            AuditFixKind::FixGroupXi => {
                if w.salary_group == "X1" {
                    w.salary_group = "XI".to_string();
                }
            }
            AuditFixKind::VerifyLink | AuditFixKind::ConfirmNote => {}
        }
    }
    item.resolved = true;
    item.ignored = false;
    item.ignore_reason.clear();
}

pub fn undo_audit_change(workers: &mut [WorkerRecord], item: &mut AuditItem) {
    if !item.resolved {
        item.ignored = false;
        item.ignore_reason.clear();
        return;
    }
    if let Some(w) = workers.iter_mut().find(|w| w.plaza == item.plaza) {
        match item.fix_kind {
            AuditFixKind::FillTotal => w.reported_total_cents = Some(0),
            AuditFixKind::RecalculateSum => {
                w.reported_total_cents = Some(if item.plaza == "M-002" {
                    796_000
                } else {
                    608_500
                });
            }
            AuditFixKind::PrependZero => {
                if let Some(stripped) = w.ci.strip_prefix('0').filter(|s| s.len() == 10) {
                    w.ci = stripped.to_string();
                }
            }
            AuditFixKind::FixGroupXi => {
                if w.salary_group == "XI" {
                    w.salary_group = "X1".to_string();
                }
            }
            AuditFixKind::VerifyLink | AuditFixKind::ConfirmNote => {}
        }
    }
    item.resolved = false;
    item.ignored = false;
    item.ignore_reason.clear();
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
pub struct MovementRow {
    pub kind: &'static str,
    pub plaza: String,
    pub person: String,
    pub estamento: String,
    pub detail: String,
    pub delta_cents: i64,
}

#[derive(Debug, Clone)]
pub struct MonthSnapshot {
    pub code: &'static str,
    pub label: &'static str,
    pub closed: bool,
    pub workers: Vec<WorkerRecord>,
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
    pub women_count: usize,
    pub in_mission_count: usize,
    pub pluriempleo_count: usize,
    pub contrato_count: usize,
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

    pub fn coverage_pct_label(&self) -> String {
        let tenths = (self.covered_plazas * 1000 + self.total_plazas / 2)
            .checked_div(self.total_plazas)
            .unwrap_or(0);
        format!("{}.{} %", tenths / 10, tenths % 10)
    }

    pub fn women_pct_label(&self) -> String {
        format!(
            "{}.{} %",
            self.women_pct_tenths / 10,
            self.women_pct_tenths % 10
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Plaza = 0,
    Name = 1,
    Ci = 2,
    Estamento = 3,
    Category = 4,
    Group = 5,
    Cargo = 6,
    Basic = 7,
    Seniority = 8,
    Additionals = 9,
    Vinculo = 10,
    Total = 11,
}

impl SortColumn {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => SortColumn::Name,
            2 => SortColumn::Ci,
            3 => SortColumn::Estamento,
            4 => SortColumn::Category,
            5 => SortColumn::Group,
            6 => SortColumn::Cargo,
            7 => SortColumn::Basic,
            8 => SortColumn::Seniority,
            9 => SortColumn::Additionals,
            10 => SortColumn::Vinculo,
            11 => SortColumn::Total,
            _ => SortColumn::Plaza,
        }
    }
}

pub fn roman_group_rank(group: &str) -> u16 {
    match group {
        "IV" => 4,
        "V" => 5,
        "VI" => 6,
        "VII" => 7,
        "VIII" => 8,
        "IX" => 9,
        "X" => 10,
        "XI" | "X1" => 11,
        "XII" => 12,
        "XIII" => 13,
        "XIV" => 14,
        "XV" => 15,
        "XVI" => 16,
        "XVII" => 17,
        "XVIII" => 18,
        "XIX" => 19,
        "XX" => 20,
        "XXI" => 21,
        "XXII" => 22,
        "XXIII" => 23,
        "XXIV" => 24,
        "XXV" => 25,
        _ => 999,
    }
}

#[derive(Debug, Clone, Default)]
pub struct PlantillaFilter {
    pub query: String,
    pub status: String,
    pub estamento: String,
    pub category: String,
    pub group_bucket: String,
    pub vinculo: String,
    pub age_bracket: String,
    pub only_mission: bool,
    pub only_errors: bool,
}

impl PlantillaFilter {
    pub fn clear(&mut self) {
        self.query.clear();
        self.status.clear();
        self.estamento.clear();
        self.category.clear();
        self.group_bucket.clear();
        self.vinculo.clear();
        self.age_bracket.clear();
        self.only_mission = false;
        self.only_errors = false;
    }

    pub fn is_empty(&self) -> bool {
        self.query.trim().is_empty()
            && self.status.is_empty()
            && self.estamento.is_empty()
            && self.category.is_empty()
            && self.group_bucket.is_empty()
            && self.vinculo.is_empty()
            && self.age_bracket.is_empty()
            && !self.only_mission
            && !self.only_errors
    }

    pub fn matches(&self, w: &WorkerRecord, error_plazas: &HashSet<&str>) -> bool {
        if !self.status.is_empty() {
            let ok = match self.status.as_str() {
                "Cubiertas" => !w.vacant,
                "Vacantes" => w.vacant,
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        if !self.estamento.is_empty() && w.estamento != self.estamento {
            return false;
        }
        if !self.category.is_empty() && w.category != self.category {
            return false;
        }
        if !self.group_bucket.is_empty() && w.group_bucket() != self.group_bucket {
            return false;
        }
        if !self.vinculo.is_empty() {
            let ok = match self.vinculo.as_str() {
                "Adicionales" => w.vinculo == "Pluriempleo" || w.vinculo == "Contrato",
                other => !w.vacant && w.vinculo == other,
            };
            if !ok {
                return false;
            }
        }
        if !self.age_bracket.is_empty() && (w.vacant || w.age_bracket != self.age_bracket) {
            return false;
        }
        if self.only_mission && !w.in_mission {
            return false;
        }
        if self.only_errors && !error_plazas.contains(w.plaza.as_str()) {
            return false;
        }
        let q = self.query.trim().to_lowercase();
        if !q.is_empty() {
            let hit = w.full_name.to_lowercase().contains(&q)
                || w.ci.to_lowercase().contains(&q)
                || w.plaza.to_lowercase().contains(&q)
                || w.cargo.to_lowercase().contains(&q)
                || w.estamento.to_lowercase().contains(&q)
                || w.category.to_lowercase().contains(&q);
            if !hit {
                return false;
            }
        }
        true
    }
}

pub fn sort_workers(rows: &mut [&WorkerRecord], col: SortColumn, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            SortColumn::Plaza => a.plaza.cmp(&b.plaza),
            SortColumn::Name => a.full_name.to_lowercase().cmp(&b.full_name.to_lowercase()),
            SortColumn::Ci => a.ci.cmp(&b.ci).then(a.plaza.cmp(&b.plaza)),
            SortColumn::Estamento => a.estamento.cmp(&b.estamento).then(a.plaza.cmp(&b.plaza)),
            SortColumn::Category => a.category.cmp(&b.category).then(a.plaza.cmp(&b.plaza)),
            SortColumn::Group => roman_group_rank(&a.salary_group)
                .cmp(&roman_group_rank(&b.salary_group))
                .then(a.salary_group.cmp(&b.salary_group))
                .then(a.plaza.cmp(&b.plaza)),
            SortColumn::Cargo => a
                .cargo
                .to_lowercase()
                .cmp(&b.cargo.to_lowercase())
                .then(a.plaza.cmp(&b.plaza)),
            SortColumn::Basic => a.basic_cents.cmp(&b.basic_cents),
            SortColumn::Seniority => a.seniority_cents.cmp(&b.seniority_cents),
            SortColumn::Additionals => a
                .additionals_total_cents()
                .cmp(&b.additionals_total_cents()),
            SortColumn::Vinculo => a.vinculo.cmp(&b.vinculo).then(a.plaza.cmp(&b.plaza)),
            SortColumn::Total => a.total_cents().cmp(&b.total_cents()),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_comparison(rows: &mut [ComparisonRow], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.jan_covered.cmp(&b.jan_covered),
            2 => a.feb_covered.cmp(&b.feb_covered),
            3 => a.jan_payroll_cents.cmp(&b.jan_payroll_cents),
            4 => a.feb_payroll_cents.cmp(&b.feb_payroll_cents),
            5 => (a.feb_payroll_cents - a.jan_payroll_cents)
                .cmp(&(b.feb_payroll_cents - b.jan_payroll_cents)),
            _ => a.estamento.cmp(b.estamento),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_scales(rows: &mut [&ScaleRow], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.base_cents.cmp(&b.base_cents),
            2 => a.seniority_cents.cmp(&b.seniority_cents),
            3 => a.night_cents.cmp(&b.night_cents),
            4 => a.extra_cents.cmp(&b.extra_cents),
            5 => a.total_cents().cmp(&b.total_cents()),
            _ => roman_group_rank(&a.group).cmp(&roman_group_rank(&b.group)),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_activity(rows: &mut [&ActivityEntry], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.actor.to_lowercase().cmp(&b.actor.to_lowercase()),
            2 => a.action.to_lowercase().cmp(&b.action.to_lowercase()),
            _ => a.timestamp.cmp(&b.timestamp),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_audit(rows: &mut [&AuditItem], workers: &[WorkerRecord], col: i32, asc: bool) {
    let worker_name = |plaza: &str| -> String {
        workers
            .iter()
            .find(|w| w.plaza == plaza)
            .map(|w| w.full_name.to_lowercase())
            .unwrap_or_default()
    };
    let sev_rank = |a: &AuditItem| -> u8 {
        if a.resolved {
            3
        } else if a.ignored {
            2
        } else if a.severity == Severity::Error {
            0
        } else {
            1
        }
    };
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.plaza.cmp(&b.plaza),
            2 => worker_name(&a.plaza)
                .cmp(&worker_name(&b.plaza))
                .then(a.plaza.cmp(&b.plaza)),
            3 => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            4 => a
                .actual_value
                .to_lowercase()
                .cmp(&b.actual_value.to_lowercase()),
            _ => sev_rank(a).cmp(&sev_rank(b)).then(a.plaza.cmp(&b.plaza)),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_users(rows: &mut [&UserAccount], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.role.label().cmp(b.role.label()),
            2 => a.can_export.cmp(&b.can_export),
            3 => a.active.cmp(&b.active),
            _ => a
                .display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase()),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn demo_users() -> Vec<UserAccount> {
    vec![
        UserAccount {
            username: "admin".to_string(),
            display_name: "Dra. Beatriz Morales".to_string(),
            password_demo: "Admin123!".to_string(),
            role: Role::Admin,
            can_export: true,
            active: true,
        },
        UserAccount {
            username: "consulta".to_string(),
            display_name: "Lic. Luis Paredes".to_string(),
            password_demo: "Lectura123!".to_string(),
            role: Role::Reader,
            can_export: false,
            active: true,
        },
        UserAccount {
            username: "auditoria".to_string(),
            display_name: "Lic. Marta Silva".to_string(),
            password_demo: "Consulta123!".to_string(),
            role: Role::Reader,
            can_export: true,
            active: true,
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
        .find(|u| u.active && u.username.to_lowercase() == uname && u.password_demo == password)
}

#[allow(clippy::too_many_lines)]
pub fn demo_workers() -> Vec<WorkerRecord> {
    struct Seed<'a> {
        plaza: &'a str,
        name: &'a str,
        ci: &'a str,
        cargo: &'a str,
        estamento: &'a str,
        category: &'a str,
        group: &'a str,
        vinculo: &'a str,
        sex: &'static str,
        age: &'static str,
        basic: i64,
        sen: i64,
        night: i64,
        other: i64,
        in_mission: bool,
        reported: Option<i64>,
    }

    // 44 plazas cubiertas (41 personas únicas, 2 Pluriempleo, 3 Contrato, 3 en misión)
    // Suma exacta de plantilla: 24 929 000 centavos (249 290.00).
    let seeds: [Seed<'_>; 44] = [
        Seed {
            plaza: "AD-001",
            name: "Lic. Fernando Reyes Castro",
            ci: "79060211245",
            cargo: "Especialista en Economía",
            estamento: "Administrativos",
            category: "A",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 344_000,
            sen: 57_000,
            night: 42_000,
            other: 33_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-002",
            name: "Sonia Beatriz Ponce Lara",
            ci: "86101929132",
            cargo: "Técnica de Recursos Humanos",
            estamento: "Administrativos",
            category: "A",
            group: "IX",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 269_000,
            sen: 44_000,
            night: 33_000,
            other: 25_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-003",
            name: "Lorena Valdés Herrera",
            ci: "92011618778",
            cargo: "Cajera Pagadora",
            estamento: "Administrativos",
            category: "A",
            group: "VII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 236_000,
            sen: 39_000,
            night: 29_000,
            other: 22_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-004",
            name: "Esteban Cabrera Torres",
            ci: "79060211245",
            cargo: "Asistente de Archivo y Mesa",
            estamento: "Administrativos",
            category: "A",
            group: "V",
            vinculo: "Pluriempleo",
            sex: "M",
            age: "45–59",
            basic: 211_000,
            sen: 34_000,
            night: 26_000,
            other: 20_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-001",
            name: "Dra. Beatriz Morales Vega",
            ci: "74051214318",
            cargo: "Directora General",
            estamento: "Cuadros",
            category: "C",
            group: "XXV",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 690_000,
            sen: 114_000,
            night: 86_000,
            other: 66_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-002",
            name: "Dr. Héctor Salgado Ruiz",
            ci: "71082422124",
            cargo: "Subdirector de Asistencia Médica",
            estamento: "Cuadros",
            category: "C",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 603_000,
            sen: 100_000,
            night: 75_000,
            other: 58_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-003",
            name: "Lic. Martha Domínguez Cruz",
            ci: "79031510839",
            cargo: "Jefa de Enfermería",
            estamento: "Cuadros",
            category: "C",
            group: "XIX",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 517_000,
            sen: 85_000,
            night: 64_000,
            other: 50_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "E-001",
            name: "Dra. Claudia Benítez Flores",
            ci: "87081218332",
            cargo: "Estomatóloga General Integral",
            estamento: "Estomatólogos",
            category: "T",
            group: "XX",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 431_000,
            sen: 71_000,
            night: 53_000,
            other: 41_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "E-002",
            name: "Dr. Nicolás Vargas Peña",
            ci: "83010924546",
            cargo: "Especialista en Ortodoncia",
            estamento: "Estomatólogos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 514_000,
            sen: 85_000,
            night: 63_000,
            other: 49_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "E-003",
            name: "Dra. Daniela Miranda Silva",
            ci: "93052719054",
            cargo: "Especialista en Prótesis Dental",
            estamento: "Estomatólogos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 466_000,
            sen: 77_000,
            night: 58_000,
            other: 45_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-001",
            name: "Lic. Lucía Serrano Blanco",
            ci: "88022416571",
            cargo: "Lic. Enfermería Intensivista",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 503_000,
            sen: 83_000,
            night: 62_000,
            other: 48_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-002",
            name: "Lic. Patricia Campos León",
            ci: "90091322493",
            cargo: "Lic. Enfermería Quirúrgica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 449_000,
            sen: 74_000,
            night: 55_000,
            other: 43_000,
            in_mission: false,
            reported: Some(0),
        },
        Seed {
            plaza: "ES-003",
            name: "Lic. Andrés Lozano Gil",
            ci: "85041133280",
            cargo: "Lic. Enfermería Pediátrica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 451_000,
            sen: 75_000,
            night: 56_000,
            other: 43_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "ES-004",
            name: "Lic. Carmen Bravo Vela",
            ci: "76052521975",
            cargo: "Supervisora de Sala",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVI",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 432_000,
            sen: 72_000,
            night: 54_000,
            other: 42_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-005",
            name: "Lic. Tomás Guerrero Mar",
            ci: "94031965448",
            cargo: "Lic. Enfermería Clínica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 415_000,
            sen: 69_000,
            night: 51_000,
            other: 40_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-006",
            name: "Lic. Lucía Serrano Blanco",
            ci: "88022416571",
            cargo: "Coord. Turno Nocturno",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XV",
            vinculo: "Pluriempleo",
            sex: "F",
            age: "30–44",
            basic: 397_000,
            sen: 66_000,
            night: 49_000,
            other: 38_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-001",
            name: "Téc. Sofía Reyes Pardo",
            ci: "87021534559",
            cargo: "Enfermera Técnica A",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XIV",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 354_000,
            sen: 58_000,
            night: 44_000,
            other: 34_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-002",
            name: "Téc. David Vargas Cano",
            ci: "99031876542",
            cargo: "Enfermero de Guardia",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "<30",
            basic: 337_000,
            sen: 55_000,
            night: 41_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-003",
            name: "Téc. Natalia Iglesias Mora",
            ci: "3041234517",
            cargo: "Enfermera Vacunatorio",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XII",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 319_000,
            sen: 52_000,
            night: 39_000,
            other: 30_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-004",
            name: "Téc. Raúl Medina Flores",
            ci: "96091219860",
            cargo: "Enfermero Consulta Externa",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XI",
            vinculo: "Plantilla",
            sex: "M",
            age: "<30",
            basic: 304_000,
            sen: 50_000,
            night: 37_000,
            other: 29_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-005",
            name: "Téc. Valeria Ortiz Paz",
            ci: "98070998753",
            cargo: "Enfermera Polivalente",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "X",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 288_000,
            sen: 48_000,
            night: 36_000,
            other: 28_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-001",
            name: "Dr. Jorge Herrera Cruz",
            ci: "74090855662",
            cargo: "Cirujano General",
            estamento: "Médicos",
            category: "T",
            group: "XXIV",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 661_000,
            sen: 109_000,
            night: 82_000,
            other: 64_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-002",
            name: "Dra. Camila Herrera León",
            ci: "81051412355",
            cargo: "Médico Intensivista",
            estamento: "Médicos",
            category: "T",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 600_000,
            sen: 99_000,
            night: 74_000,
            other: 58_000,
            in_mission: false,
            reported: Some(796_000),
        },
        Seed {
            plaza: "M-003",
            name: "Dr. Carlos Pérez Díaz",
            ci: "86051412340",
            cargo: "Especialista Medicina Interna",
            estamento: "Médicos",
            category: "T",
            group: "XXII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 596_000,
            sen: 99_000,
            night: 74_000,
            other: 57_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "M-004",
            name: "Dra. Laura Núñez Soto",
            ci: "89072133451",
            cargo: "Especialista Pediatría",
            estamento: "Médicos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 570_000,
            sen: 94_000,
            night: 71_000,
            other: 55_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-005",
            name: "Dra. Rosa Jiménez Blanco",
            ci: "62021977899",
            cargo: "Especialista Geriatría",
            estamento: "Médicos",
            category: "T",
            group: "XXII",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 585_000,
            sen: 97_000,
            night: 72_000,
            other: 56_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-006",
            name: "Dr. Miguel Torres Lara",
            ci: "85082711226",
            cargo: "Especialista Ortopedia",
            estamento: "Médicos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 556_000,
            sen: 92_000,
            night: 69_000,
            other: 53_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-007",
            name: "Dra. Isabel Campos Mora",
            ci: "63060743219",
            cargo: "Especialista Cardiología",
            estamento: "Médicos",
            category: "T",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 618_000,
            sen: 102_000,
            night: 77_000,
            other: 59_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-008",
            name: "Dr. Pablo Aguirre Sur",
            ci: "95072843568",
            cargo: "Médico Residente",
            estamento: "Médicos",
            category: "T",
            group: "XX",
            vinculo: "Contrato",
            sex: "M",
            age: "<30",
            basic: 491_000,
            sen: 81_000,
            night: 61_000,
            other: 47_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-009",
            name: "Dra. Claudia Benítez Flores",
            ci: "87081218332",
            cargo: "Docente Asistencial",
            estamento: "Médicos",
            category: "T",
            group: "XX",
            vinculo: "Contrato",
            sex: "F",
            age: "30–44",
            basic: 476_000,
            sen: 79_000,
            night: 59_000,
            other: 46_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-001",
            name: "Víctor Márquez Sol",
            ci: "84121298012",
            cargo: "Técnico de Calderas",
            estamento: "Operarios",
            category: "O",
            group: "VIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 264_000,
            sen: 43_000,
            night: 32_000,
            other: 25_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-002",
            name: "Fabián Cruz Lago",
            ci: "71061619234",
            cargo: "Chofer de Ambulancia",
            estamento: "Operarios",
            category: "O",
            group: "VII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 248_000,
            sen: 41_000,
            night: 30_000,
            other: 23_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-003",
            name: "Marcos Rubio Cima",
            ci: "97070776880",
            cargo: "Electricista de Turno",
            estamento: "Operarios",
            category: "O",
            group: "VI",
            vinculo: "Contrato",
            sex: "M",
            age: "<30",
            basic: 230_000,
            sen: 38_000,
            night: 28_000,
            other: 22_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-001",
            name: "Nuria Gil Montes",
            ci: "64082929355",
            cargo: "Cocinera Dietética",
            estamento: "Servicios",
            category: "S",
            group: "VI",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 241_000,
            sen: 39_000,
            night: 29_000,
            other: 23_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-002",
            name: "Julia Mora Prado",
            ci: "76030309123",
            cargo: "Encargada de Lavandería",
            estamento: "Servicios",
            category: "S",
            group: "V",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 226_000,
            sen: 37_000,
            night: 28_000,
            other: 21_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-003",
            name: "Emilio Vega Norte",
            ci: "62091739444",
            cargo: "Custodio de Turno",
            estamento: "Servicios",
            category: "S",
            group: "IV",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 215_000,
            sen: 35_000,
            night: 26_000,
            other: 20_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-001",
            name: "Téc. Miguel Ángel Paredes",
            ci: "82040465422",
            cargo: "Técnico en Electromedicina",
            estamento: "Técnicos",
            category: "T",
            group: "X1",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 336_000,
            sen: 55_000,
            night: 41_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-002",
            name: "Téc. Paula Ortiz Luna",
            ci: "91081523456",
            cargo: "Técnica de Farmacia",
            estamento: "Técnicos",
            category: "T",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 340_000,
            sen: 56_000,
            night: 42_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-003",
            name: "Téc. Sergio Ibarra Pino",
            ci: "61072843510",
            cargo: "Técnico de Mantenimiento Médico",
            estamento: "Técnicos",
            category: "T",
            group: "XII",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 325_000,
            sen: 54_000,
            night: 40_000,
            other: 31_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-004",
            name: "Téc. Camila Peña Brisa",
            ci: "99050532444",
            cargo: "Técnica en Optometría",
            estamento: "Técnicos",
            category: "T",
            group: "XI",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 311_000,
            sen: 51_000,
            night: 38_000,
            other: 30_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-001",
            name: "Lic. Óscar Fuentes Castro",
            ci: "77041410234",
            cargo: "Lic. Imagenología Médica",
            estamento: "Tecnólogos",
            category: "T",
            group: "XVI",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 423_000,
            sen: 70_000,
            night: 52_000,
            other: 41_000,
            in_mission: false,
            reported: Some(608_500),
        },
        Seed {
            plaza: "TG-002",
            name: "Lic. Daniela Suárez Eco",
            ci: "89011889012",
            cargo: "Lic. Laboratorio Clínico",
            estamento: "Tecnólogos",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 415_000,
            sen: 69_000,
            night: 51_000,
            other: 40_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-003",
            name: "Lic. Mónica Vidal Flor",
            ci: "98090990111",
            cargo: "Lic. Microbiología",
            estamento: "Tecnólogos",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 389_000,
            sen: 64_000,
            night: 48_000,
            other: 37_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-004",
            name: "Lic. Iván Ramos Nube",
            ci: "60110566774",
            cargo: "Lic. Rehabilitación Física",
            estamento: "Tecnólogos",
            category: "T",
            group: "XIV",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 366_000,
            sen: 60_000,
            night: 45_000,
            other: 35_000,
            in_mission: false,
            reported: None,
        },
    ];

    let mut rows: Vec<WorkerRecord> = seeds
        .into_iter()
        .map(|s| {
            let seniority_years = (s.sen / 10_000).clamp(0, 45) as u16;
            // Reparte s.other exactamente en los campos fijos del esquema Excel.
            let rem = s.other;
            let (sium, maestria, doc, as_doc, pac_hosp, c_espc, g_elec, ptes_hosp, guayabo) =
                match s.estamento {
                    "Médicos" | "Estomatólogos" => {
                        let m = rem / 3;
                        let after_m = rem - m;
                        let d = after_m / 2;
                        (0, m, d, 0, after_m - d, 0, 0, 0, 0)
                    }
                    "Cuadros" => {
                        let m = rem / 2;
                        (0, m, 0, rem - m, 0, 0, 0, 0, 0)
                    }
                    "Enfermería Superior" | "Enfermería Técnica" => {
                        let si = rem / 2;
                        (si, 0, 0, 0, 0, 0, 0, rem - si, 0)
                    }
                    "Tecnólogos" => {
                        let c = rem / 2;
                        (0, 0, 0, 0, 0, c, rem - c, 0, 0)
                    }
                    _ => (0, 0, 0, 0, 0, 0, 0, 0, rem),
                };
            WorkerRecord {
                period: "2026-02".to_string(),
                plaza: s.plaza.to_string(),
                full_name: s.name.to_string(),
                ci: s.ci.to_string(),
                cargo: s.cargo.to_string(),
                estamento: s.estamento.to_string(),
                category: s.category.to_string(),
                salary_group: s.group.to_string(),
                vinculo: s.vinculo.to_string(),
                sex: s.sex,
                age_bracket: s.age,
                basic_cents: s.basic,
                seniority_years,
                seniority_cents: s.sen,
                special_conditions_cents: s.night,
                sium_cents: sium,
                maestria_cents: maestria,
                teaching_cat_cents: doc,
                as_doc_cents: as_doc,
                hospitalized_patients_cents: pac_hosp,
                c_espc_cents: c_espc,
                g_elec_cents: g_elec,
                ptes_hosp_cents: ptes_hosp,
                guayabo_cents: guayabo,
                reported_total_cents: s.reported,
                vacant: false,
                in_mission: s.in_mission,
                estamento_id: None,
                category_id: None,
                vinculo_id: None,
                cargo_id: None,
                extra_cents: HashMap::new(),
            }
        })
        .collect();

    // 3 plazas vacantes para completar 47 plazas totales.
    let vacancies = [
        (
            "E-004",
            "Estomatólogo de Guardia",
            "Estomatólogos",
            "T",
            "XIX",
        ),
        (
            "ET-006",
            "Enfermera Técnica de Sala",
            "Enfermería Técnica",
            "T",
            "XI",
        ),
        ("M-010", "Médico de Guardia", "Médicos", "T", "XXII"),
    ];
    for (plaza, cargo, estamento, category, group) in vacancies {
        rows.push(WorkerRecord {
            period: "2026-02".to_string(),
            plaza: plaza.to_string(),
            full_name: "Vacante".to_string(),
            ci: String::new(),
            cargo: cargo.to_string(),
            estamento: estamento.to_string(),
            category: category.to_string(),
            salary_group: group.to_string(),
            vinculo: "Plantilla".to_string(),
            sex: "—",
            age_bracket: "—",
            basic_cents: 0,
            seniority_years: 0,
            seniority_cents: 0,
            special_conditions_cents: 0,
            sium_cents: 0,
            maestria_cents: 0,
            teaching_cat_cents: 0,
            as_doc_cents: 0,
            hospitalized_patients_cents: 0,
            c_espc_cents: 0,
            g_elec_cents: 0,
            ptes_hosp_cents: 0,
            guayabo_cents: 0,
            reported_total_cents: None,
            vacant: true,
            in_mission: false,
            estamento_id: None,
            category_id: None,
            vinculo_id: None,
            cargo_id: None,
            extra_cents: HashMap::new(),
        });
    }

    rows
}

/// Construye las 8 alertas exactas del prototipo (7 errores y 1 aviso).
pub fn demo_audit_items(workers: &[WorkerRecord]) -> Vec<AuditItem> {
    let mut items = vec![
        AuditItem {
            id: 1,
            rule: "total-vacio".to_string(),
            title: "Total a cobrar vacío en Excel".to_string(),
            severity: Severity::Error,
            plaza: "ES-002".to_string(),
            worker_name: "Lic. Patricia Campos León".to_string(),
            message: "La fila no trae importe total en Excel; los conceptos suman 6 210.00."
                .to_string(),
            actual_value: "Vacío".to_string(),
            suggested_value: "6 210.00".to_string(),
            fix_label: "Completar total".to_string(),
            fix_kind: AuditFixKind::FillTotal,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 2,
            rule: "ci-sin-cero".to_string(),
            title: "CI sin cero inicial (10 dígitos)".to_string(),
            severity: Severity::Error,
            plaza: "ET-003".to_string(),
            worker_name: "Téc. Natalia Iglesias Mora".to_string(),
            message: "Al importar desde Excel se perdió el cero inicial del CI.".to_string(),
            actual_value: "3041234517".to_string(),
            suggested_value: "03041234517".to_string(),
            fix_label: "Anteponer cero inicial".to_string(),
            fix_kind: AuditFixKind::PrependZero,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 3,
            rule: "suma-no-cuadra".to_string(),
            title: "Total del Excel no cuadra con la suma".to_string(),
            severity: Severity::Error,
            plaza: "M-002".to_string(),
            worker_name: "Dra. Camila Herrera León".to_string(),
            message: "El Excel indica 7 960.00, pero la suma real da 8 310.00 (dif. -350.00)."
                .to_string(),
            actual_value: "7 960.00".to_string(),
            suggested_value: "8 310.00".to_string(),
            fix_label: "Recalcular total".to_string(),
            fix_kind: AuditFixKind::RecalculateSum,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 4,
            rule: "grupo-invalido".to_string(),
            title: "Grupo salarial inválido (\"X1\")".to_string(),
            severity: Severity::Error,
            plaza: "TC-001".to_string(),
            worker_name: "Téc. Miguel Ángel Paredes".to_string(),
            message: "Error de escritura (\"X1\" en lugar de \"XI\") fuera de la escala."
                .to_string(),
            actual_value: "X1".to_string(),
            suggested_value: "XI".to_string(),
            fix_label: "Cambiar a XI".to_string(),
            fix_kind: AuditFixKind::FixGroupXi,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 5,
            rule: "suma-no-cuadra".to_string(),
            title: "Total del Excel no cuadra con la suma".to_string(),
            severity: Severity::Error,
            plaza: "TG-001".to_string(),
            worker_name: "Lic. Óscar Fuentes Castro".to_string(),
            message: "El Excel indica 6 085.00, pero la suma real da 5 860.00 (dif. +225.00)."
                .to_string(),
            actual_value: "6 085.00".to_string(),
            suggested_value: "5 860.00".to_string(),
            fix_label: "Recalcular total".to_string(),
            fix_kind: AuditFixKind::RecalculateSum,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
    ];

    let cis: Vec<&str> = workers
        .iter()
        .filter(|w| !w.vacant)
        .map(|w| w.ci.as_str())
        .collect();
    let mut next_id = 6usize;
    for finding in duplicate_ci_findings(&cis) {
        let Some(w) = workers
            .iter()
            .rev()
            .find(|w| !w.vacant && !w.ci.is_empty() && finding.message.contains(&w.ci))
        else {
            continue;
        };
        let is_authorized_note = w.plaza == "ES-006";
        let (rule, title, severity, msg, suggested, fix_label, fix_kind) = if is_authorized_note {
            (
                "pluriempleo-verificar".to_string(),
                "Plaza secundaria por confirmar".to_string(),
                Severity::Warning,
                format!(
                    "Comparte el CI {} con ES-001 bajo modalidad Pluriempleo.",
                    w.ci
                ),
                "Confirmar expediente".to_string(),
                "Confirmar".to_string(),
                AuditFixKind::ConfirmNote,
            )
        } else {
            (
                finding.rule.to_string(),
                "CI duplicado en plantilla".to_string(),
                finding.severity,
                finding.message,
                format!("Confirmar {}", w.vinculo.to_lowercase()),
                "Verificar vínculo".to_string(),
                AuditFixKind::VerifyLink,
            )
        };
        items.push(AuditItem {
            id: next_id,
            rule,
            title,
            severity,
            plaza: w.plaza.clone(),
            worker_name: w.full_name.clone(),
            message: msg,
            actual_value: if is_authorized_note {
                "2 plazas".to_string()
            } else {
                w.ci.clone()
            },
            suggested_value: suggested,
            fix_label,
            fix_kind,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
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

/// Construye instantáneas mensuales cerradas ficticias para el comparativo entre meses.
pub fn build_closed_snapshots(active_workers: &[WorkerRecord]) -> Vec<MonthSnapshot> {
    let mut jan: Vec<WorkerRecord> = active_workers
        .iter()
        .map(|w| {
            let mut copy = w.clone();
            copy.period = PREV_PERIOD.to_string();
            match copy.plaza.as_str() {
                "M-008" | "AD-004" => {
                    copy.vacant = true;
                    copy.full_name = "Vacante".to_string();
                    copy.ci.clear();
                    copy.basic_cents = 0;
                    copy.seniority_years = 0;
                    copy.seniority_cents = 0;
                    copy.special_conditions_cents = 0;
                    copy.sium_cents = 0;
                    copy.maestria_cents = 0;
                    copy.teaching_cat_cents = 0;
                    copy.as_doc_cents = 0;
                    copy.hospitalized_patients_cents = 0;
                    copy.c_espc_cents = 0;
                    copy.g_elec_cents = 0;
                    copy.ptes_hosp_cents = 0;
                    copy.guayabo_cents = 0;
                    copy.reported_total_cents = None;
                }
                "E-004" => {
                    copy.vacant = false;
                    copy.full_name = "Dr. Jorge Mena Ruiz".to_string();
                    copy.ci = "86031245789".to_string();
                    copy.basic_cents = 312_000;
                    copy.seniority_years = 0;
                    copy.seniority_cents = 0;
                    copy.reported_total_cents = Some(312_000);
                }
                "C-001" => {
                    copy.seniority_cents = (copy.seniority_cents - 70_000).max(0);
                    copy.reported_total_cents = None;
                }
                "TG-001" => {
                    copy.basic_cents = (copy.basic_cents - 60_000).max(0);
                    copy.reported_total_cents = None;
                }
                "ES-003" => {
                    copy.in_mission = false;
                }
                _ => {}
            }
            copy
        })
        .collect();
    jan.sort_by(|a, b| a.plaza.cmp(&b.plaza));

    let mut dec = jan.clone();
    for w in &mut dec {
        w.period = OLDER_PERIOD.to_string();
        match w.plaza.as_str() {
            "OP-002" => {
                w.vacant = true;
                w.full_name = "Vacante".to_string();
                w.ci.clear();
                w.basic_cents = 0;
                w.seniority_cents = 0;
                w.reported_total_cents = None;
            }
            "M-001" => {
                w.basic_cents = (w.basic_cents - 45_000).max(0);
                w.reported_total_cents = None;
            }
            "S-001" => {
                w.seniority_cents = (w.seniority_cents - 22_000).max(0);
                w.reported_total_cents = None;
            }
            _ => {}
        }
    }

    vec![
        MonthSnapshot {
            code: OLDER_PERIOD,
            label: OLDER_MONTH,
            closed: true,
            workers: dec,
        },
        MonthSnapshot {
            code: PREV_PERIOD,
            label: PREV_MONTH,
            closed: true,
            workers: jan,
        },
    ]
}

/// Compara dos instantáneas mensuales persona por persona usando el código de plaza.
pub fn compare_snapshots(
    base: &[WorkerRecord],
    target: &[WorkerRecord],
) -> (
    Vec<ComparisonRow>,
    Vec<MovementRow>,
    usize,
    usize,
    usize,
    usize,
) {
    let mut rows = Vec::with_capacity(ESTAMENTOS.len());
    for est in ESTAMENTOS {
        let base_cov = base
            .iter()
            .filter(|w| w.estamento == est && !w.vacant)
            .count();
        let tgt_cov = target
            .iter()
            .filter(|w| w.estamento == est && !w.vacant)
            .count();
        let base_pay: i64 = base
            .iter()
            .filter(|w| w.estamento == est)
            .map(WorkerRecord::total_cents)
            .sum();
        let tgt_pay: i64 = target
            .iter()
            .filter(|w| w.estamento == est)
            .map(WorkerRecord::total_cents)
            .sum();
        rows.push(ComparisonRow {
            estamento: est,
            jan_covered: base_cov,
            feb_covered: tgt_cov,
            jan_payroll_cents: base_pay,
            feb_payroll_cents: tgt_pay,
        });
    }

    let base_map: HashMap<&str, &WorkerRecord> =
        base.iter().map(|w| (w.plaza.as_str(), w)).collect();
    let tgt_map: HashMap<&str, &WorkerRecord> =
        target.iter().map(|w| (w.plaza.as_str(), w)).collect();

    let mut all_plazas: Vec<&str> = base_map
        .keys()
        .chain(tgt_map.keys())
        .copied()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    all_plazas.sort_unstable();

    let mut movements = Vec::new();
    let mut altas = 0usize;
    let mut bajas = 0usize;

    for plaza in all_plazas {
        match (base_map.get(plaza).copied(), tgt_map.get(plaza).copied()) {
            (None, Some(t)) if !t.vacant => {
                altas += 1;
                movements.push(MovementRow {
                    kind: "ALTA",
                    plaza: t.plaza.clone(),
                    person: t.full_name.clone(),
                    estamento: t.estamento.clone(),
                    detail: format!("Alta en plantilla ({}, Grupo {}).", t.cargo, t.salary_group),
                    delta_cents: t.total_cents(),
                });
            }
            (Some(b), None) if !b.vacant => {
                bajas += 1;
                movements.push(MovementRow {
                    kind: "BAJA",
                    plaza: b.plaza.clone(),
                    person: b.full_name.clone(),
                    estamento: b.estamento.clone(),
                    detail: format!("Plaza liberada ({}).", b.cargo),
                    delta_cents: -b.total_cents(),
                });
            }
            (Some(b), Some(t)) => {
                let delta = t.total_cents() - b.total_cents();
                if b.vacant && !t.vacant {
                    altas += 1;
                    movements.push(MovementRow {
                        kind: "ALTA",
                        plaza: t.plaza.clone(),
                        person: t.full_name.clone(),
                        estamento: t.estamento.clone(),
                        detail: format!(
                            "Cobertura por {} ({}, Grupo {}).",
                            t.vinculo, t.cargo, t.salary_group
                        ),
                        delta_cents: delta,
                    });
                } else if !b.vacant && t.vacant {
                    bajas += 1;
                    movements.push(MovementRow {
                        kind: "BAJA",
                        plaza: t.plaza.clone(),
                        person: b.full_name.clone(),
                        estamento: t.estamento.clone(),
                        detail: format!("Baja registrada; plaza de {} liberada.", b.cargo),
                        delta_cents: delta,
                    });
                } else if delta != 0
                    || b.in_mission != t.in_mission
                    || b.salary_group != t.salary_group
                {
                    let detail = if b.in_mission != t.in_mission {
                        if t.in_mission {
                            "Inicio de misión externa manteniendo plaza activa.".to_string()
                        } else {
                            "Retorno de misión externa a plaza activa.".to_string()
                        }
                    } else if b.salary_group != t.salary_group {
                        format!(
                            "Cambio de grupo salarial ({} → {}) en {}.",
                            b.salary_group, t.salary_group, t.cargo
                        )
                    } else {
                        format!(
                            "Variación salarial en {}: {} → {}.",
                            t.cargo,
                            format_cents(b.total_cents()),
                            format_cents(t.total_cents())
                        )
                    };
                    movements.push(MovementRow {
                        kind: "CAMBIO",
                        plaza: t.plaza.clone(),
                        person: t.full_name.clone(),
                        estamento: t.estamento.clone(),
                        detail,
                        delta_cents: delta,
                    });
                }
            }
            _ => {}
        }
    }

    let base_total_cov = base.iter().filter(|w| !w.vacant).count();
    let tgt_total_cov = target.iter().filter(|w| !w.vacant).count();
    (rows, movements, altas, bajas, base_total_cov, tgt_total_cov)
}

/// Recalcula salarios base únicamente en el mes activo; nunca altera meses cerrados.
pub fn recalculate_workers_from_scales(workers: &mut [WorkerRecord], scales: &[ScaleRow]) -> usize {
    let map: HashMap<&str, i64> = scales
        .iter()
        .map(|s| (s.group.as_str(), s.base_cents))
        .collect();
    let mut updated = 0usize;
    for w in workers.iter_mut() {
        if w.vacant || w.period != ACTIVE_PERIOD {
            continue;
        }
        if let Some(&new_base) = map.get(w.salary_group.as_str()) {
            if w.basic_cents != new_base {
                w.basic_cents = new_base;
                w.reported_total_cents = None;
                updated += 1;
            }
        }
    }
    updated
}

pub fn audit_kind_label(rule: &str) -> &'static str {
    match rule {
        "ci-sin-cero" | "ci-duplicado" => "CI",
        "total-vacio" | "suma-no-cuadra" => "Totales",
        "grupo-invalido" => "Escala",
        _ => "Vínculo",
    }
}

/// Reconstruye alertas de auditoría reales sobre la plantilla activa.
pub fn rebuild_audit_items(workers: &[WorkerRecord], prev: &[AuditItem]) -> Vec<AuditItem> {
    let ignored_map: HashMap<(String, String), String> = prev
        .iter()
        .filter(|a| a.ignored)
        .map(|a| ((a.rule.clone(), a.plaza.clone()), a.ignore_reason.clone()))
        .collect();

    let mut items = Vec::new();
    let mut next_id = 1usize;
    let valid_groups: HashSet<&str> = [
        "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII",
        "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV", "XXV",
    ]
    .into_iter()
    .collect();

    let mut ci_map: HashMap<&str, Vec<&WorkerRecord>> = HashMap::new();
    for w in workers.iter().filter(|w| !w.vacant) {
        let ci = w.ci.trim();
        if !ci.is_empty() {
            ci_map.entry(ci).or_default().push(w);
        }
        if w.reported_total_cents == Some(0) {
            let calc = format_cents(w.total_cents());
            let key = ("total-vacio".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "total-vacio".to_string(),
                title: "Total a cobrar vacío en Excel".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: format!("La fila no trae total en Excel; los conceptos suman {calc}."),
                actual_value: "Vacío".to_string(),
                suggested_value: calc,
                fix_label: "Completar total".to_string(),
                fix_kind: AuditFixKind::FillTotal,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        } else if let Some(rep) = w.reported_total_cents {
            let calc = w.total_cents();
            if rep != calc {
                let diff = format_cents(rep - calc);
                let key = ("suma-no-cuadra".to_string(), w.plaza.clone());
                let ignored = ignored_map.contains_key(&key);
                let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
                items.push(AuditItem {
                    id: next_id,
                    rule: "suma-no-cuadra".to_string(),
                    title: "Total del Excel no cuadra con la suma".to_string(),
                    severity: Severity::Error,
                    plaza: w.plaza.clone(),
                    worker_name: w.full_name.clone(),
                    message: format!(
                        "El Excel indica {}, pero la suma real da {} (dif. {diff}).",
                        format_cents(rep),
                        format_cents(calc)
                    ),
                    actual_value: format_cents(rep),
                    suggested_value: format_cents(calc),
                    fix_label: "Recalcular suma".to_string(),
                    fix_kind: AuditFixKind::RecalculateSum,
                    resolved: false,
                    ignored,
                    ignore_reason,
                });
                next_id += 1;
            }
        }
        if !ci.is_empty() && ci.len() == 10 && ci.chars().all(|c| c.is_ascii_digit()) {
            let key = ("ci-sin-cero".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "ci-sin-cero".to_string(),
                title: "CI sin cero inicial (10 dígitos)".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: "Al importar desde Excel se perdió el cero inicial del CI.".to_string(),
                actual_value: ci.to_string(),
                suggested_value: format!("0{ci}"),
                fix_label: "Anteponer cero inicial".to_string(),
                fix_kind: AuditFixKind::PrependZero,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        }
        if !valid_groups.contains(w.salary_group.as_str()) {
            let suggestion = if w.salary_group == "X1" {
                "XI"
            } else {
                "Revisar"
            };
            let key = ("grupo-invalido".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "grupo-invalido".to_string(),
                title: "Grupo salarial no válido".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: format!(
                    "El grupo '{}' no pertenece a la escala oficial IV–XXV.",
                    w.salary_group
                ),
                actual_value: w.salary_group.clone(),
                suggested_value: suggestion.to_string(),
                fix_label: "Corregir grupo".to_string(),
                fix_kind: AuditFixKind::FixGroupXi,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        }
    }

    let mut dup_cis: Vec<&str> = ci_map
        .iter()
        .filter(|(_, list)| list.len() > 1)
        .map(|(&ci, _)| ci)
        .collect();
    dup_cis.sort_unstable();
    for ci in dup_cis {
        let list = &ci_map[ci];
        let all_pluri = list
            .iter()
            .all(|w| w.vinculo == "Pluriempleo" || w.plaza == "M-001");
        let w = list[0];
        let rule = if all_pluri {
            "pluriempleo-dup"
        } else {
            "ci-duplicado"
        };
        let key = (rule.to_string(), w.plaza.clone());
        let ignored = ignored_map.contains_key(&key);
        let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
        items.push(AuditItem {
            id: next_id,
            rule: rule.to_string(),
            title: format!("CI repetido en {} plazas", list.len()),
            severity: if all_pluri {
                Severity::Warning
            } else {
                Severity::Error
            },
            plaza: w.plaza.clone(),
            worker_name: w.full_name.clone(),
            message: format!("El CI {ci} aparece en {} registros activos.", list.len()),
            actual_value: ci.to_string(),
            suggested_value: "Verificar vínculo".to_string(),
            fix_label: "Confirmar vínculo".to_string(),
            fix_kind: AuditFixKind::VerifyLink,
            resolved: false,
            ignored,
            ignore_reason,
        });
        next_id += 1;
    }

    items
}

pub fn compute_dashboard_stats(workers: &[WorkerRecord], audit: &[AuditItem]) -> DashboardStats {
    compute_dashboard_stats_with_schema(workers, audit, &[])
}

pub fn compute_dashboard_stats_with_schema(
    workers: &[WorkerRecord],
    audit: &[AuditItem],
    schema: &[SchemaColumnDef],
) -> DashboardStats {
    let total_plazas = workers.len();
    let covered_plazas = workers.iter().filter(|w| !w.vacant).count();
    let vacant_plazas = total_plazas - covered_plazas;

    let mut seen_ci: HashSet<String> = HashSet::new();
    let mut women = 0usize;
    let mut in_mission = 0usize;
    let mut pluriempleo = 0usize;
    let mut contrato = 0usize;

    for w in workers.iter().filter(|w| !w.vacant) {
        if w.vinculo == "Pluriempleo" {
            pluriempleo += 1;
        } else if w.vinculo == "Contrato" {
            contrato += 1;
        }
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
    let women_pct_tenths = (women * 1000 + unique_persons / 2)
        .checked_div(unique_persons)
        .unwrap_or(0);

    let basic_total_cents: i64 = workers.iter().map(|w| w.basic_cents).sum();
    let seniority_total_cents: i64 = workers.iter().map(|w| w.seniority_cents).sum();
    let night_total_cents: i64 = workers.iter().map(|w| w.special_conditions_cents).sum();
    let other_total_cents: i64 = workers
        .iter()
        .map(WorkerRecord::additional_fixed_cents)
        .sum();
    let total_payroll_cents: i64 = workers
        .iter()
        .map(|w| w.total_cents_with_schema(schema))
        .sum();

    let active_errors = audit
        .iter()
        .filter(|a| a.is_open() && a.severity == Severity::Error)
        .count();
    let active_warnings = audit
        .iter()
        .filter(|a| a.is_open() && a.severity == Severity::Warning)
        .count();

    DashboardStats {
        total_plazas,
        covered_plazas,
        vacant_plazas,
        unique_persons,
        women_count: women,
        in_mission_count: in_mission,
        pluriempleo_count: pluriempleo,
        contrato_count: contrato,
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

fn plaza_prefix_for(estamento: &str) -> &'static str {
    match estamento {
        "Cuadros" => "C",
        "Médicos" => "M",
        "Estomatólogos" => "E",
        "Enfermería Superior" => "ES",
        "Enfermería Técnica" => "ET",
        "Tecnólogos" => "TG",
        "Técnicos" => "TC",
        "Operarios" => "OP",
        "Servicios" => "SE",
        _ => "AD",
    }
}

pub fn suggest_next_plaza(workers: &[WorkerRecord], estamento: &str) -> String {
    let prefix = plaza_prefix_for(estamento);
    let pattern = format!("{prefix}-");
    let max_num = workers
        .iter()
        .filter_map(|w| w.plaza.strip_prefix(&pattern))
        .filter_map(|n| n.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}-{:03}", max_num + 1)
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

pub fn build_clean_template_tsv() -> String {
    let headers: Vec<&str> = FIXED_EXCEL_COLUMNS.iter().map(|f| f.excel_header).collect();
    let mut out = headers.join("\t");
    out.push('\n');
    out
}

pub fn build_demo_export_tsv(workers: &[WorkerRecord]) -> String {
    let mut out = build_clean_template_tsv();
    for w in workers {
        let reported = w
            .reported_total_cents
            .map_or_else(|| format_cents(w.total_cents()), format_cents);
        let link = if w.in_mission {
            format!("{} / Misión", w.vinculo)
        } else {
            w.vinculo.clone()
        };
        let row = [
            w.period.as_str(),
            w.plaza.as_str(),
            w.estamento.as_str(),
            link.as_str(),
            w.full_name.as_str(),
            w.category.as_str(),
            w.salary_group.as_str(),
            w.ci.as_str(),
            w.cargo.as_str(),
        ];
        let nums = [
            format_cents(w.basic_cents),
            w.seniority_years.to_string(),
            format_cents(w.seniority_cents),
            format_cents(w.special_conditions_cents),
            format_cents(w.sium_cents),
            format_cents(w.maestria_cents),
            format_cents(w.teaching_cat_cents),
            format_cents(w.as_doc_cents),
            format_cents(w.hospitalized_patients_cents),
            format_cents(w.c_espc_cents),
            format_cents(w.g_elec_cents),
            format_cents(w.ptes_hosp_cents),
            format_cents(w.guayabo_cents),
            reported,
        ];
        out.push_str(&row.join("\t"));
        out.push('\t');
        out.push_str(&nums.join("\t"));
        out.push('\n');
    }
    out
}

pub fn audit_error_mapping(rule: &str) -> (&'static str, &'static str) {
    match rule {
        "total-vacio" | "suma-no-cuadra" => ("Total a cobrar", "total_a_cobrar_cents"),
        "ci-sin-cero" | "ci-duplicado" => ("CI", "ci"),
        "grupo-invalido" => ("Grupo salarial", "grupo_salarial"),
        _ => ("Vínculo / Misión", "vinculo"),
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r', ';']) {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

fn is_csv_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

pub fn build_clean_template_csv() -> String {
    let mut out = String::from('\u{feff}');
    let headers: Vec<String> = FIXED_EXCEL_COLUMNS
        .iter()
        .map(|f| csv_escape(f.excel_header))
        .collect();
    out.push_str(&headers.join(","));
    out.push('\n');
    out
}

pub fn build_demo_export_csv(workers: &[WorkerRecord]) -> String {
    let mut out = build_clean_template_csv();
    for w in workers {
        let reported = w
            .reported_total_cents
            .map_or_else(|| format_cents(w.total_cents()), format_cents);
        let link = if w.in_mission {
            format!("{} / Misión", w.vinculo)
        } else {
            w.vinculo.clone()
        };
        let fields = [
            w.period.clone(),
            w.plaza.clone(),
            w.estamento.clone(),
            link,
            w.full_name.clone(),
            w.category.clone(),
            w.salary_group.clone(),
            format!("'{}", w.ci),
            w.cargo.clone(),
            format_cents(w.basic_cents),
            w.seniority_years.to_string(),
            format_cents(w.seniority_cents),
            format_cents(w.special_conditions_cents),
            format_cents(w.sium_cents),
            format_cents(w.maestria_cents),
            format_cents(w.teaching_cat_cents),
            format_cents(w.as_doc_cents),
            format_cents(w.hospitalized_patients_cents),
            format_cents(w.c_espc_cents),
            format_cents(w.g_elec_cents),
            format_cents(w.ptes_hosp_cents),
            format_cents(w.guayabo_cents),
            reported,
        ];
        let escaped: Vec<String> = fields.iter().map(|v| csv_escape(v)).collect();
        out.push_str(&escaped.join(","));
        out.push('\n');
    }
    out
}

pub fn build_errors_export_tsv(audit: &[AuditItem]) -> String {
    let mut out = String::from(
        "Plaza\tTrabajador\tSeveridad\tRegla\tColumna Excel\tColumna fija BD\t\
         Valor actual\tSugerencia\tDetalle\n",
    );
    for a in audit.iter().filter(|item| item.is_open()) {
        let (col_name, db_col) = audit_error_mapping(&a.rule);
        let row = [
            a.plaza.as_str(),
            a.worker_name.as_str(),
            a.severity.label(),
            a.rule.as_str(),
            col_name,
            db_col,
            a.actual_value.as_str(),
            a.suggested_value.as_str(),
            a.message.as_str(),
        ];
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

pub fn build_errors_export_csv(audit: &[AuditItem]) -> String {
    let mut out = String::from(
        "\u{feff}Plaza,Trabajador,Severidad,Regla,Columna Excel,Columna fija BD,\
         Valor actual,Sugerencia,Detalle\n",
    );
    for a in audit.iter().filter(|item| item.is_open()) {
        let (col_name, db_col) = audit_error_mapping(&a.rule);
        let row = [
            csv_escape(&a.plaza),
            csv_escape(&a.worker_name),
            csv_escape(a.severity.label()),
            csv_escape(&a.rule),
            csv_escape(col_name),
            csv_escape(db_col),
            csv_escape(&a.actual_value),
            csv_escape(&a.suggested_value),
            csv_escape(&a.message),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn write_export_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {e}"))?;
    }
    fs::write(path, content).map_err(|e| format!("No se pudo escribir el archivo: {e}"))
}

pub fn is_xlsx_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
}

fn write_workers_sheet(
    sheet: &mut rust_xlsxwriter::Worksheet,
    tab_name: &str,
    workers: &[WorkerRecord],
) -> Result<(), String> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder};

    let safe_name: String = tab_name
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
        .take(31)
        .collect();
    sheet
        .set_name(&safe_name)
        .map_err(|e| format!("No se pudo nombrar la hoja Excel: {e}"))?;

    let title_fmt = Format::new()
        .set_bold()
        .set_font_size(14)
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(0x0F5132))
        .set_align(FormatAlign::VerticalCenter);
    let header_fmt = Format::new()
        .set_bold()
        .set_text_wrap()
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(0x146C43))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);
    let section_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x0F5132))
        .set_background_color(Color::RGB(0xE8F3EE))
        .set_border(FormatBorder::Thin);
    let text_fmt = Format::new().set_border(FormatBorder::Thin);
    let center_fmt = Format::new()
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let ci_fmt = Format::new()
        .set_num_format("@")
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let int_fmt = Format::new()
        .set_num_format("0")
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let money_fmt = Format::new()
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right)
        .set_border(FormatBorder::Thin);
    let total_lbl_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_border_top(FormatBorder::Medium)
        .set_border_bottom(FormatBorder::Double);
    let total_money_fmt = Format::new()
        .set_bold()
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right)
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_border_top(FormatBorder::Medium)
        .set_border_bottom(FormatBorder::Double);

    let last_col = (FIXED_EXCEL_COLUMNS.len() - 1) as u16;
    sheet
        .merge_range(
            0,
            0,
            0,
            last_col,
            &format!("RH Salud — {tab_name} (esquema fijo de 23 columnas)"),
            &title_fmt,
        )
        .map_err(|e| format!("No se pudo escribir título Excel: {e}"))?;
    sheet
        .set_row_height(0, 26)
        .map_err(|e| format!("Error de formato de fila: {e}"))?;
    sheet
        .set_row_height(1, 30)
        .map_err(|e| format!("Error de formato de fila: {e}"))?;

    let col_widths: [f64; 23] = [
        11.0, 10.0, 20.0, 16.0, 30.0, 7.0, 10.0, 14.5, 24.0, 14.0, 10.0, 13.0, 14.0, 11.0, 11.0,
        12.0, 11.0, 12.0, 11.0, 11.0, 11.0, 11.0, 14.5,
    ];
    for (col_idx, field) in FIXED_EXCEL_COLUMNS.iter().enumerate() {
        let c = col_idx as u16;
        sheet
            .write_string_with_format(1, c, field.excel_header, &header_fmt)
            .map_err(|e| format!("Error al escribir encabezado Excel: {e}"))?;
        let width = col_widths.get(col_idx).copied().unwrap_or(14.0);
        sheet
            .set_column_width(c, width)
            .map_err(|e| format!("Error al ajustar ancho de columna: {e}"))?;
    }

    let mut row_idx: u32 = 2;
    let mut sum_basic = 0i64;
    let mut sum_sen = 0i64;
    let mut sum_total = 0i64;

    for est in ESTAMENTOS {
        let group: Vec<&WorkerRecord> = workers.iter().filter(|w| w.estamento == est).collect();
        if group.is_empty() {
            continue;
        }
        sheet
            .merge_range(
                row_idx,
                0,
                row_idx,
                last_col,
                &format!("ESTAMENTO: {} ({} plazas)", est.to_uppercase(), group.len()),
                &section_fmt,
            )
            .map_err(|e| format!("Error al escribir separador de estamento: {e}"))?;
        row_idx += 1;

        for w in group {
            let link = if w.in_mission {
                format!("{} / Misión", w.vinculo)
            } else {
                w.vinculo.clone()
            };
            let total_cents = w.reported_total_cents.unwrap_or_else(|| w.total_cents());
            sum_basic += w.basic_cents;
            sum_sen += w.seniority_cents;
            sum_total += total_cents;

            sheet
                .write_string_with_format(row_idx, 0, &w.period, &center_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 1, &w.plaza, &center_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 2, &w.estamento, &text_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 3, &link, &center_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 4, &w.full_name, &text_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 5, &w.category, &center_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 6, &w.salary_group, &center_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 7, &w.ci, &ci_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_string_with_format(row_idx, 8, &w.cargo, &text_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_number_with_format(row_idx, 9, w.basic_cents as f64 / 100.0, &money_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            sheet
                .write_number_with_format(row_idx, 10, f64::from(w.seniority_years), &int_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
            let money_cols = [
                (11, w.seniority_cents),
                (12, w.special_conditions_cents),
                (13, w.sium_cents),
                (14, w.maestria_cents),
                (15, w.teaching_cat_cents),
                (16, w.as_doc_cents),
                (17, w.hospitalized_patients_cents),
                (18, w.c_espc_cents),
                (19, w.g_elec_cents),
                (20, w.ptes_hosp_cents),
                (21, w.guayabo_cents),
                (22, total_cents),
            ];
            for (c, cents) in money_cols {
                sheet
                    .write_number_with_format(row_idx, c, cents as f64 / 100.0, &money_fmt)
                    .map_err(|e| format!("Error Excel: {e}"))?;
            }
            row_idx += 1;
        }
    }

    sheet
        .merge_range(
            row_idx,
            0,
            row_idx,
            8,
            &format!("TOTAL GENERAL ({} plazas)", workers.len()),
            &total_lbl_fmt,
        )
        .map_err(|e| format!("Error al escribir fila de totales: {e}"))?;
    sheet
        .write_number_with_format(row_idx, 9, sum_basic as f64 / 100.0, &total_money_fmt)
        .map_err(|e| format!("Error Excel: {e}"))?;
    sheet
        .write_string_with_format(row_idx, 10, "", &total_lbl_fmt)
        .map_err(|e| format!("Error Excel: {e}"))?;
    sheet
        .write_number_with_format(row_idx, 11, sum_sen as f64 / 100.0, &total_money_fmt)
        .map_err(|e| format!("Error Excel: {e}"))?;
    for c in 12..22 {
        sheet
            .write_string_with_format(row_idx, c, "", &total_lbl_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
    }
    sheet
        .write_number_with_format(row_idx, 22, sum_total as f64 / 100.0, &total_money_fmt)
        .map_err(|e| format!("Error Excel: {e}"))?;

    sheet.set_freeze_panes(2, 0).ok();
    sheet
        .autofilter(1, 0, row_idx.saturating_sub(1), last_col)
        .ok();
    Ok(())
}

pub fn export_months_xlsx(path: &Path, months: &[(&str, &[WorkerRecord])]) -> Result<(), String> {
    use rust_xlsxwriter::Workbook;

    if months.is_empty() {
        return Err("No hay meses seleccionados para exportar.".to_string());
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {e}"))?;
    }
    let mut workbook = Workbook::new();
    for (tab_name, workers) in months {
        let sheet = workbook.add_worksheet();
        write_workers_sheet(sheet, tab_name, workers)?;
    }
    workbook
        .save(path)
        .map_err(|e| format!("No se pudo guardar el archivo .xlsx: {e}"))
}

pub fn export_template_xlsx(path: &Path) -> Result<(), String> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {e}"))?;
    }
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Plantilla limpia")
        .map_err(|e| format!("Error al crear hoja plantilla: {e}"))?;
    let header_fmt = Format::new()
        .set_bold()
        .set_text_wrap()
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(0x146C43))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);
    let ci_fmt = Format::new().set_num_format("@");
    let money_fmt = Format::new().set_num_format("#,##0.00");

    sheet
        .set_row_height(0, 30)
        .map_err(|e| format!("Error de fila Excel: {e}"))?;
    for (i, field) in FIXED_EXCEL_COLUMNS.iter().enumerate() {
        let c = i as u16;
        sheet
            .write_string_with_format(0, c, field.excel_header, &header_fmt)
            .map_err(|e| format!("Error al escribir encabezado: {e}"))?;
        let w = if i == 4 {
            28.0
        } else if i == 8 {
            24.0
        } else {
            14.0
        };
        sheet
            .set_column_width(c, w)
            .map_err(|e| format!("Error al ajustar columna: {e}"))?;
    }
    sheet.set_column_format(7, &ci_fmt).ok();
    sheet.set_column_format(9, &money_fmt).ok();
    for c in 11..=22 {
        sheet.set_column_format(c, &money_fmt).ok();
    }
    sheet.set_freeze_panes(1, 0).ok();
    workbook
        .save(path)
        .map_err(|e| format!("No se pudo guardar la plantilla .xlsx: {e}"))
}

pub fn export_errors_xlsx(path: &Path, audit: &[AuditItem]) -> Result<(), String> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {e}"))?;
    }
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Errores de Auditoría")
        .map_err(|e| format!("Error al crear hoja de errores: {e}"))?;
    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(0x842029))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let err_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x842029))
        .set_background_color(Color::RGB(0xF8D7DA))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let warn_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0x664D03))
        .set_background_color(Color::RGB(0xFFF3CD))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let cell_fmt = Format::new().set_border(FormatBorder::Thin);

    let headers = [
        "Plaza",
        "Trabajador",
        "Severidad",
        "Tipo",
        "Columna Excel",
        "Valor actual",
        "Sugerencia",
        "Detalle",
    ];
    let widths = [11.0, 26.0, 11.0, 11.0, 18.0, 16.0, 16.0, 46.0];
    for (i, h) in headers.iter().enumerate() {
        let c = i as u16;
        sheet
            .write_string_with_format(0, c, *h, &header_fmt)
            .map_err(|e| format!("Error al escribir encabezado: {e}"))?;
        sheet.set_column_width(c, widths[i]).ok();
    }
    let mut row_idx = 1u32;
    for a in audit.iter().filter(|item| item.is_open()) {
        let (col_name, _) = audit_error_mapping(&a.rule);
        let sev_fmt = if a.severity == Severity::Error {
            &err_fmt
        } else {
            &warn_fmt
        };
        sheet
            .write_string_with_format(row_idx, 0, &a.plaza, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 1, &a.worker_name, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 2, a.severity.label(), sev_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 3, audit_kind_label(&a.rule), &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 4, col_name, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 5, &a.actual_value, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 6, &a.suggested_value, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        sheet
            .write_string_with_format(row_idx, 7, &a.message, &cell_fmt)
            .map_err(|e| format!("Error Excel: {e}"))?;
        row_idx += 1;
    }
    sheet.set_freeze_panes(1, 0).ok();
    sheet
        .autofilter(0, 0, row_idx.saturating_sub(1), (headers.len() - 1) as u16)
        .ok();
    workbook
        .save(path)
        .map_err(|e| format!("No se pudo guardar la lista de errores .xlsx: {e}"))
}

pub fn export_months_to_path(
    path: &Path,
    months: &[(&str, &[WorkerRecord])],
) -> Result<(), String> {
    if is_xlsx_path(path) || months.len() > 1 {
        return export_months_xlsx(path, months);
    }
    let Some((_, workers)) = months.first() else {
        return Err("No hay meses seleccionados para exportar.".to_string());
    };
    let content = if is_csv_path(path) {
        build_demo_export_csv(workers)
    } else {
        build_demo_export_tsv(workers)
    };
    write_export_file(path, &content)
}

pub fn export_template_to_path(path: &Path) -> Result<(), String> {
    if is_xlsx_path(path) {
        return export_template_xlsx(path);
    }
    let content = if is_csv_path(path) {
        build_clean_template_csv()
    } else {
        build_clean_template_tsv()
    };
    write_export_file(path, &content)
}

pub fn export_errors_to_path(path: &Path, audit: &[AuditItem]) -> Result<(), String> {
    if is_xlsx_path(path) {
        return export_errors_xlsx(path, audit);
    }
    let content = if is_csv_path(path) {
        build_errors_export_csv(audit)
    } else {
        build_errors_export_tsv(audit)
    };
    write_export_file(path, &content)
}

#[derive(Debug, Clone)]
pub struct ImportFileSummary {
    pub file_name: String,
    pub sheet_name: String,
    pub header_row: usize,
    pub size_bytes: u64,
    pub detected_columns: usize,
    pub matched_columns: usize,
    pub data_rows_estimate: usize,
    pub covered_count: usize,
    pub vacant_count: usize,
    pub total_payroll_cents: i64,
    pub preview_errors: usize,
    pub preview_warnings: usize,
    pub matched_fields: Vec<bool>,
    pub matched_header_names: Vec<String>,
    pub parsed_workers: Vec<WorkerRecord>,
    pub sheets: Vec<SheetPreviewInfo>,
    pub import_year: String,
    pub needs_year: bool,
    pub skipped_separators: usize,
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        let tenths = (bytes * 10 + 524_288) / 1_048_576;
        format!("{}.{} MB", tenths / 10, tenths % 10)
    } else if bytes >= 1024 {
        let kb = (bytes + 512) / 1024;
        format!("{kb} KB")
    } else {
        format!("{bytes} B")
    }
}

fn normalize_header_token(raw: &str) -> String {
    let cleaned = raw.trim().trim_start_matches('\u{feff}').trim_matches('"');
    let mut out = String::with_capacity(cleaned.len());
    for ch in cleaned.chars() {
        let mapped = match ch {
            'á' | 'Á' | 'à' | 'À' => 'a',
            'é' | 'É' | 'è' | 'È' => 'e',
            'í' | 'Í' | 'ì' | 'Ì' => 'i',
            'ó' | 'Ó' | 'ò' | 'Ò' => 'o',
            'ú' | 'Ú' | 'ü' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => ' ',
        };
        if mapped != ' ' || !out.ends_with(' ') {
            out.push(mapped);
        }
    }
    out.trim().to_string()
}

fn is_non_person_header(token: &str) -> bool {
    [
        "centro",
        "entidad",
        "unidad",
        "organismo",
        "policlinico",
        "hospital",
        "municipio",
        "provincia",
        "departamento",
        "area",
        "archivo",
        "empresa",
    ]
    .iter()
    .any(|bad| token.contains(bad))
}

fn field_matches_header(field: &FixedSchemaField, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let compact: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    let h = normalize_header_token(field.excel_header);
    let c = normalize_header_token(field.db_column);
    let h_compact: String = h.chars().filter(|ch| !ch.is_whitespace()).collect();
    token == h
        || token == c
        || (!h_compact.is_empty() && compact == h_compact)
        || (field.db_column == "plaza"
            && (token == "plaza"
                || token.contains("cod plaza")
                || token.contains("no plaza")
                || token.contains("nro plaza")
                || token == "codigo"
                || token == "nro"
                || token == "num"))
        || (field.db_column == "vinculo / in_mission"
            && (token.contains("vinculo")
                || token.contains("mision")
                || token.contains("modalidad")
                || token.contains("contrato")
                || token.contains("regimen")))
        || (field.db_column == "estamento"
            && (token.contains("estamento") || token.contains("agrupacion")))
        || (field.db_column == "nombre_apellidos"
            && !is_non_person_header(token)
            && (token.contains("nombre")
                || token.contains("apellido")
                || token.contains("nomb")
                || token.contains("trabajador")
                || token.contains("empleado")
                || token.contains("persona")))
        || (field.db_column == "categoria"
            && (token == "cat" || token.starts_with("categor") || token.contains("cat ocup")))
        || (field.db_column == "grupo_salarial"
            && (token.contains("grupo") || compact == "gs" || token.contains("g salarial")))
        || (field.db_column == "ci"
            && (compact == "ci"
                || compact == "noci"
                || compact == "numci"
                || compact == "nroci"
                || token.contains("carnet")
                || token.contains("carne")
                || token.contains("identidad")
                || token == "dni"))
        || (field.db_column == "cargo_actual"
            && (token.contains("cargo")
                || token.contains("puesto")
                || token.contains("denominacion")
                || token.contains("especialidad")
                || token.contains("oficio")))
        || (field.db_column == "salario_escala_cents"
            && !token.contains("grupo")
            && !token.contains("total")
            && !token.contains("antig")
            && (token.contains("salario")
                || token.contains("sal ")
                || token.contains("sueldo")
                || token.contains("basico")
                || token == "escala"))
        || (field.db_column == "cond_laborales_especiales_cents"
            && (token.contains("espec") || token.contains("nocturn")))
        || (field.db_column == "antiguedad_anios"
            && (token.contains("anos")
                || token.contains("anios")
                || token.contains("tiempo servicio")))
        || (field.db_column == "antiguedad_cents"
            && token.contains("antig")
            && !token.contains("anos")
            && !token.contains("anios"))
        || (field.db_column == "total_a_cobrar_cents"
            && (token.contains("total")
                || token.contains("devengado")
                || token.contains("liquido")))
        || (field.db_column == "sium_cents" && token.contains("sium"))
        || (field.db_column == "maestria_cents" && token.contains("maestr"))
        || (field.db_column == "categoria_docente_cents" && token.contains("docente"))
        || (field.db_column == "as_doc_cents" && (token.contains("as doc") || compact == "asdoc"))
        || (field.db_column == "pacientes_hosp_cents" && token.contains("pacientes hosp"))
        || (field.db_column == "c_espc_cents" && (token.contains("espc") || compact == "cespc"))
        || (field.db_column == "g_elec_cents" && (token.contains("elec") || compact == "gelec"))
        || (field.db_column == "ptes_hosp_cents" && token.contains("ptes"))
        || (field.db_column == "guayabo_cents" && token.contains("guayabo"))
}

pub fn match_headers_to_fixed_schema(headers: &[String]) -> Vec<bool> {
    let tokens: Vec<String> = headers.iter().map(|h| normalize_header_token(h)).collect();
    FIXED_EXCEL_COLUMNS
        .iter()
        .map(|f| tokens.iter().any(|t| field_matches_header(f, t)))
        .collect()
}

fn score_column_for_field(
    field_idx: usize,
    col_idx: usize,
    token: &str,
    data_rows: &[Vec<String>],
) -> usize {
    let sample = data_rows.iter().take(60);
    let mut score = 0usize;
    match field_idx {
        4 => {
            if token.contains("nombre") && token.contains("apellido") {
                score += 50;
            } else if token.contains("trabajador") || token.contains("empleado") {
                score += 30;
            }
            for r in sample {
                if let Some(val) = r.get(col_idx) {
                    let t = val.trim();
                    let alpha = t.chars().any(|c| c.is_alphabetic());
                    let multi = t.split_whitespace().count() >= 2;
                    let low = t.to_lowercase();
                    if alpha && !low.contains("vacante") && !t.chars().all(|c| c.is_ascii_digit()) {
                        score += if multi { 4 } else { 2 };
                    }
                }
            }
        }
        7 => {
            for r in sample {
                if let Some(val) = r.get(col_idx) {
                    let digits = val.chars().filter(|c| c.is_ascii_digit()).count();
                    if (9..=11).contains(&digits) {
                        score += 5;
                    }
                }
            }
        }
        9 | 22 => {
            if field_idx == 9 && token.contains("salario") {
                score += 30;
            }
            if field_idx == 22 && token.contains("cobrar") {
                score += 30;
            }
            for r in sample {
                if let Some(val) = r.get(col_idx) {
                    if let Some(cents) = parse_cents(val) {
                        if cents >= 10_000 {
                            score += 4;
                        } else if cents > 0 {
                            score += 1;
                        }
                    }
                }
            }
        }
        _ => {
            for r in sample {
                if r.get(col_idx).is_some_and(|v| !v.trim().is_empty()) {
                    score += 1;
                }
            }
        }
    }
    score
}

fn header_column_indices_with_data(
    headers: &[String],
    data_rows: &[Vec<String>],
) -> (Vec<Option<usize>>, Option<usize>) {
    let tokens: Vec<String> = headers.iter().map(|h| normalize_header_token(h)).collect();
    let mut indices = Vec::with_capacity(FIXED_EXCEL_COLUMNS.len());
    for (field_idx, field) in FIXED_EXCEL_COLUMNS.iter().enumerate() {
        let mut best: Option<(usize, usize)> = None;
        for (col_idx, token) in tokens.iter().enumerate() {
            if !field_matches_header(field, token) {
                continue;
            }
            let sc = score_column_for_field(field_idx, col_idx, token, data_rows);
            if best.is_none_or(|(_, best_sc)| sc > best_sc) {
                best = Some((col_idx, sc));
            }
        }
        indices.push(best.map(|(ci, _)| ci));
    }

    // Detecta columnas separadas de nombre(s) y apellido(s) si ambas existen.
    let mut surname_col = None;
    if let Some(name_ci) = indices[4] {
        let name_tok = tokens.get(name_ci).map(String::as_str).unwrap_or("");
        if !name_tok.contains("apellido") {
            surname_col = tokens
                .iter()
                .enumerate()
                .find(|(ci, t)| {
                    *ci != name_ci
                        && !is_non_person_header(t)
                        && (t.contains("apellido") || t.contains("apell"))
                })
                .map(|(ci, _)| ci);
        }
    }

    (indices, surname_col)
}

fn merge_header_rows(primary: &[String], secondary: &[String]) -> Vec<String> {
    let len = primary.len().max(secondary.len());
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let p = primary.get(i).map(|s| s.trim()).unwrap_or("");
        let s = secondary.get(i).map(|s| s.trim()).unwrap_or("");
        if p.is_empty() {
            out.push(s.to_string());
        } else if s.is_empty() || s.eq_ignore_ascii_case(p) {
            out.push(p.to_string());
        } else {
            out.push(format!("{p} {s}"));
        }
    }
    out
}

fn row_looks_like_subheaders(row: &[String]) -> bool {
    let hits = row
        .iter()
        .map(|s| normalize_header_token(s))
        .filter(|t| {
            matches!(
                t.as_str(),
                "anos" | "anios" | "importe" | "basico" | "escala" | "total" | "ci"
            )
        })
        .count();
    hits >= 2
}

fn is_ignored_row_marker(text_upper: &str) -> bool {
    [
        "TOTAL",
        "SUBTOTAL",
        "ELABORADO",
        "REVISADO",
        "APROBADO",
        "CONFECCIONADO",
        "FIRMA",
    ]
    .iter()
    .any(|m| text_upper.starts_with(m))
}

fn cell_to_text(cell: &calamine::Data) -> String {
    match cell {
        calamine::Data::Empty => String::new(),
        calamine::Data::String(s) => s.trim().to_string(),
        calamine::Data::Int(i) => i.to_string(),
        calamine::Data::Float(f) => {
            if f.fract() == 0.0 {
                format!("{:.0}", f)
            } else {
                format!("{f:.2}")
            }
        }
        calamine::Data::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        _ => cell.to_string().trim().to_string(),
    }
}

type ParsedRowsResult = (Vec<String>, usize, Vec<Option<usize>>, Vec<WorkerRecord>);

fn build_workers_from_rows(rows: &[Vec<String>], active_period: &str) -> ParsedRowsResult {
    let mut best_row_idx = 0usize;
    let mut best_score = 0usize;
    for (idx, row) in rows.iter().enumerate().take(30) {
        let score = match_headers_to_fixed_schema(row)
            .into_iter()
            .filter(|&m| m)
            .count();
        if score > best_score {
            best_score = score;
            best_row_idx = idx;
        }
    }
    let mut data_start = best_row_idx + 1;
    let mut headers = rows.get(best_row_idx).cloned().unwrap_or_default();
    if let Some(next_row) = rows.get(best_row_idx + 1) {
        if row_looks_like_subheaders(next_row) {
            headers = merge_header_rows(&headers, next_row);
            data_start = best_row_idx + 2;
        }
    }
    let data_slice = rows.get(data_start..).unwrap_or(&[]);
    let (col_map, surname_col) = header_column_indices_with_data(&headers, data_slice);

    let clean_cell = |s: &str| -> String {
        s.trim()
            .trim_matches('"')
            .trim_start_matches('\'')
            .trim()
            .to_string()
    };
    let get_cell = |row: &[String], field_idx: usize| -> String {
        col_map
            .get(field_idx)
            .and_then(|opt| *opt)
            .and_then(|ci| row.get(ci))
            .map(|s| clean_cell(s))
            .unwrap_or_default()
    };

    let mut parsed = Vec::new();
    let mut current_estamento = "Administrativos".to_string();
    let mut seq = 1usize;

    for row in data_slice {
        let non_empty = row.iter().filter(|c| !c.trim().is_empty()).count();
        if non_empty == 0 {
            continue;
        }
        let first_upper = row
            .first()
            .map(|s| s.trim().to_uppercase())
            .unwrap_or_default();
        if is_ignored_row_marker(&first_upper) {
            continue;
        }
        if first_upper.starts_with("ESTAMENTO:") {
            if let Some(rest) = row.first().and_then(|s| s.split(':').nth(1)) {
                let clean = rest.split('(').next().unwrap_or("").trim().to_lowercase();
                if let Some(&known) = ESTAMENTOS.iter().find(|e| e.to_lowercase() == clean) {
                    current_estamento = known.to_string();
                }
            }
            continue;
        }
        // Omite filas de encabezado repetidas dentro del cuerpo.
        if non_empty >= 4
            && match_headers_to_fixed_schema(row)
                .into_iter()
                .filter(|&m| m)
                .count()
                >= 5
        {
            continue;
        }

        let mut name = get_cell(row, 4);
        if let Some(sc) = surname_col {
            let sur = row.get(sc).map(|s| clean_cell(s)).unwrap_or_default();
            if !sur.is_empty() && !name.to_lowercase().contains(&sur.to_lowercase()) {
                name = if name.is_empty() {
                    sur
                } else {
                    format!("{name} {sur}")
                };
            }
        }
        let ci_raw = get_cell(row, 7);
        let ci_digits: String = ci_raw.chars().filter(|c| c.is_ascii_digit()).collect();
        let cargo = get_cell(row, 8);
        let parse_money = |idx: usize| -> i64 { parse_cents(&get_cell(row, idx)).unwrap_or(0) };
        let basic_cents = parse_money(9);
        let reported_str = get_cell(row, 22);
        let reported_opt = if reported_str.is_empty() {
            None
        } else {
            parse_cents(&reported_str)
        };
        if name.is_empty() && ci_digits.is_empty() && cargo.is_empty() {
            continue;
        }
        let name_low = name.to_lowercase();
        if is_ignored_row_marker(&name.to_uppercase()) {
            continue;
        }
        let explicit_vacant = name_low.contains("vacante")
            || name_low.contains("sin cubrir")
            || name_low.contains("no cubierta")
            || name_low.contains("plaza vacia")
            || name_low.contains("desocupada");
        let vacant = explicit_vacant || (name.is_empty() && ci_digits.is_empty());
        let display_name = if vacant {
            "Vacante".to_string()
        } else if name.is_empty() {
            format!("Trabajador CI {ci_digits}")
        } else {
            name
        };

        let period = {
            let p = get_cell(row, 0);
            if p.is_empty() {
                active_period.to_string()
            } else {
                p
            }
        };
        let plaza = {
            let p = get_cell(row, 1);
            if p.is_empty() {
                let code = format!("IMP-{seq:03}");
                seq += 1;
                code
            } else {
                p
            }
        };
        let estamento = {
            let e = get_cell(row, 2);
            if e.is_empty() {
                current_estamento.clone()
            } else {
                e
            }
        };
        let link_raw = get_cell(row, 3);
        let in_mission = link_raw.to_lowercase().contains("misi");
        let vinculo = if link_raw.to_lowercase().contains("pluri") {
            "Pluriempleo".to_string()
        } else if link_raw.to_lowercase().contains("contrato") {
            "Contrato".to_string()
        } else {
            "Plantilla".to_string()
        };
        let category = {
            let c = get_cell(row, 5);
            if c.is_empty() {
                category_for_estamento_core(&estamento).to_string()
            } else {
                c
            }
        };
        let salary_group = {
            let g = get_cell(row, 6);
            if g.is_empty() {
                "XV".to_string()
            } else {
                g
            }
        };
        let ci = if vacant { String::new() } else { ci_digits };
        let seniority_years = get_cell(row, 10).parse::<u16>().unwrap_or(0);
        let reported_total_cents = if vacant && reported_opt.is_none() {
            None
        } else {
            reported_opt
        };
        let (sex, age_bracket) = derive_demo_from_ci(&ci, vacant);

        parsed.push(WorkerRecord {
            period,
            plaza,
            full_name: display_name,
            ci,
            cargo: if cargo.is_empty() {
                "Cargo importado".to_string()
            } else {
                cargo
            },
            estamento,
            category,
            salary_group,
            vinculo,
            sex,
            age_bracket,
            basic_cents,
            seniority_years,
            seniority_cents: parse_money(11),
            special_conditions_cents: parse_money(12),
            sium_cents: parse_money(13),
            maestria_cents: parse_money(14),
            teaching_cat_cents: parse_money(15),
            as_doc_cents: parse_money(16),
            hospitalized_patients_cents: parse_money(17),
            c_espc_cents: parse_money(18),
            g_elec_cents: parse_money(19),
            ptes_hosp_cents: parse_money(20),
            guayabo_cents: parse_money(21),
            reported_total_cents,
            vacant,
            in_mission,
            estamento_id: None,
            category_id: None,
            vinculo_id: None,
            cargo_id: None,
            extra_cents: HashMap::new(),
        });
    }

    (headers, best_row_idx + 1, col_map, parsed)
}

fn category_for_estamento_core(estamento: &str) -> &'static str {
    match estamento {
        "Cuadros" => "C",
        "Administrativos" => "A",
        "Operarios" => "O",
        "Servicios" => "S",
        _ => "T",
    }
}

fn derive_demo_from_ci(ci: &str, vacant: bool) -> (&'static str, &'static str) {
    if vacant || ci.len() < 10 || !ci.chars().all(|c| c.is_ascii_digit()) {
        return ("—", "—");
    }
    let sex_digit = ci.chars().nth(9).and_then(|c| c.to_digit(10)).unwrap_or(0);
    let sex = if sex_digit.is_multiple_of(2) {
        "M"
    } else {
        "F"
    };
    let yy: i32 = ci[0..2].parse().unwrap_or(85);
    let birth_year = if yy <= 26 { 2000 + yy } else { 1900 + yy };
    let age = (2026 - birth_year).max(18);
    let bracket = if age < 30 {
        "<30"
    } else if age < 45 {
        "30–44"
    } else if age < 60 {
        "45–59"
    } else {
        "60+"
    };
    (sex, bracket)
}

fn normalize_separator_text(text: &str) -> String {
    let lower = text
        .trim()
        .to_lowercase()
        .replace('é', "e")
        .replace('ó', "o")
        .replace('í', "i")
        .replace('á', "a")
        .replace('ú', "u")
        .replace('ñ', "n");
    // Quita conteos numéricos y separadores al inicio (ej. "12 - Médicos", "3) Estomatólogos").
    let stripped = lower.trim_start_matches(|c: char| {
        c.is_ascii_digit() || matches!(c, ' ' | '-' | '–' | '—' | '.' | ')' | ':' | '/' | '\t')
    });
    // Quita conteos finales entre paréntesis o tras guion.
    let no_paren = stripped.split('(').next().unwrap_or(stripped).trim();
    no_paren
        .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, ' ' | '-' | '–' | ':' | '.'))
        .trim()
        .to_string()
}

fn match_real_estamento_separator(text: &str) -> Option<&'static str> {
    let clean = normalize_separator_text(text);
    if clean.is_empty() {
        return None;
    }
    if clean.starts_with("cuadro") {
        Some("Cuadros")
    } else if clean.starts_with("medico") {
        Some("Médicos")
    } else if clean.starts_with("estomatolog") {
        Some("Estomatólogos")
    } else if clean.starts_with("enfermeria superior")
        || clean.starts_with("enfermera superior")
        || clean.starts_with("enfermeras superiores")
    {
        Some("Enfermería Superior")
    } else if clean.starts_with("enfermeria tecnica")
        || clean.starts_with("enfermera tecnica")
        || clean.starts_with("enfermeras tecnicas")
    {
        Some("Enfermería Técnica")
    } else if clean.starts_with("tecnolog") {
        Some("Tecnólogos")
    } else if clean.starts_with("tecnico") {
        Some("Técnicos")
    } else if clean.starts_with("operario") {
        Some("Operarios")
    } else if clean.starts_with("servicio") {
        Some("Servicios")
    } else if clean.starts_with("administrativ") {
        Some("Administrativos")
    } else {
        None
    }
}

fn match_real_subsection_vinculo(text: &str) -> Option<&'static str> {
    let clean = normalize_separator_text(text);
    if clean.is_empty() {
        return None;
    }
    if clean.contains("pluriempleo") {
        Some("Pluriempleo")
    } else if clean.contains("contrato determinado") || clean.starts_with("contrato") {
        Some("Contrato")
    } else {
        None
    }
}

fn looks_like_real_a_aa_layout(rows: &[Vec<String>]) -> bool {
    if rows.len() < 3 {
        return false;
    }
    let r1 = rows[0].join(" ").to_lowercase();
    let r2 = rows[1].join(" ").to_lowercase();
    let combined = format!("{r1} {r2}");
    let has_cat_b = rows[1]
        .get(1)
        .is_some_and(|s| s.trim().to_ascii_lowercase().starts_with("cat"));
    let has_ci_d = combined.contains("ci") || combined.contains("carnet");
    let has_sep = rows.iter().skip(2).take(25).any(|r| {
        r.first()
            .is_some_and(|a| match_real_estamento_separator(a).is_some())
    });
    (has_cat_b && has_ci_d) || (has_sep && rows.iter().any(|r| r.len() >= 20))
}

fn parse_real_layout_rows(
    rows: &[Vec<String>],
    period: &str,
) -> (Vec<WorkerRecord>, usize, Vec<String>) {
    let mut estamento = "Médicos".to_string();
    let mut vinculo = "Plantilla".to_string();
    let mut counters: HashMap<String, usize> = HashMap::new();
    let mut parsed = Vec::new();
    let mut skipped_separators = 0usize;
    let mut seen_sections: Vec<String> = Vec::new();

    let cell = |row: &[String], idx: usize| -> String {
        row.get(idx)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let money = |row: &[String], idx: usize| -> i64 { parse_cents(&cell(row, idx)).unwrap_or(0) };

    for row in rows.iter().skip(2) {
        let a = cell(row, 0);
        let b = cell(row, 1);
        let c = cell(row, 2);
        let d = cell(row, 3);
        let e = cell(row, 4);
        let f_money = money(row, 5);
        let a_low = a.to_lowercase();
        let row_is_header_only = b.is_empty() && d.is_empty() && e.is_empty() && f_money == 0;

        if a.is_empty() && row_is_header_only {
            continue;
        }
        if a_low.contains("total") || a_low.contains("subtotal") || a_low.contains("resumen") {
            continue;
        }
        if a_low.contains("firma") || a_low.contains("elaborado") || a_low.contains("aprobado") {
            continue;
        }
        if a_low.contains("nombre y apellido") || b.eq_ignore_ascii_case("cat") {
            continue;
        }
        if row_is_header_only {
            if let Some(sep_est) = match_real_estamento_separator(&a) {
                estamento = sep_est.to_string();
                vinculo = "Plantilla".to_string();
                skipped_separators += 1;
                if !seen_sections.iter().any(|s| s == sep_est) {
                    seen_sections.push(sep_est.to_string());
                }
                continue;
            }
            if let Some(sub_vinc) = match_real_subsection_vinculo(&a) {
                vinculo = sub_vinc.to_string();
                skipped_separators += 1;
                continue;
            }
            // Ignora filas puramente numéricas o títulos de sección sin persona/salario.
            let only_digits = a
                .chars()
                .all(|ch| ch.is_ascii_digit() || ch.is_whitespace());
            if only_digits {
                continue;
            }
        }

        let mut ci_digits: String = d.chars().filter(|ch| ch.is_ascii_digit()).collect();
        if ci_digits.len() == 10 {
            ci_digits = format!("0{ci_digits}");
        }
        let in_mission = a_low.contains("mision") || a_low.contains("misión");
        let explicit_vacant = a.is_empty() || a_low == "vacante" || a_low.contains("vacante");
        let vacant = explicit_vacant && ci_digits.is_empty();
        let display_name = if vacant { "Vacante".to_string() } else { a };

        let seq = counters.entry(estamento.clone()).or_insert(0);
        *seq += 1;
        let prefix = plaza_prefix_for(&estamento);
        let plaza = format!("{prefix}-{seq:03}");
        let salary_group = normalize_roman_group(&c);
        let (sex, age_bracket) = derive_demo_from_ci(&ci_digits, vacant);

        let mut extra_cents = HashMap::new();
        let ant1 = money(row, 8);
        let ant2 = money(row, 9);
        let ant3 = money(row, 10);
        let ant4 = money(row, 11);
        if ant1 != 0 {
            extra_cents.insert("antiguedad_1_cents".to_string(), ant1);
        }
        if ant2 != 0 {
            extra_cents.insert("antiguedad_2_cents".to_string(), ant2);
        }
        if ant3 != 0 {
            extra_cents.insert("antiguedad_3_cents".to_string(), ant3);
        }
        if ant4 != 0 {
            extra_cents.insert("antiguedad_4_cents".to_string(), ant4);
        }
        let ext_r = money(row, 17);
        let ext_s = money(row, 18);
        if ext_r != 0 {
            extra_cents.insert("extra_r_cents".to_string(), ext_r);
        }
        if ext_s != 0 {
            extra_cents.insert("extra_s_cents".to_string(), ext_s);
        }

        let z_raw = cell(row, 25);
        let reported_total_cents = parse_cents(&z_raw);

        parsed.push(WorkerRecord {
            period: period.to_string(),
            plaza,
            full_name: display_name,
            ci: if vacant { String::new() } else { ci_digits },
            cargo: if e.is_empty() {
                "Sin cargo especificado".to_string()
            } else {
                e
            },
            estamento: estamento.clone(),
            category: if b.is_empty() {
                category_for_estamento_core(&estamento).to_string()
            } else {
                b.to_ascii_uppercase()
            },
            salary_group,
            vinculo: vinculo.clone(),
            sex,
            age_bracket,
            basic_cents: f_money,
            seniority_years: cell(row, 6).parse::<u16>().unwrap_or(0),
            seniority_cents: money(row, 7),
            special_conditions_cents: money(row, 12) + money(row, 13),
            sium_cents: money(row, 14),
            maestria_cents: money(row, 15),
            teaching_cat_cents: money(row, 16),
            as_doc_cents: money(row, 19),
            hospitalized_patients_cents: money(row, 20),
            c_espc_cents: money(row, 21),
            g_elec_cents: money(row, 22),
            ptes_hosp_cents: money(row, 23),
            guayabo_cents: money(row, 24),
            reported_total_cents,
            vacant,
            in_mission,
            estamento_id: None,
            category_id: None,
            vinculo_id: None,
            cargo_id: None,
            extra_cents,
        });
    }
    (parsed, skipped_separators, seen_sections)
}

fn summarize_sheet_preview(
    sheet_name: String,
    rows: &[Vec<String>],
) -> (SheetPreviewInfo, usize, Vec<bool>, Vec<String>, usize) {
    let default_schema = default_schema_columns();
    let (target_period, target_label, needs_year) = infer_period_from_sheet_name(&sheet_name);
    if looks_like_real_a_aa_layout(rows) {
        let (workers, skipped_separators, sections) = parse_real_layout_rows(rows, &target_period);
        let covered_count = workers.iter().filter(|w| !w.vacant).count();
        let vacant_count = workers.len().saturating_sub(covered_count);
        let total_cents: i64 = workers
            .iter()
            .map(|w| w.total_cents_with_schema(&default_schema))
            .sum();
        let audit_diff_count = workers
            .iter()
            .filter(|w| {
                let calc = w.total_cents_with_schema(&default_schema);
                w.reported_total_cents
                    .is_some_and(|rep| (rep - calc).abs() > 1)
            })
            .count();
        let matched_fields = vec![true; FIXED_EXCEL_COLUMNS.len()];
        let matched_header_names: Vec<String> = FIXED_EXCEL_COLUMNS
            .iter()
            .map(|f| f.excel_header.to_string())
            .collect();
        let separator_summary = if sections.is_empty() {
            String::new()
        } else {
            format!(
                "{skipped_separators} separador(es) omitido(s): {}",
                sections.join(", ")
            )
        };
        let info = SheetPreviewInfo {
            sheet_name,
            target_period,
            target_label,
            needs_year,
            selected: true,
            plazas_count: workers.len(),
            covered_count,
            vacant_count,
            total_cents,
            audit_diff_count,
            workers,
            skipped_separators,
            separator_summary,
        };
        return (info, 2, matched_fields, matched_header_names, 26);
    }

    let (headers, header_row, col_map, workers) = build_workers_from_rows(rows, &target_period);
    let matched_fields: Vec<bool> = col_map.iter().map(Option::is_some).collect();
    let matched_header_names: Vec<String> = col_map
        .iter()
        .map(|opt| {
            opt.and_then(|ci| headers.get(ci))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        })
        .collect();
    let detected = headers.iter().filter(|h| !h.trim().is_empty()).count();
    let covered_count = workers.iter().filter(|w| !w.vacant).count();
    let vacant_count = workers.len().saturating_sub(covered_count);
    let total_cents: i64 = workers
        .iter()
        .map(|w| w.total_cents_with_schema(&default_schema))
        .sum();
    let audit_diff_count = workers
        .iter()
        .filter(|w| {
            let calc = w.total_cents_with_schema(&default_schema);
            w.reported_total_cents
                .is_some_and(|rep| (rep - calc).abs() > 1)
        })
        .count();
    let info = SheetPreviewInfo {
        sheet_name,
        target_period,
        target_label,
        needs_year,
        selected: true,
        plazas_count: workers.len(),
        covered_count,
        vacant_count,
        total_cents,
        audit_diff_count,
        workers,
        skipped_separators: 0,
        separator_summary: String::new(),
    };
    (
        info,
        header_row,
        matched_fields,
        matched_header_names,
        detected,
    )
}

pub fn inspect_import_file(path: &Path) -> Result<ImportFileSummary, String> {
    use calamine::{open_workbook_auto, Reader};

    let meta = fs::metadata(path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archivo")
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_binary_excel = matches!(ext.as_str(), "xlsx" | "xls" | "xlsm" | "xlsb" | "ods");

    let mut sheets = Vec::new();
    let mut header_row = 1usize;
    let mut matched_fields = vec![false; FIXED_EXCEL_COLUMNS.len()];
    let mut matched_header_names = vec![String::new(); FIXED_EXCEL_COLUMNS.len()];
    let mut detected_columns = 0usize;

    if is_binary_excel {
        let mut wb = open_workbook_auto(path)
            .map_err(|e| format!("No se pudo abrir el libro Excel: {e}"))?;
        let names = wb.sheet_names().to_vec();
        if names.is_empty() {
            return Err("El archivo Excel no contiene hojas.".to_string());
        }
        for name in names {
            if let Ok(range) = wb.worksheet_range(&name) {
                let data = range
                    .rows()
                    .map(|r| r.iter().map(cell_to_text).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                let (info, hrow, mfields, mnames, det) = summarize_sheet_preview(name, &data);
                if sheets.is_empty() {
                    header_row = hrow;
                    matched_fields = mfields;
                    matched_header_names = mnames;
                    detected_columns = det;
                }
                if info.plazas_count > 0 || sheets.is_empty() {
                    sheets.push(info);
                }
            }
        }
    } else {
        let bytes = fs::read(path).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
        let text = String::from_utf8_lossy(&bytes);
        let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let sep = if first_line.contains('\t') {
            '\t'
        } else if first_line.contains(';') {
            ';'
        } else {
            ','
        };
        let data = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                l.split(sep)
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let (info, hrow, mfields, mnames, det) =
            summarize_sheet_preview("Texto".to_string(), &data);
        header_row = hrow;
        matched_fields = mfields;
        matched_header_names = mnames;
        detected_columns = det;
        sheets.push(info);
    }

    let first = sheets
        .first()
        .ok_or_else(|| "No se encontraron datos válidos en el archivo.".to_string())?;
    let sheet_name = first.sheet_name.clone();
    let needs_year = sheets.iter().any(|s| s.needs_year);
    let parsed_workers = first.workers.clone();
    let matched_columns = matched_fields.iter().filter(|&&m| m).count();
    let covered_count = parsed_workers.iter().filter(|w| !w.vacant).count();
    let vacant_count = parsed_workers.len().saturating_sub(covered_count);
    let default_schema = default_schema_columns();
    let total_payroll_cents: i64 = parsed_workers
        .iter()
        .map(|w| w.total_cents_with_schema(&default_schema))
        .sum();
    let skipped_separators: usize = sheets.iter().map(|s| s.skipped_separators).sum();
    let preview_audit = rebuild_audit_items(&parsed_workers, &[]);
    let preview_errors = preview_audit
        .iter()
        .filter(|a| a.severity == Severity::Error)
        .count();
    let preview_warnings = preview_audit
        .iter()
        .filter(|a| a.severity == Severity::Warning)
        .count();

    Ok(ImportFileSummary {
        file_name,
        sheet_name,
        header_row,
        size_bytes: meta.len(),
        detected_columns,
        matched_columns,
        data_rows_estimate: parsed_workers.len(),
        covered_count,
        vacant_count,
        total_payroll_cents,
        preview_errors,
        preview_warnings,
        matched_fields,
        matched_header_names,
        parsed_workers,
        sheets,
        import_year: "2026".to_string(),
        needs_year,
        skipped_separators,
    })
}

/// Abre el diálogo nativo de guardar archivo en Windows sin añadir dependencias externas.
#[cfg(windows)]
pub fn save_export_file_dialog(default_name: &str, title: &str) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = concat!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
        "Add-Type -AssemblyName System.Windows.Forms; ",
        "$owner = New-Object System.Windows.Forms.Form; ",
        "$owner.TopMost = $true; ",
        "$dlg = New-Object System.Windows.Forms.SaveFileDialog; ",
        "$dlg.Title = $env:RH_DLG_TITLE; ",
        "$dlg.FileName = $env:RH_DLG_NAME; ",
        "$dlg.Filter = 'Excel (*.xlsx)|*.xlsx|CSV (*.csv)|*.csv|Valores tabulados (*.tsv)|*.tsv'; ",
        "$dlg.DefaultExt = 'xlsx'; ",
        "$dlg.AddExtension = $true; ",
        "if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { ",
        "Write-Output $dlg.FileName }",
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .env("RH_DLG_TITLE", title)
        .env("RH_DLG_NAME", default_name)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && !path.is_empty() {
        Some(PathBuf::from(path))
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn save_export_file_dialog(_default_name: &str, _title: &str) -> Option<PathBuf> {
    None
}

/// Abre el diálogo nativo de abrir archivo Excel/CSV en Windows sin añadir dependencias externas.
#[cfg(windows)]
pub fn pick_import_file_dialog(title: &str) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = concat!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
        "Add-Type -AssemblyName System.Windows.Forms; ",
        "$owner = New-Object System.Windows.Forms.Form; ",
        "$owner.TopMost = $true; ",
        "$dlg = New-Object System.Windows.Forms.OpenFileDialog; ",
        "$dlg.Title = $env:RH_DLG_TITLE; ",
        "$dlg.Filter = 'Hojas de cálculo (*.xlsx;*.xls;*.xlsm;*.csv;*.tsv)|",
        "*.xlsx;*.xls;*.xlsm;*.csv;*.tsv|Excel (*.xlsx;*.xls;*.xlsm)|*.xlsx;*.xls;*.xlsm|",
        "CSV/TSV (*.csv;*.tsv)|*.csv;*.tsv|Todos los archivos (*.*)|*.*'; ",
        "if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { ",
        "Write-Output $dlg.FileName }",
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .env("RH_DLG_TITLE", title)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && !path.is_empty() {
        Some(PathBuf::from(path))
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn pick_import_file_dialog(_title: &str) -> Option<PathBuf> {
    None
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
    fn plural_es_handles_singular_and_plural() {
        assert_eq!(plural_es(1, "aviso", "avisos"), "1 aviso");
        assert_eq!(plural_es(7, "error", "errores"), "7 errores");
        assert_eq!(plural_es(0, "aviso", "avisos"), "0 avisos");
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
        assert!(!ci_shape_ok("3041234517"));
        assert!(!ci_shape_ok("8501011234a"));
        assert!(!ci_shape_ok(""));
    }

    #[test]
    fn demo_dataset_matches_all_eight_kpis() {
        let workers = demo_workers();
        let audit = demo_audit_items(&workers);
        let stats = compute_dashboard_stats(&workers, &audit);

        assert_eq!(stats.total_plazas, 47);
        assert_eq!(stats.covered_plazas, 44);
        assert_eq!(stats.vacant_plazas, 3);
        assert_eq!(stats.unique_persons, 41);
        assert_eq!(stats.in_mission_count, 3);
        assert_eq!(stats.pluriempleo_count, 2);
        assert_eq!(stats.contrato_count, 3);
        assert_eq!(stats.total_payroll_cents, 24_929_000);
        assert_eq!(format_cents(stats.total_payroll_cents), "249 290.00");
        assert_eq!(stats.active_errors, 7);
        assert_eq!(stats.active_warnings, 1);
        assert_eq!(stats.active_alerts(), 8);

        let min_sal = workers
            .iter()
            .filter(|w| !w.vacant)
            .map(WorkerRecord::total_cents)
            .min()
            .unwrap_or(0);
        let max_sal = workers
            .iter()
            .filter(|w| !w.vacant)
            .map(WorkerRecord::total_cents)
            .max()
            .unwrap_or(0);
        assert_eq!(min_sal, 291_000);
        assert_eq!(max_sal, 956_000);
    }

    #[test]
    fn comparison_matches_ten_estamentos_and_payroll() {
        let workers = demo_workers();
        let closed = build_closed_snapshots(&workers);
        let (comp, _, _, _, _, _) = compare_snapshots(&closed[1].workers, &workers);
        assert_eq!(comp.len(), 10);
        let feb_cov: usize = comp.iter().map(|r| r.feb_covered).sum();
        let feb_pay: i64 = comp.iter().map(|r| r.feb_payroll_cents).sum();
        assert_eq!(feb_cov, 44);
        assert_eq!(feb_pay, 24_929_000);
        for row in comp {
            let actual: i64 = workers
                .iter()
                .filter(|w| w.estamento == row.estamento)
                .map(WorkerRecord::total_cents)
                .sum();
            assert_eq!(actual, row.feb_payroll_cents, "{}", row.estamento);
        }
    }

    #[test]
    fn audit_fix_and_undo_mutate_worker_cleanly() {
        let mut workers = demo_workers();
        let mut audit = demo_audit_items(&workers);

        // Fix CI sin cero inicial (ET-003)
        let idx_ci = audit
            .iter()
            .position(|a| a.rule == "ci-sin-cero")
            .unwrap_or(0);
        apply_audit_fix(&mut workers, &mut audit[idx_ci]);
        let et2 = workers.iter().find(|w| w.plaza == "ET-003");
        assert!(et2.is_some_and(|w| w.ci == "03041234517" && ci_shape_ok(&w.ci)));
        undo_audit_change(&mut workers, &mut audit[idx_ci]);
        let et2 = workers.iter().find(|w| w.plaza == "ET-003");
        assert!(et2.is_some_and(|w| w.ci == "3041234517"));

        // Fix Grupo salarial inválido X1 -> XI (TC-001)
        let idx_grp = audit
            .iter()
            .position(|a| a.rule == "grupo-invalido")
            .unwrap_or(0);
        apply_audit_fix(&mut workers, &mut audit[idx_grp]);
        assert!(workers
            .iter()
            .find(|w| w.plaza == "TC-001")
            .is_some_and(|w| w.salary_group == "XI"));
        undo_audit_change(&mut workers, &mut audit[idx_grp]);
        assert!(workers
            .iter()
            .find(|w| w.plaza == "TC-001")
            .is_some_and(|w| w.salary_group == "X1"));
    }

    #[test]
    fn age_sex_distribution_sums_unique_persons() {
        let workers = demo_workers();
        let dist = age_sex_distribution(&workers);
        let total_f: usize = dist.iter().map(|(_, f, _)| *f).sum();
        let total_m: usize = dist.iter().map(|(_, _, m)| *m).sum();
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
        assert!(authenticate(&users, "admin", "Admin123!").is_some());
        assert!(authenticate(&users, "admin", "wrong").is_none());
        assert!(authenticate(&users, "consulta", "Lectura123!").is_some());

        assert!(can_access_page(Role::Admin, NavPage::ImportarExportar));
        assert!(can_access_page(Role::Admin, NavPage::Usuarios));
        assert!(can_user_export(&users[0]));
        assert!(can_user_edit_workers(&users[0]));

        assert!(!can_access_page(Role::Reader, NavPage::ImportarExportar));
        assert!(!can_access_page(Role::Reader, NavPage::Usuarios));
        assert!(!can_user_edit_workers(&users[1]));
        assert!(!can_user_export(&users[1]));
        users[1].can_export = true;
        assert!(can_user_export(&users[1]));
    }

    #[test]
    fn plantilla_filters_sorting_and_plaza_suggestion() {
        let workers = demo_workers();
        let audit = demo_audit_items(&workers);
        let err_plazas: HashSet<&str> = audit
            .iter()
            .filter(|a| a.is_open())
            .map(|a| a.plaza.as_str())
            .collect();

        assert_eq!(suggest_next_plaza(&workers, "Médicos"), "M-011");
        assert_eq!(suggest_next_plaza(&workers, "Administrativos"), "AD-005");

        let mission = PlantillaFilter {
            only_mission: true,
            ..PlantillaFilter::default()
        };
        assert_eq!(
            workers
                .iter()
                .filter(|w| mission.matches(w, &err_plazas))
                .count(),
            3
        );

        let errors_only = PlantillaFilter {
            only_errors: true,
            ..PlantillaFilter::default()
        };
        assert_eq!(
            workers
                .iter()
                .filter(|w| errors_only.matches(w, &err_plazas))
                .count(),
            8
        );

        let mut refs: Vec<&WorkerRecord> = workers.iter().filter(|w| !w.vacant).collect();
        sort_workers(&mut refs, SortColumn::Total, false);
        assert_eq!(refs[0].plaza, "C-001");
        sort_workers(&mut refs, SortColumn::Total, true);
        assert_eq!(refs[0].plaza, "AD-004");
    }

    #[test]
    fn harmonize_accent_keeps_accessible_contrast() {
        let brown_win = (184, 108, 59);
        let dark_tone = harmonize_accent_rgb(brown_win, true);
        let light_tone = harmonize_accent_rgb(brown_win, false);
        assert!(dark_tone.0 > light_tone.0);
        let (_, _, l_dark) = rgb_to_hsl(dark_tone);
        let (_, _, l_light) = rgb_to_hsl(light_tone);
        assert!((0.54..=0.70).contains(&l_dark));
        assert!((0.30..=0.46).contains(&l_light));
    }

    #[test]
    fn preferences_round_trip_and_reg_parser() {
        let mut prefs = Preferences {
            theme: ThemeMode::Dark,
            accent: AccentPreset::Violet,
            density: DensityMode::Compact,
            text_scale: TextScale::Large,
            reduce_transparency: true,
            nomina_sort_col: 4,
            nomina_sort_asc: false,
            nomina_extra_cols: 0b01011,
            comp_sort_col: 5,
            comp_sort_asc: false,
            scale_sort_col: 1,
            scale_sort_asc: false,
            activity_sort_col: 1,
            activity_sort_asc: true,
            ..Preferences::default()
        };
        prefs.nomina_align[2] = ColAlign::Left;
        prefs.comp_align[0] = ColAlign::Center;
        assert_eq!(Preferences::from_conf(&prefs.to_conf()), prefs);

        let sample = concat!(
            "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\DWM\n",
            "    AccentColor    REG_DWORD    0xffd47800\n",
        );
        assert_eq!(parse_reg_accent_color(sample), Some((0x00, 0x78, 0xd4)));
    }

    #[test]
    fn fixed_schema_and_all_column_sorting() {
        let workers = demo_workers();
        assert_eq!(FIXED_EXCEL_COLUMNS.len(), 23);
        let tpl = build_clean_template_tsv();
        assert_eq!(tpl.trim_end().split('\t').count(), 23);
        let mut refs: Vec<&WorkerRecord> = workers.iter().filter(|w| !w.vacant).collect();
        sort_workers(&mut refs, SortColumn::Group, true);
        assert!(roman_group_rank(&refs[0].salary_group) <= roman_group_rank(&refs[1].salary_group));
        sort_workers(&mut refs, SortColumn::Ci, true);
        assert!(refs[0].ci <= refs[1].ci);
        sort_workers(&mut refs, SortColumn::Category, true);
        assert!(refs[0].category <= refs[1].category);
        sort_workers(&mut refs, SortColumn::Cargo, true);
        assert!(refs[0].cargo.to_lowercase() <= refs[1].cargo.to_lowercase());
    }

    #[test]
    fn csv_export_and_header_mapping() {
        let workers = demo_workers();
        let audit = demo_audit_items(&workers);
        let csv = build_demo_export_csv(&workers);
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), 48);

        let err_csv = build_errors_export_csv(&audit);
        assert_eq!(err_csv.lines().count(), 9);
        let err_tsv = build_errors_export_tsv(&audit);
        assert_eq!(err_tsv.lines().count(), 9);

        let sample_headers = vec![
            "Nombre y apellidos".to_string(),
            "Cat".to_string(),
            "CI".to_string(),
            "Grupo salarial".to_string(),
            "Total a cobrar".to_string(),
        ];
        let matched = match_headers_to_fixed_schema(&sample_headers);
        assert_eq!(matched.len(), FIXED_EXCEL_COLUMNS.len());
        assert_eq!(matched.iter().filter(|&&m| m).count(), 5);
        assert_eq!(format_file_size(2048), "2 KB");
    }

    #[test]
    fn xlsx_round_trip_and_multimonth_compare() {
        let workers = demo_workers();
        let tmp = std::env::temp_dir().join("rh_salud_roundtrip_test.xlsx");
        export_months_xlsx(&tmp, &[("Plantilla y Nómina", &workers)]).expect("export xlsx");
        let preview = inspect_import_file(&tmp).expect("read xlsx with calamine");
        let _ = fs::remove_file(&tmp);
        assert_eq!(preview.matched_columns, 23);
        assert_eq!(preview.parsed_workers.len(), 47);

        let closed = build_closed_snapshots(&workers);
        assert_eq!(closed.len(), 2);
        assert!(closed.iter().all(|s| s.closed));
        let (_, movs, altas, bajas, jan_c, feb_c) = compare_snapshots(&closed[1].workers, &workers);
        assert_eq!(jan_c, 43);
        assert_eq!(feb_c, 44);
        assert_eq!(altas, 2);
        assert_eq!(bajas, 1);
        assert!(!movs.is_empty());

        let mut copy = workers.clone();
        let mut scales = demo_scales();
        scales[0].base_cents += 10_000;
        let _ = recalculate_workers_from_scales(&mut copy, &scales);
        assert_eq!(closed[1].workers.len(), 47);
    }

    #[test]
    fn real_world_excel_headers_detect_people_and_payroll() {
        let rows = vec![
            vec!["POLICLÍNICO DEMO".to_string()],
            vec!["Nombre del centro".to_string(), "Policlínico".to_string()],
            vec![
                "C.I.".to_string(),
                "Apellidos y Nombres".to_string(),
                "Cargo".to_string(),
                "Sal. Escala".to_string(),
                "Total a cobrar".to_string(),
            ],
            vec![
                "85010112345".to_string(),
                "Pérez Díaz Ana".to_string(),
                "Médico".to_string(),
                "$ 6,500.00".to_string(),
                "6.500,00".to_string(),
            ],
            vec![
                "".to_string(),
                "Vacante".to_string(),
                "Enfermero".to_string(),
                "0".to_string(),
                "0".to_string(),
            ],
        ];
        let (_, _, _, workers) = build_workers_from_rows(&rows, ACTIVE_PERIOD);
        assert_eq!(workers.len(), 2);
        assert!(!workers[0].vacant);
        assert_eq!(workers[0].full_name, "Pérez Díaz Ana");
        assert_eq!(workers[0].ci, "85010112345");
        assert_eq!(workers[0].basic_cents, 650_000);
        assert_eq!(workers[0].reported_total_cents, Some(650_000));
        assert!(workers[1].vacant);
    }

    #[test]
    fn inactive_user_cannot_authenticate() {
        let mut users = demo_users();
        users[1].active = false;
        assert!(authenticate(&users, "consulta", "Lectura123!").is_none());
    }

    #[test]
    fn real_layout_skips_counted_separators_and_resets_vinculo() {
        let make_row = |cols: &[&str]| -> Vec<String> {
            let mut r = vec![String::new(); 26];
            for (i, v) in cols.iter().enumerate() {
                r[i] = (*v).to_string();
            }
            r
        };
        let rows = vec![
            make_row(&["Nombre", "Cat", "Grupo", "CI", "Cargo", "Salario"]),
            make_row(&["", "Cat", "Grupo", "CI", "Cargo", "Escala"]),
            make_row(&["1 Cuadros"]),
            make_row(&[
                "Persona Demo A",
                "C",
                "XXII",
                "80010112345",
                "Director",
                "5600",
            ]),
            make_row(&["2 - Médicos"]),
            make_row(&[
                "Persona Demo B",
                "T",
                "XXI",
                "81020223456",
                "Especialista",
                "5200",
            ]),
            make_row(&["1 Pluriempleo"]),
            make_row(&["Persona Demo C", "T", "XX", "82030334567", "Médico", "4900"]),
            make_row(&["1) Estomatólogos"]),
            make_row(&[
                "Persona Demo D",
                "T",
                "XIX",
                "83040445678",
                "Estomatólogo",
                "4800",
            ]),
        ];
        let (workers, skipped, sections) = parse_real_layout_rows(&rows, "2026-02");
        assert_eq!(workers.len(), 4);
        assert_eq!(skipped, 4);
        assert_eq!(sections, vec!["Cuadros", "Médicos", "Estomatólogos"]);
        assert_eq!(workers[0].estamento, "Cuadros");
        assert_eq!(workers[0].vinculo, "Plantilla");
        assert_eq!(workers[1].estamento, "Médicos");
        assert_eq!(workers[1].vinculo, "Plantilla");
        assert_eq!(workers[2].estamento, "Médicos");
        assert_eq!(workers[2].vinculo, "Pluriempleo");
        // El vínculo debe reiniciarse a Plantilla al llegar el siguiente estamento.
        assert_eq!(workers[3].estamento, "Estomatólogos");
        assert_eq!(workers[3].vinculo, "Plantilla");
    }

    #[test]
    fn canonical_payroll_matches_across_views() {
        let workers = demo_workers();
        let schema = default_schema_columns();
        let audit = demo_audit_items(&workers);
        let stats = compute_dashboard_stats_with_schema(&workers, &audit, &schema);
        let plantilla_sum: i64 = workers
            .iter()
            .map(|w| w.total_cents_with_schema(&schema))
            .sum();
        let kpi_widget = &default_dashboard_widgets()[0];
        let kpi_txt = compute_widget_kpi(kpi_widget, &workers, &schema);
        assert_eq!(stats.total_payroll_cents, plantilla_sum);
        assert_eq!(kpi_txt, format_cents(plantilla_sum));
    }

    #[test]
    fn safe_formula_evaluates_and_blocks_cycles() {
        let val = eval_safe_formula("(salario_escala_cents + 100) * 2 / 4", &|k| {
            if k == "salario_escala_cents" {
                500.0
            } else {
                0.0
            }
        })
        .unwrap();
        assert!((val - 300.0).abs() < 0.001);
        let zero = eval_safe_formula("100 / 0", &|_| 0.0).unwrap();
        assert!((zero - 0.0).abs() < 0.001);
        let mut schema = default_schema_columns();
        let mut a = make_col(
            "calc_a",
            "A",
            SchemaDataType::Calculated,
            "",
            30,
            true,
            false,
            "",
            false,
            false,
        );
        a.formula_expr = "calc_b + 1".to_string();
        let mut b = make_col(
            "calc_b",
            "B",
            SchemaDataType::Calculated,
            "",
            31,
            true,
            false,
            "",
            false,
            false,
        );
        b.formula_expr = "calc_a + 1".to_string();
        schema.push(a);
        schema.push(b);
        assert!(validate_formula_no_cycles("calc_a", "calc_b + 1", &schema).is_err());
    }
}
