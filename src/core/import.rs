use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::audit::{rebuild_audit_items_with_errors, MoneyCellError, Severity};
use crate::core::locale::{
    current_year, derive_ci_demographics, detect_windows_locale, parse_cents_with_locale,
    parse_money_cell_strict, period_year, LocaleNumberFormat,
};
use crate::core::model::{normalize_roman_group, plaza_prefix_for, WorkerRecord};
use crate::core::schema::{default_schema_columns, FixedSchemaField, FIXED_EXCEL_COLUMNS};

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
    pub money_errors: Vec<MoneyCellError>,
    pub detected_headers: Vec<String>,
    pub skipped_separators: usize,
    pub separator_summary: String,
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
    pub detected_headers: Vec<String>,
    pub parsed_workers: Vec<WorkerRecord>,
    pub preview_money_errors: Vec<MoneyCellError>,
    pub sheets: Vec<SheetPreviewInfo>,
    pub import_year: String,
    pub needs_year: bool,
    pub skipped_separators: usize,
    pub locale_summary: String,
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
    let mut month_num = "01";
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
        let cur = current_year();
        (
            format!("{cur}-{month_num}"),
            format!("{month_lbl} {cur}"),
            true,
        )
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
    locale: &LocaleNumberFormat,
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
                    if let Some(cents) = parse_cents_with_locale(val, locale) {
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
    locale: &LocaleNumberFormat,
    overrides: Option<&HashMap<String, String>>,
) -> (Vec<Option<usize>>, Option<usize>) {
    let tokens: Vec<String> = headers.iter().map(|h| normalize_header_token(h)).collect();
    let mut indices = Vec::with_capacity(FIXED_EXCEL_COLUMNS.len());
    for (field_idx, field) in FIXED_EXCEL_COLUMNS.iter().enumerate() {
        if let Some(ov_map) = overrides {
            if let Some(target_header) = ov_map.get(field.db_column) {
                let target_norm = normalize_header_token(target_header);
                if target_norm == "omitir" || target_header == "—" {
                    indices.push(None);
                    continue;
                }
                if let Some((ci, _)) = headers.iter().enumerate().find(|(_, h)| {
                    h.trim().eq_ignore_ascii_case(target_header.trim())
                        || normalize_header_token(h) == target_norm
                }) {
                    indices.push(Some(ci));
                    continue;
                }
            }
        }
        let mut best: Option<(usize, usize)> = None;
        for (col_idx, token) in tokens.iter().enumerate() {
            if !field_matches_header(field, token) {
                continue;
            }
            let sc = score_column_for_field(field_idx, col_idx, token, data_rows, locale);
            if best.is_none_or(|(_, best_sc)| sc > best_sc) {
                best = Some((col_idx, sc));
            }
        }
        indices.push(best.map(|(ci, _)| ci));
    }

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

/// Detecta marcadores reales de pie de página o totales sin jamás eliminar apellidos como "Firmat".
fn is_ignored_row_marker(text_upper: &str, row_has_person_data: bool) -> bool {
    let t = text_upper.trim();
    if t.is_empty() {
        return false;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    let first_word = words.first().copied().unwrap_or("");
    let exact_total = matches!(first_word, "TOTAL" | "SUBTOTAL" | "RESUMEN")
        || t.starts_with("TOTAL GENERAL")
        || t.starts_with("TOTAL ESTAMENTO");
    if exact_total {
        return true;
    }
    let sig_marker = matches!(
        first_word,
        "ELABORADO"
            | "REVISADO"
            | "APROBADO"
            | "CONFECCIONADO"
            | "FIRMA:"
            | "FIRMAS:"
            | "FIRMA"
            | "FIRMAS"
    );
    sig_marker && !row_has_person_data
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

type ParsedRowsResult = (
    Vec<String>,
    usize,
    Vec<Option<usize>>,
    Vec<WorkerRecord>,
    Vec<MoneyCellError>,
);

fn parse_strict_money_field(
    raw: &str,
    plaza: &str,
    worker_name: &str,
    col_label: &str,
    locale: &LocaleNumberFormat,
    errors: &mut Vec<MoneyCellError>,
) -> i64 {
    match parse_money_cell_strict(raw, locale) {
        Ok(cents) => cents,
        Err(bad) => {
            errors.push(MoneyCellError {
                plaza: plaza.to_string(),
                worker_name: worker_name.to_string(),
                col_label: col_label.to_string(),
                raw_value: bad,
            });
            0
        }
    }
}

fn build_workers_from_rows(
    rows: &[Vec<String>],
    active_period: &str,
    locale: &LocaleNumberFormat,
    overrides: Option<&HashMap<String, String>>,
) -> ParsedRowsResult {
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
    let (col_map, surname_col) =
        header_column_indices_with_data(&headers, data_slice, locale, overrides);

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
    let mut money_errors = Vec::new();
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

        if first_upper.starts_with("ESTAMENTO:") {
            if let Some(rest) = row.first().and_then(|s| s.split(':').nth(1)) {
                let clean = rest.split('(').next().unwrap_or("").trim().to_lowercase();
                if let Some(&known) = crate::core::ESTAMENTOS
                    .iter()
                    .find(|e| e.to_lowercase() == clean)
                {
                    current_estamento = known.to_string();
                }
            }
            continue;
        }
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
        let cat_raw = get_cell(row, 5);
        let row_has_person = !ci_digits.is_empty()
            || !cat_raw.is_empty()
            || !cargo.is_empty()
            || !get_cell(row, 9).is_empty();

        if is_ignored_row_marker(&first_upper, row_has_person) {
            continue;
        }
        if name.is_empty() && ci_digits.is_empty() && cargo.is_empty() {
            continue;
        }
        let name_low = name.to_lowercase();
        if is_ignored_row_marker(&name.to_uppercase(), row_has_person) {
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

        let parse_money = |idx: usize, errs: &mut Vec<MoneyCellError>| -> i64 {
            let label = FIXED_EXCEL_COLUMNS
                .get(idx)
                .map_or("Importe", |f| f.excel_header);
            parse_strict_money_field(
                &get_cell(row, idx),
                &plaza,
                &display_name,
                label,
                locale,
                errs,
            )
        };
        let basic_cents = parse_money(9, &mut money_errors);
        let reported_str = get_cell(row, 22);
        let reported_total_cents = if reported_str.is_empty() {
            None
        } else {
            match parse_money_cell_strict(&reported_str, locale) {
                Ok(c) => Some(c),
                Err(bad) => {
                    money_errors.push(MoneyCellError {
                        plaza: plaza.clone(),
                        worker_name: display_name.clone(),
                        col_label: "Total a cobrar".to_string(),
                        raw_value: bad,
                    });
                    None
                }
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
        let category = if cat_raw.is_empty() {
            category_for_estamento_core(&estamento).to_string()
        } else {
            cat_raw
        };
        // Nunca inventar grupo "XV": si viene vacío se guarda vacío para auditoría.
        let salary_group = normalize_roman_group(&get_cell(row, 6));
        let ci = if vacant { String::new() } else { ci_digits };
        let seniority_years = get_cell(row, 10).parse::<u16>().unwrap_or(0);
        let (sex, age_bracket) = derive_ci_demographics(&ci, vacant, period_year(&period));

        let seniority_cents = parse_money(11, &mut money_errors);
        let special_conditions_cents = parse_money(12, &mut money_errors);
        let sium_cents = parse_money(13, &mut money_errors);
        let maestria_cents = parse_money(14, &mut money_errors);
        let teaching_cat_cents = parse_money(15, &mut money_errors);
        let as_doc_cents = parse_money(16, &mut money_errors);
        let hospitalized_patients_cents = parse_money(17, &mut money_errors);
        let c_espc_cents = parse_money(18, &mut money_errors);
        let g_elec_cents = parse_money(19, &mut money_errors);
        let ptes_hosp_cents = parse_money(20, &mut money_errors);
        let guayabo_cents = parse_money(21, &mut money_errors);

        parsed.push(WorkerRecord {
            period,
            plaza,
            full_name: display_name,
            ci,
            cargo: if cargo.is_empty() {
                "Sin cargo especificado".to_string()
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
            seniority_cents,
            special_conditions_cents,
            sium_cents,
            maestria_cents,
            teaching_cat_cents,
            as_doc_cents,
            hospitalized_patients_cents,
            c_espc_cents,
            g_elec_cents,
            ptes_hosp_cents,
            guayabo_cents,
            reported_total_cents: if vacant && reported_total_cents.is_none() {
                None
            } else {
                reported_total_cents
            },
            vacant,
            in_mission,
            estamento_id: None,
            category_id: None,
            vinculo_id: None,
            cargo_id: None,
            extra_cents: HashMap::new(),
        });
    }

    (headers, best_row_idx + 1, col_map, parsed, money_errors)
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
    let stripped = lower.trim_start_matches(|c: char| {
        c.is_ascii_digit() || matches!(c, ' ' | '-' | '–' | '—' | '.' | ')' | ':' | '/' | '\t')
    });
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

pub fn parse_real_layout_rows(
    rows: &[Vec<String>],
    period: &str,
    locale: &LocaleNumberFormat,
) -> (Vec<WorkerRecord>, usize, Vec<String>, Vec<MoneyCellError>) {
    let mut estamento = "Médicos".to_string();
    let mut vinculo = "Plantilla".to_string();
    let mut counters: HashMap<String, usize> = HashMap::new();
    let mut parsed = Vec::new();
    let mut money_errors = Vec::new();
    let mut skipped_separators = 0usize;
    let mut seen_sections: Vec<String> = Vec::new();
    let ref_year = period_year(period);

    let cell = |row: &[String], idx: usize| -> String {
        row.get(idx)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    for row in rows.iter().skip(2) {
        let a = cell(row, 0);
        let b = cell(row, 1);
        let c = cell(row, 2);
        let d = cell(row, 3);
        let e = cell(row, 4);
        let f_raw = cell(row, 5);
        let f_parsed = parse_cents_with_locale(&f_raw, locale);
        let a_low = a.to_lowercase();
        let row_is_header_only = b.is_empty() && d.is_empty() && e.is_empty() && f_parsed.is_none();

        if a.is_empty() && row_is_header_only {
            continue;
        }
        let a_upper = a.to_uppercase();
        if is_ignored_row_marker(&a_upper, !row_is_header_only) {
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
        let (sex, age_bracket) = derive_ci_demographics(&ci_digits, vacant, ref_year);

        let parse_col = |idx: usize, label: &str, errs: &mut Vec<MoneyCellError>| -> i64 {
            parse_strict_money_field(&cell(row, idx), &plaza, &display_name, label, locale, errs)
        };

        let f_money = parse_col(5, "Salario escala", &mut money_errors);
        let mut extra_cents = HashMap::new();
        let ant1 = parse_col(8, "Antigüedad 1", &mut money_errors);
        let ant2 = parse_col(9, "Antigüedad 2", &mut money_errors);
        let ant3 = parse_col(10, "Antigüedad 3", &mut money_errors);
        let ant4 = parse_col(11, "Antigüedad 4", &mut money_errors);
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
        let ext_r = parse_col(17, "Provisional R", &mut money_errors);
        let ext_s = parse_col(18, "Provisional S", &mut money_errors);
        if ext_r != 0 {
            extra_cents.insert("extra_r_cents".to_string(), ext_r);
        }
        if ext_s != 0 {
            extra_cents.insert("extra_s_cents".to_string(), ext_s);
        }

        let z_raw = cell(row, 25);
        let reported_total_cents = if z_raw.is_empty() {
            None
        } else {
            match parse_money_cell_strict(&z_raw, locale) {
                Ok(c) => Some(c),
                Err(bad) => {
                    money_errors.push(MoneyCellError {
                        plaza: plaza.clone(),
                        worker_name: display_name.clone(),
                        col_label: "Total a cobrar (Z)".to_string(),
                        raw_value: bad,
                    });
                    None
                }
            }
        };

        let seniority_cents = parse_col(7, "Antigüedad (importe)", &mut money_errors);
        let special_conditions_cents = parse_col(12, "Cond. especiales M", &mut money_errors)
            + parse_col(13, "Cond. especiales N", &mut money_errors);
        let sium_cents = parse_col(14, "SIUM", &mut money_errors);
        let maestria_cents = parse_col(15, "Maestría", &mut money_errors);
        let teaching_cat_cents = parse_col(16, "Categoría docente", &mut money_errors);
        let as_doc_cents = parse_col(19, "A.S.DOC", &mut money_errors);
        let hospitalized_patients_cents =
            parse_col(20, "Pacientes Hospitalizados", &mut money_errors);
        let c_espc_cents = parse_col(21, "C.ESPC", &mut money_errors);
        let g_elec_cents = parse_col(22, "G.ELEC", &mut money_errors);
        let ptes_hosp_cents = parse_col(23, "Ptes.Hosp", &mut money_errors);
        let guayabo_cents = parse_col(24, "Guayabo", &mut money_errors);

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
            seniority_cents,
            special_conditions_cents,
            sium_cents,
            maestria_cents,
            teaching_cat_cents,
            as_doc_cents,
            hospitalized_patients_cents,
            c_espc_cents,
            g_elec_cents,
            ptes_hosp_cents,
            guayabo_cents,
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
    (parsed, skipped_separators, seen_sections, money_errors)
}

fn summarize_sheet_preview(
    sheet_name: String,
    rows: &[Vec<String>],
    locale: &LocaleNumberFormat,
    overrides: Option<&HashMap<String, String>>,
) -> (SheetPreviewInfo, usize, Vec<bool>, Vec<String>, usize) {
    let default_schema = default_schema_columns();
    let (target_period, target_label, needs_year) = infer_period_from_sheet_name(&sheet_name);
    let use_real_layout =
        overrides.is_none_or(|m| m.is_empty()) && looks_like_real_a_aa_layout(rows);
    if use_real_layout {
        let (workers, skipped_separators, sections, money_errors) =
            parse_real_layout_rows(rows, &target_period, locale);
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
            .count()
            + money_errors.len();
        let matched_fields = vec![true; FIXED_EXCEL_COLUMNS.len()];
        let matched_header_names: Vec<String> = FIXED_EXCEL_COLUMNS
            .iter()
            .map(|f| f.excel_header.to_string())
            .collect();
        let detected_headers: Vec<String> = rows
            .get(1)
            .or_else(|| rows.first())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|h| !h.trim().is_empty())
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
            money_errors,
            detected_headers,
            skipped_separators,
            separator_summary,
        };
        return (info, 2, matched_fields, matched_header_names, 26);
    }

    let (headers, header_row, col_map, workers, money_errors) =
        build_workers_from_rows(rows, &target_period, locale, overrides);
    let matched_fields: Vec<bool> = col_map.iter().map(Option::is_some).collect();
    let matched_header_names: Vec<String> = col_map
        .iter()
        .map(|opt| {
            opt.and_then(|ci| headers.get(ci))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        })
        .collect();
    let detected_headers: Vec<String> = headers
        .iter()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .collect();
    let detected = detected_headers.len();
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
        .count()
        + money_errors.len();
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
        money_errors,
        detected_headers,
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

fn decode_text_bytes(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn parse_delimited_rows(bytes: &[u8], fallback_tab: bool) -> Result<Vec<Vec<String>>, String> {
    let text = decode_text_bytes(bytes);
    let clean = text.trim_start_matches('\u{feff}');
    let first_line = clean.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let delimiter = if fallback_tab || first_line.contains('\t') {
        b'\t'
    } else if first_line.contains(';') {
        b';'
    } else {
        b','
    };
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(clean.as_bytes());
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| format!("Error leyendo CSV/TSV: {e}"))?;
        let row: Vec<String> = rec.iter().map(|s| s.trim().to_string()).collect();
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    Ok(rows)
}

pub fn inspect_import_file(path: &Path) -> Result<ImportFileSummary, String> {
    let locale = detect_windows_locale();
    inspect_import_file_with_options(path, &locale, None)
}

pub fn inspect_import_file_with_options(
    path: &Path,
    locale: &LocaleNumberFormat,
    overrides: Option<&HashMap<String, String>>,
) -> Result<ImportFileSummary, String> {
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
    let mut detected_headers = Vec::new();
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
                let (info, hrow, mfields, mnames, det) =
                    summarize_sheet_preview(name, &data, locale, overrides);
                if sheets.is_empty() {
                    header_row = hrow;
                    matched_fields = mfields;
                    matched_header_names = mnames;
                    detected_headers = info.detected_headers.clone();
                    detected_columns = det;
                }
                if info.plazas_count > 0 || sheets.is_empty() {
                    sheets.push(info);
                }
            }
        }
    } else {
        let bytes = fs::read(path).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
        let data = parse_delimited_rows(&bytes, ext == "tsv")?;
        let (info, hrow, mfields, mnames, det) =
            summarize_sheet_preview("Texto".to_string(), &data, locale, overrides);
        header_row = hrow;
        matched_fields = mfields;
        matched_header_names = mnames;
        detected_headers = info.detected_headers.clone();
        detected_columns = det;
        sheets.push(info);
    }

    let first = sheets
        .first()
        .ok_or_else(|| "No se encontraron datos válidos en el archivo.".to_string())?;
    let sheet_name = first.sheet_name.clone();
    let needs_year = sheets.iter().any(|s| s.needs_year);
    let parsed_workers = first.workers.clone();
    let preview_money_errors = first.money_errors.clone();
    let matched_columns = matched_fields.iter().filter(|&&m| m).count();
    let covered_count = parsed_workers.iter().filter(|w| !w.vacant).count();
    let vacant_count = parsed_workers.len().saturating_sub(covered_count);
    let default_schema = default_schema_columns();
    let total_payroll_cents: i64 = parsed_workers
        .iter()
        .map(|w| w.total_cents_with_schema(&default_schema))
        .sum();
    let skipped_separators: usize = sheets.iter().map(|s| s.skipped_separators).sum();
    let preview_audit =
        rebuild_audit_items_with_errors(&parsed_workers, &[], &preview_money_errors);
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
        detected_headers,
        parsed_workers,
        preview_money_errors,
        sheets,
        import_year: current_year().to_string(),
        needs_year,
        skipped_separators,
        locale_summary: locale.source_label.clone(),
    })
}

/// Diálogo nativo de guardar archivo en Windows.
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

/// Diálogo nativo de abrir archivo Excel/CSV en Windows.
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
