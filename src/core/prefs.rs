use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use crate::core::model::{
    AccentPreset, CargoDisplayMode, ColAlign, DensityMode, GroupByField, TextScale, ThemeMode,
};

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

// Columnas: 0 Estamento, 1 Base cub., 2 Obj cub., 3 Nómina base, 4 Nómina obj., 5 Diferencia.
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

// Columnas Catálogos: 0 Código, 1 Nombre, 2 Prefijo / Alias, 3 Estado, 4 Tipo.
pub const DEFAULT_CATALOG_ALIGN: [ColAlign; 5] = [
    ColAlign::Center,
    ColAlign::Left,
    ColAlign::Center,
    ColAlign::Center,
    ColAlign::Center,
];

pub const DEFAULT_NOMINA_WIDTHS: [i32; 12] = [74, 220, 114, 150, 54, 68, 175, 96, 88, 96, 98, 112];
pub const DEFAULT_COMP_WIDTHS: [i32; 6] = [180, 96, 96, 118, 118, 118];
pub const DEFAULT_SCALE_WIDTHS: [i32; 6] = [90, 126, 118, 118, 108, 126];
pub const DEFAULT_ACTIVITY_WIDTHS: [i32; 3] = [96, 126, 360];
pub const DEFAULT_AUDIT_WIDTHS: [i32; 5] = [96, 78, 185, 290, 190];
pub const DEFAULT_USERS_WIDTHS: [i32; 4] = [240, 130, 108, 96];
pub const DEFAULT_MAPPING_WIDTHS: [i32; 5] = [190, 200, 130, 190, 102];
pub const DEFAULT_SCHEMA_WIDTHS: [i32; 6] = [54, 248, 114, 96, 76, 86];
pub const DEFAULT_CATALOG_WIDTHS: [i32; 5] = [84, 240, 150, 96, 96];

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
    pub nomina_hidden_cols: HashSet<String>,
    pub nomina_group_by: GroupByField,
    pub cargo_display_mode: CargoDisplayMode,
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
    pub cat_sort_col: i32,
    pub cat_sort_asc: bool,
    pub cat_align: [ColAlign; 5],
    pub cat_widths: [i32; 5],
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
            nomina_hidden_cols: HashSet::new(),
            nomina_group_by: GroupByField::Estamento,
            cargo_display_mode: CargoDisplayMode::Column,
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
            cat_sort_col: 0,
            cat_sort_asc: true,
            cat_align: DEFAULT_CATALOG_ALIGN,
            cat_widths: DEFAULT_CATALOG_WIDTHS,
        }
    }
}

impl Preferences {
    pub fn is_nomina_col_hidden(&self, key: &str) -> bool {
        if key == "cargo_actual" && self.cargo_display_mode != CargoDisplayMode::Column {
            return true;
        }
        self.nomina_hidden_cols.contains(key)
    }

    pub fn toggle_nomina_col_hidden(&mut self, key: &str, hidden: bool) {
        if hidden {
            self.nomina_hidden_cols.insert(key.to_string());
        } else {
            self.nomina_hidden_cols.remove(key);
        }
    }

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
            8 => {
                self.cat_sort_col = 0;
                self.cat_sort_asc = true;
                self.cat_align = DEFAULT_CATALOG_ALIGN;
                self.cat_widths = DEFAULT_CATALOG_WIDTHS;
            }
            _ => {
                self.nomina_sort_col = 0;
                self.nomina_sort_asc = true;
                self.nomina_align = DEFAULT_NOMINA_ALIGN;
                self.nomina_widths = DEFAULT_NOMINA_WIDTHS;
                self.nomina_extra_cols = 0;
                self.nomina_hidden_cols.clear();
                self.nomina_group_by = GroupByField::Estamento;
                self.cargo_display_mode = CargoDisplayMode::Column;
            }
        }
    }

    pub fn to_conf(&self) -> String {
        let mut hidden: Vec<&str> = self.nomina_hidden_cols.iter().map(String::as_str).collect();
        hidden.sort_unstable();
        format!(
            concat!(
                "theme={}\naccent={}\ndensity={}\ntext_scale={}\nreduce_transparency={}\n",
                "nomina_sort_col={}\nnomina_sort_asc={}\nnomina_align={}\nnomina_widths={}\n",
                "nomina_extra_cols={}\nnomina_hidden_cols={}\nnomina_group_by={}\n",
                "cargo_display_mode={}\n",
                "comp_sort_col={}\ncomp_sort_asc={}\ncomp_align={}\ncomp_widths={}\n",
                "scale_sort_col={}\nscale_sort_asc={}\nscale_align={}\nscale_widths={}\n",
                "activity_sort_col={}\nactivity_sort_asc={}\nactivity_align={}\n",
                "activity_widths={}\n",
                "audit_sort_col={}\naudit_sort_asc={}\naudit_align={}\naudit_widths={}\n",
                "users_sort_col={}\nusers_sort_asc={}\nusers_align={}\nusers_widths={}\n",
                "mapping_sort_col={}\nmapping_sort_asc={}\nmapping_align={}\nmapping_widths={}\n",
                "schema_sort_col={}\nschema_sort_asc={}\nschema_align={}\nschema_widths={}\n",
                "cat_sort_col={}\ncat_sort_asc={}\ncat_align={}\ncat_widths={}\n",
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
            hidden.join(","),
            self.nomina_group_by.as_key(),
            self.cargo_display_mode.as_key(),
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
            self.cat_sort_col,
            self.cat_sort_asc,
            encode_aligns(&self.cat_align),
            encode_widths(&self.cat_widths),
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
                "nomina_hidden_cols" => {
                    prefs.nomina_hidden_cols = v
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .collect();
                }
                "nomina_group_by" => prefs.nomina_group_by = GroupByField::from_key(v),
                "cargo_display_mode" => prefs.cargo_display_mode = CargoDisplayMode::from_key(v),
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
                "cat_sort_col" => {
                    prefs.cat_sort_col = v.trim().parse().unwrap_or(0).clamp(0, 4);
                }
                "cat_sort_asc" => prefs.cat_sort_asc = v.trim() != "false",
                "cat_align" => prefs.cat_align = decode_aligns(v, DEFAULT_CATALOG_ALIGN),
                "cat_widths" => prefs.cat_widths = decode_widths(v, DEFAULT_CATALOG_WIDTHS),
                _ => {}
            }
        }
        prefs
    }
}

/// Directorio local único bajo `%LOCALAPPDATA%\RH-Salud` (en Windows) sin fallback a `%APPDATA%`.
pub fn app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            if !local.is_empty() {
                return PathBuf::from(local).join("RH-Salud");
            }
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile)
                    .join("AppData")
                    .join("Local")
                    .join("RH-Salud");
            }
        }
        std::env::temp_dir().join("RH-Salud")
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("rh-salud");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("rh-salud");
            }
        }
        std::env::temp_dir().join("rh-salud")
    }
}

pub fn preferences_path() -> PathBuf {
    app_data_dir().join("preferencias.conf")
}

/// Lee preferencias locales devolviendo error explícito si el archivo existe pero no puede leerse.
pub fn load_preferences_checked() -> Result<Preferences, String> {
    let path = preferences_path();
    match fs::read_to_string(&path) {
        Ok(contents) => Ok(Preferences::from_conf(&contents)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(err) => Err(format!(
            "No se pudieron leer las preferencias en {}: {err}",
            path.display()
        )),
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
