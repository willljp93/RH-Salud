use std::collections::{HashMap, HashSet};

use crate::core::audit::AuditItem;
use crate::core::formula::eval_safe_formula;
use crate::core::locale::{format_cents, period_year};
use crate::core::schema::{CatalogEntry, SchemaColumnDef, SchemaDataType};
use crate::core::ESTAMENTOS;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupByField {
    None = 0,
    Estamento = 1,
    Categoria = 2,
    Grupo = 3,
    Cargo = 4,
    Vinculo = 5,
}

impl GroupByField {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            0 => Self::None,
            2 => Self::Categoria,
            3 => Self::Grupo,
            4 => Self::Cargo,
            5 => Self::Vinculo,
            _ => Self::Estamento,
        }
    }

    pub fn as_index(self) -> i32 {
        self as i32
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Estamento => "estamento",
            Self::Categoria => "categoria",
            Self::Grupo => "grupo",
            Self::Cargo => "cargo",
            Self::Vinculo => "vinculo",
        }
    }

    pub fn from_key(raw: &str) -> Self {
        match raw.trim() {
            "none" | "sin_agrupar" => Self::None,
            "categoria" => Self::Categoria,
            "grupo" => Self::Grupo,
            "cargo" => Self::Cargo,
            "vinculo" => Self::Vinculo,
            _ => Self::Estamento,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Sin agrupar",
            Self::Estamento => "Estamento",
            Self::Categoria => "Categoría",
            Self::Grupo => "Grupo salarial",
            Self::Cargo => "Cargo actual",
            Self::Vinculo => "Vínculo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CargoDisplayMode {
    Column = 0,
    UnderName = 1,
    Hidden = 2,
}

impl CargoDisplayMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::UnderName,
            2 => Self::Hidden,
            _ => Self::Column,
        }
    }

    pub fn as_index(self) -> i32 {
        self as i32
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Column => "column",
            Self::UnderName => "under_name",
            Self::Hidden => "hidden",
        }
    }

    pub fn from_key(raw: &str) -> Self {
        match raw.trim() {
            "under_name" => Self::UnderName,
            "hidden" => Self::Hidden,
            _ => Self::Column,
        }
    }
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

pub fn rgb_to_hsl((r, g, b): (u8, u8, u8)) -> (f32, f32, f32) {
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

    fn column_numeric_depth(&self, key: &str, schema: &[SchemaColumnDef], depth: usize) -> f64 {
        if depth > 8 {
            return 0.0;
        }
        if key == "antiguedad_anos" || key == "antiguedad_anios" {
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

    pub fn column_display_value(
        &self,
        col: &SchemaColumnDef,
        schema: &[SchemaColumnDef],
    ) -> String {
        match col.key.as_str() {
            "nombre_apellidos" => self.full_name.clone(),
            "categoria" => self.category.clone(),
            "grupo_salarial" | "grupo" => self.salary_group.clone(),
            "ci" => self.ci.clone(),
            "cargo_actual" | "cargo" => self.cargo.clone(),
            "estamento" => self.estamento.clone(),
            "vinculo" => self.vinculo.clone(),
            "antiguedad_anios" | "antiguedad_anos" => self.seniority_years.to_string(),
            "total_a_cobrar_cents" => format_cents(
                self.reported_total_cents
                    .unwrap_or_else(|| self.total_cents_with_schema(schema)),
            ),
            _ => match col.data_type {
                SchemaDataType::Calculated if !col.formula_expr.trim().is_empty() => {
                    let val = self.column_numeric_depth(&col.key, schema, 0);
                    format_cents((val * 100.0).round() as i64)
                }
                SchemaDataType::Money | SchemaDataType::Calculated => {
                    format_cents(self.column_money_cents(&col.key))
                }
                SchemaDataType::Integer => (self.column_money_cents(&col.key) / 100).to_string(),
                SchemaDataType::Decimal => {
                    format!("{:.2}", self.column_money_cents(&col.key) as f64 / 100.0)
                }
                SchemaDataType::Boolean => {
                    if self.column_money_cents(&col.key) != 0 {
                        "Sí".to_string()
                    } else {
                        "No".to_string()
                    }
                }
                _ => self
                    .extra_cents
                    .get(&col.key)
                    .map_or_else(String::new, |&c| {
                        if c == 0 {
                            String::new()
                        } else {
                            format_cents(c)
                        }
                    }),
            },
        }
    }

    pub fn group_bucket(&self) -> &'static str {
        group_bucket_for(&self.salary_group)
    }

    pub fn group_key(&self, field: GroupByField) -> String {
        match field {
            GroupByField::None => "Toda la plantilla".to_string(),
            GroupByField::Estamento => {
                if self.estamento.trim().is_empty() {
                    "Sin estamento".to_string()
                } else {
                    self.estamento.clone()
                }
            }
            GroupByField::Categoria => {
                if self.category.trim().is_empty() {
                    "Sin categoría".to_string()
                } else {
                    self.category.clone()
                }
            }
            GroupByField::Grupo => {
                if self.salary_group.trim().is_empty() || self.salary_group == "—" {
                    "Sin grupo".to_string()
                } else {
                    self.salary_group.clone()
                }
            }
            GroupByField::Cargo => {
                if self.cargo.trim().is_empty() {
                    "Sin cargo".to_string()
                } else {
                    self.cargo.clone()
                }
            }
            GroupByField::Vinculo => {
                if self.vinculo.trim().is_empty() {
                    "Sin vínculo".to_string()
                } else {
                    self.vinculo.clone()
                }
            }
        }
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

    pub fn refresh_demographics_for_period(&mut self) {
        let (sex, age_bracket) = crate::core::locale::derive_ci_demographics(
            &self.ci,
            self.vacant,
            period_year(&self.period),
        );
        self.sex = sex;
        self.age_bracket = age_bracket;
    }
}

#[derive(Debug, Clone)]
pub struct MonthMeta {
    pub id: i64,
    pub period: String,
    pub label: String,
    pub closed: bool,
    pub is_active: bool,
    pub sort_order: i32,
    pub created_at: String,
    pub plazas_count: usize,
    pub covered_count: usize,
    pub payroll_cents: i64,
}

#[derive(Debug, Clone)]
pub struct MonthSnapshot {
    pub code: String,
    pub label: String,
    pub closed: bool,
    pub workers: Vec<WorkerRecord>,
}

#[derive(Debug, Clone)]
pub struct ImportProfile {
    pub id: i64,
    pub name: String,
    pub mapping_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct PlantillaGroupSummary {
    pub key: String,
    pub plazas: usize,
    pub covered: usize,
    pub vacant: usize,
    pub in_mission: usize,
    pub pluriempleo: usize,
    pub total_cents: i64,
}

pub fn summarize_worker_groups(
    workers: &[&WorkerRecord],
    field: GroupByField,
    schema: &[SchemaColumnDef],
) -> Vec<PlantillaGroupSummary> {
    let mut out: Vec<PlantillaGroupSummary> = Vec::new();
    for &w in workers {
        let key = w.group_key(field);
        let row_total = w.total_cents_with_schema(schema);
        if let Some(g) = out.iter_mut().find(|g| g.key == key) {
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
            g.total_cents += row_total;
        } else {
            out.push(PlantillaGroupSummary {
                key,
                plazas: 1,
                covered: usize::from(!w.vacant),
                vacant: usize::from(w.vacant),
                in_mission: usize::from(w.in_mission),
                pluriempleo: usize::from(w.vinculo == "Pluriempleo"),
                total_cents: row_total,
            });
        }
    }
    if field == GroupByField::Grupo {
        out.sort_by(|a, b| roman_group_rank(&a.key).cmp(&roman_group_rank(&b.key)));
    }
    out
}

pub fn normalize_roman_group(raw: &str) -> String {
    let cleaned = raw
        .trim()
        .to_ascii_uppercase()
        .replace('1', "I")
        .replace([' ', '.'], "");
    if cleaned.is_empty() {
        return String::new();
    }
    cleaned
}

pub fn group_bucket_for(group: &str) -> &'static str {
    match group {
        "IV" | "V" | "VI" | "VII" | "VIII" | "IX" => "IV–IX",
        "X" | "XI" | "X1" | "XII" | "XIII" | "XIV" => "X–XIV",
        "XV" | "XVI" | "XVII" | "XVIII" | "XIX" => "XV–XIX",
        _ => "XX–XXV",
    }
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

/// Genera las 22 escalas salariales oficiales base desde el grupo IV hasta el XXV.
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

#[derive(Debug, Clone)]
pub struct ComparisonRow {
    pub estamento: String,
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
            _ => a.estamento.cmp(&b.estamento),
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
        } else if a.severity == crate::core::audit::Severity::Error {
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

pub fn sort_users(rows: &mut [&crate::core::auth::UserAccount], col: i32, asc: bool) {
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

pub fn sort_schema(rows: &mut [&SchemaColumnDef], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a
                .display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase()),
            2 => a.data_type.label().cmp(b.data_type.label()),
            3 => a.excel_source.cmp(&b.excel_source),
            4 => a.visible.cmp(&b.visible),
            5 => a.sum_in_total.cmp(&b.sum_in_total),
            _ => a.sort_order.cmp(&b.sort_order),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn sort_catalog(rows: &mut [&CatalogEntry], col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            1 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            2 => a.plaza_prefix.cmp(&b.plaza_prefix),
            3 => a.active.cmp(&b.active),
            4 => a.is_system.cmp(&b.is_system),
            _ => a.code.cmp(&b.code),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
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
    let mut est_list: Vec<String> = ESTAMENTOS.iter().map(|s| (*s).to_string()).collect();
    for w in base.iter().chain(target.iter()) {
        if !w.estamento.trim().is_empty() && !est_list.iter().any(|e| e == &w.estamento) {
            est_list.push(w.estamento.clone());
        }
    }

    let mut rows = Vec::with_capacity(est_list.len());
    for est in est_list {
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

/// Recalcula salarios base únicamente en el mes indicado (nunca altera meses cerrados).
pub fn recalculate_workers_from_scales(
    workers: &mut [WorkerRecord],
    scales: &[ScaleRow],
    active_period: &str,
) -> usize {
    let map: HashMap<&str, i64> = scales
        .iter()
        .map(|s| (s.group.as_str(), s.base_cents))
        .collect();
    let mut updated = 0usize;
    for w in workers.iter_mut() {
        if w.vacant || w.period != active_period {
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
        .filter(|a| a.is_open() && a.severity == crate::core::audit::Severity::Error)
        .count();
    let active_warnings = audit
        .iter()
        .filter(|a| a.is_open() && a.severity == crate::core::audit::Severity::Warning)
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

pub fn plaza_prefix_for(estamento: &str) -> &'static str {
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

#[derive(Debug, Clone)]
pub struct EstamentoBucket {
    pub label: String,
    pub covered: usize,
    pub vacant: usize,
    pub total: usize,
}

pub fn estamento_distribution(workers: &[WorkerRecord]) -> Vec<EstamentoBucket> {
    let mut map: HashMap<String, (usize, usize)> = HashMap::new();
    for est in ESTAMENTOS {
        map.insert(est.to_string(), (0, 0));
    }
    for w in workers {
        let est = if w.estamento.is_empty() { "Administrativos" } else { &w.estamento };
        let entry = map.entry(est.to_string()).or_insert((0, 0));
        if w.vacant {
            entry.1 += 1;
        } else {
            entry.0 += 1;
        }
    }
    ESTAMENTOS
        .iter()
        .map(|est| {
            let (cov, vac) = map.get(*est).copied().unwrap_or((0, 0));
            EstamentoBucket {
                label: est.to_string(),
                covered: cov,
                vacant: vac,
                total: cov + vac,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct SalaryGroupBucket {
    pub group: String,
    pub count: usize,
}

pub fn salary_group_distribution(workers: &[WorkerRecord]) -> Vec<SalaryGroupBucket> {
    let mut map: HashMap<String, usize> = HashMap::new();
    for w in workers {
        if !w.vacant {
            let g = if w.salary_group.is_empty() { "IV" } else { &w.salary_group };
            *map.entry(g.to_string()).or_insert(0) += 1;
        }
    }
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();
    keys.into_iter()
        .map(|g| SalaryGroupBucket {
            count: map.get(&g).copied().unwrap_or(0),
            group: g,
        })
        .collect()
}

