use std::fs;
use std::path::Path;

use crate::core::audit::{
    audit_error_mapping, audit_kind_label, build_errors_export_csv, build_errors_export_tsv,
    AuditItem, Severity,
};
use crate::core::locale::format_cents;
use crate::core::model::WorkerRecord;
use crate::core::schema::{
    default_schema_columns, SchemaColumnDef, SchemaDataType, FIXED_EXCEL_COLUMNS,
};
use crate::core::ESTAMENTOS;

fn is_csv_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

pub fn is_xlsx_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
}

pub fn build_clean_template_tsv() -> String {
    let headers: Vec<&str> = FIXED_EXCEL_COLUMNS.iter().map(|f| f.excel_header).collect();
    let mut out = headers.join("\t");
    out.push('\n');
    out
}

pub fn build_clean_template_csv() -> String {
    let mut wtr = csv::WriterBuilder::new().from_writer(Vec::new());
    let headers: Vec<&str> = FIXED_EXCEL_COLUMNS.iter().map(|f| f.excel_header).collect();
    let _ = wtr.write_record(&headers);
    let bytes = wtr.into_inner().unwrap_or_default();
    let body = String::from_utf8(bytes).unwrap_or_default();
    format!("\u{feff}{body}")
}

fn export_columns<'a>(schema: &'a [SchemaColumnDef]) -> Vec<&'a SchemaColumnDef> {
    let mut cols: Vec<&SchemaColumnDef> = schema.iter().filter(|c| c.exportable).collect();
    cols.sort_by_key(|c| c.sort_order);
    cols
}

pub fn build_export_tsv_with_schema(
    workers: &[WorkerRecord],
    schema: &[SchemaColumnDef],
) -> String {
    let dyn_cols = export_columns(schema);
    if dyn_cols.is_empty() {
        return build_clean_template_tsv();
    }
    let mut headers = vec![
        "Mes / Snapshot".to_string(),
        "Plaza".to_string(),
        "Estamento".to_string(),
        "Vínculo / Misión".to_string(),
    ];
    for c in &dyn_cols {
        headers.push(c.display_name.clone());
    }
    let mut out = headers.join("\t");
    out.push('\n');
    for w in workers {
        let link = if w.in_mission {
            format!("{} / Misión", w.vinculo)
        } else {
            w.vinculo.clone()
        };
        let mut row = vec![w.period.clone(), w.plaza.clone(), w.estamento.clone(), link];
        for c in &dyn_cols {
            row.push(w.column_display_value(c, schema));
        }
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

pub fn build_export_csv_with_schema(
    workers: &[WorkerRecord],
    schema: &[SchemaColumnDef],
) -> String {
    let dyn_cols = export_columns(schema);
    let mut wtr = csv::WriterBuilder::new().from_writer(Vec::new());
    let mut headers = vec![
        "Mes / Snapshot".to_string(),
        "Plaza".to_string(),
        "Estamento".to_string(),
        "Vínculo / Misión".to_string(),
    ];
    for c in &dyn_cols {
        headers.push(c.display_name.clone());
    }
    let _ = wtr.write_record(&headers);
    for w in workers {
        let link = if w.in_mission {
            format!("{} / Misión", w.vinculo)
        } else {
            w.vinculo.clone()
        };
        let mut row = vec![w.period.clone(), w.plaza.clone(), w.estamento.clone(), link];
        for c in &dyn_cols {
            let val = if c.key == "ci" && !w.ci.trim().is_empty() {
                format!("'{}", w.ci)
            } else {
                w.column_display_value(c, schema)
            };
            row.push(val);
        }
        let _ = wtr.write_record(&row);
    }
    let bytes = wtr.into_inner().unwrap_or_default();
    let body = String::from_utf8(bytes).unwrap_or_default();
    format!("\u{feff}{body}")
}

fn write_export_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {e}"))?;
    }
    fs::write(path, content).map_err(|e| format!("No se pudo escribir el archivo: {e}"))
}

fn write_workers_sheet_with_schema(
    sheet: &mut rust_xlsxwriter::Worksheet,
    tab_name: &str,
    workers: &[WorkerRecord],
    schema: &[SchemaColumnDef],
) -> Result<(), String> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder};

    let dyn_cols = export_columns(schema);
    let total_col_count = 4 + dyn_cols.len();
    if total_col_count <= 4 {
        return Err("No hay columnas exportables configuradas en el esquema.".to_string());
    }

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

    let last_col = (total_col_count - 1) as u16;
    sheet
        .merge_range(
            0,
            0,
            0,
            last_col,
            &format!("RH Salud — {tab_name} ({total_col_count} columnas)"),
            &title_fmt,
        )
        .map_err(|e| format!("No se pudo escribir título Excel: {e}"))?;
    sheet
        .set_row_height(0, 26)
        .map_err(|e| format!("Error de formato de fila: {e}"))?;
    sheet
        .set_row_height(1, 30)
        .map_err(|e| format!("Error de formato de fila: {e}"))?;

    let fixed_meta = [
        ("Mes / Snapshot", 11.0),
        ("Plaza", 10.0),
        ("Estamento", 20.0),
        ("Vínculo / Misión", 16.0),
    ];
    for (idx, (hdr, width)) in fixed_meta.iter().enumerate() {
        let c = idx as u16;
        sheet
            .write_string_with_format(1, c, *hdr, &header_fmt)
            .map_err(|e| format!("Error al escribir encabezado Excel: {e}"))?;
        sheet
            .set_column_width(c, *width)
            .map_err(|e| format!("Error al ajustar ancho de columna: {e}"))?;
    }
    for (offset, col) in dyn_cols.iter().enumerate() {
        let c = (4 + offset) as u16;
        sheet
            .write_string_with_format(1, c, &col.display_name, &header_fmt)
            .map_err(|e| format!("Error al escribir encabezado Excel: {e}"))?;
        let width = (f64::from(col.suggested_width) / 7.5).clamp(9.0, 32.0);
        sheet
            .set_column_width(c, width)
            .map_err(|e| format!("Error al ajustar ancho de columna: {e}"))?;
    }

    let mut est_order: Vec<String> = ESTAMENTOS.iter().map(|s| (*s).to_string()).collect();
    for w in workers {
        if !w.estamento.trim().is_empty() && !est_order.iter().any(|e| e == &w.estamento) {
            est_order.push(w.estamento.clone());
        }
    }

    let mut row_idx: u32 = 2;
    let mut money_totals: Vec<i64> = vec![0; dyn_cols.len()];

    for est in est_order {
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

            for (offset, col) in dyn_cols.iter().enumerate() {
                let c = (4 + offset) as u16;
                match col.data_type {
                    SchemaDataType::Money | SchemaDataType::Calculated => {
                        let cents = if col.key == "total_a_cobrar_cents" {
                            w.reported_total_cents
                                .unwrap_or_else(|| w.total_cents_with_schema(schema))
                        } else if col.data_type == SchemaDataType::Calculated
                            && !col.formula_expr.trim().is_empty()
                        {
                            crate::core::locale::parse_cents(&w.column_display_value(col, schema))
                                .unwrap_or(0)
                        } else {
                            w.column_money_cents(&col.key)
                        };
                        money_totals[offset] += cents;
                        sheet
                            .write_number_with_format(row_idx, c, cents as f64 / 100.0, &money_fmt)
                            .map_err(|e| format!("Error Excel: {e}"))?;
                    }
                    SchemaDataType::Integer => {
                        let n = if col.key == "antiguedad_anios" || col.key == "antiguedad_anos" {
                            f64::from(w.seniority_years)
                        } else {
                            (w.column_money_cents(&col.key) / 100) as f64
                        };
                        sheet
                            .write_number_with_format(row_idx, c, n, &int_fmt)
                            .map_err(|e| format!("Error Excel: {e}"))?;
                    }
                    SchemaDataType::Ci11 => {
                        sheet
                            .write_string_with_format(row_idx, c, &w.ci, &ci_fmt)
                            .map_err(|e| format!("Error Excel: {e}"))?;
                    }
                    _ => {
                        let val = w.column_display_value(col, schema);
                        let fmt = if matches!(col.key.as_str(), "categoria" | "grupo_salarial") {
                            &center_fmt
                        } else {
                            &text_fmt
                        };
                        sheet
                            .write_string_with_format(row_idx, c, &val, fmt)
                            .map_err(|e| format!("Error Excel: {e}"))?;
                    }
                }
            }
            row_idx += 1;
        }
    }

    sheet
        .merge_range(
            row_idx,
            0,
            row_idx,
            3,
            &format!("TOTAL GENERAL ({} plazas)", workers.len()),
            &total_lbl_fmt,
        )
        .map_err(|e| format!("Error al escribir fila de totales: {e}"))?;
    for (offset, col) in dyn_cols.iter().enumerate() {
        let c = (4 + offset) as u16;
        if matches!(
            col.data_type,
            SchemaDataType::Money | SchemaDataType::Calculated
        ) {
            sheet
                .write_number_with_format(
                    row_idx,
                    c,
                    money_totals[offset] as f64 / 100.0,
                    &total_money_fmt,
                )
                .map_err(|e| format!("Error Excel: {e}"))?;
        } else {
            sheet
                .write_string_with_format(row_idx, c, "", &total_lbl_fmt)
                .map_err(|e| format!("Error Excel: {e}"))?;
        }
    }

    sheet.set_freeze_panes(2, 0).ok();
    sheet
        .autofilter(1, 0, row_idx.saturating_sub(1), last_col)
        .ok();
    Ok(())
}

pub fn export_months_xlsx_with_schema(
    path: &Path,
    months: &[(&str, &[WorkerRecord])],
    schema: &[SchemaColumnDef],
) -> Result<(), String> {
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
        write_workers_sheet_with_schema(sheet, tab_name, workers, schema)?;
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

pub fn export_months_with_schema_to_path(
    path: &Path,
    months: &[(&str, &[WorkerRecord])],
    schema: &[SchemaColumnDef],
) -> Result<(), String> {
    if is_xlsx_path(path) || months.len() > 1 {
        return export_months_xlsx_with_schema(path, months, schema);
    }
    let Some((_, workers)) = months.first() else {
        return Err("No hay meses seleccionados para exportar.".to_string());
    };
    let content = if is_csv_path(path) {
        build_export_csv_with_schema(workers, schema)
    } else {
        build_export_tsv_with_schema(workers, schema)
    };
    write_export_file(path, &content)
}

pub fn export_months_to_path(
    path: &Path,
    months: &[(&str, &[WorkerRecord])],
) -> Result<(), String> {
    export_months_with_schema_to_path(path, months, &default_schema_columns())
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
