use chrono::{Datelike, Local};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleNumberFormat {
    pub decimal_sep: char,
    pub thousands_sep: char,
    pub date_format: String,
    pub source_label: String,
}

impl Default for LocaleNumberFormat {
    fn default() -> Self {
        Self::dot_decimal()
    }
}

impl LocaleNumberFormat {
    pub fn dot_decimal() -> Self {
        Self {
            decimal_sep: '.',
            thousands_sep: ',',
            date_format: "yyyy-MM-dd".to_string(),
            source_label: "Punto decimal (.) / miles (,)".to_string(),
        }
    }

    pub fn comma_decimal() -> Self {
        Self {
            decimal_sep: ',',
            thousands_sep: '.',
            date_format: "dd/MM/yyyy".to_string(),
            source_label: "Coma decimal (,) / miles (.)".to_string(),
        }
    }
}

#[cfg(windows)]
fn query_windows_locale_item(lctype: u32) -> Option<String> {
    const LOCALE_NAME_USER_DEFAULT: *const u16 = std::ptr::null();
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocaleInfoEx(
            lp_locale_name: *const u16,
            lctype: u32,
            lp_lc_data: *mut u16,
            cch_data: i32,
        ) -> i32;
    }
    let mut buf = [0u16; 64];
    let len = unsafe {
        GetLocaleInfoEx(
            LOCALE_NAME_USER_DEFAULT,
            lctype,
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if len <= 1 {
        return None;
    }
    let slice = &buf[..(len as usize - 1)];
    let text = String::from_utf16_lossy(slice).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(windows)]
pub fn detect_windows_locale() -> LocaleNumberFormat {
    const LOCALE_SDECIMAL: u32 = 0x0000_000E;
    const LOCALE_STHOUSAND: u32 = 0x0000_000F;
    const LOCALE_SSHORTDATE: u32 = 0x0000_001F;

    let dec = query_windows_locale_item(LOCALE_SDECIMAL)
        .and_then(|s| s.chars().next())
        .filter(|&c| c == '.' || c == ',')
        .unwrap_or('.');
    let tho = query_windows_locale_item(LOCALE_STHOUSAND)
        .and_then(|s| s.chars().next())
        .filter(|&c| c != dec && (c == '.' || c == ',' || c == ' ' || c == '\u{a0}'))
        .unwrap_or(if dec == ',' { '.' } else { ',' });
    let date_format =
        query_windows_locale_item(LOCALE_SSHORTDATE).unwrap_or_else(|| "dd/MM/yyyy".to_string());
    let tho_lbl = if tho == '\u{a0}' || tho == ' ' {
        "espacio".to_string()
    } else {
        tho.to_string()
    };
    LocaleNumberFormat {
        decimal_sep: dec,
        thousands_sep: tho,
        date_format: date_format.clone(),
        source_label: format!("Windows ({dec} dec / {tho_lbl} miles · {date_format})"),
    }
}

#[cfg(not(windows))]
pub fn detect_windows_locale() -> LocaleNumberFormat {
    LocaleNumberFormat::dot_decimal()
}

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

/// Convierte un texto decimal opcional respetando la configuración regional del sistema.
pub fn parse_cents_with_locale(input: &str, locale: &LocaleNumberFormat) -> Option<i64> {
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
            let comma_count = s.chars().filter(|&ch| ch == ',').count();
            if comma_count > 1 {
                s.replace(',', "")
            } else if after == 3 && locale.decimal_sep != ',' {
                s.replace(',', "")
            } else {
                s.replace(',', ".")
            }
        }
        (None, Some(d)) => {
            let dot_count = s.chars().filter(|&ch| ch == '.').count();
            let after = s.len().saturating_sub(d + 1);
            if dot_count > 1 {
                let (head, tail) = s.split_at(d);
                if locale.thousands_sep == '.' && tail.len() == 4 {
                    s.replace('.', "")
                } else {
                    format!("{}{}", head.replace('.', ""), tail)
                }
            } else if after == 3 && (locale.thousands_sep == '.' || locale.decimal_sep == ',') {
                s.replace('.', "")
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

/// Convierte un texto decimal usando el formato por defecto (punto decimal, coma miles).
pub fn parse_cents(input: &str) -> Option<i64> {
    parse_cents_with_locale(input, &LocaleNumberFormat::dot_decimal())
}

/// Parsea una celda monetaria sin enmascarar texto inválido como cero silencioso.
/// Vacío o guiones explícitos retornan `Ok(0)`; texto inválido retorna `Err(raw)`.
pub fn parse_money_cell_strict(raw: &str, locale: &LocaleNumberFormat) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || matches!(trimmed, "-" | "—" | "–") {
        return Ok(0);
    }
    parse_cents_with_locale(trimmed, locale).ok_or_else(|| trimmed.to_string())
}

pub fn current_year() -> i32 {
    Local::now().year()
}

pub fn period_year(period: &str) -> i32 {
    period
        .split('-')
        .next()
        .and_then(|y| y.trim().parse::<i32>().ok())
        .filter(|&y| (2000..=2100).contains(&y))
        .unwrap_or_else(current_year)
}

/// Deriva sexo y tramo etario desde el CI usando el año real del período o del reloj.
pub fn derive_ci_demographics(
    ci: &str,
    vacant: bool,
    reference_year: i32,
) -> (&'static str, &'static str) {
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
    let pivot = reference_year % 100;
    let birth_year = if yy <= pivot { 2000 + yy } else { 1900 + yy };
    let age = (reference_year - birth_year).max(16);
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

pub fn format_current_timestamp() -> String {
    Local::now().format("%d/%m %H:%M").to_string()
}

pub fn format_clock_hm() -> String {
    Local::now().format("%H:%M").to_string()
}
