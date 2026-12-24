use std::collections::HashMap;

use rusqlite::{params, OptionalExtension, Transaction};

use crate::core::{
    format_current_timestamp, AuditFixKind, AuditItem, Severity, SheetPreviewInfo, WorkerRecord,
};
use crate::db::Database;

impl Database {
    pub fn period_worker_count(&self, period: &str) -> Result<usize, String> {
        let cnt: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM plantilla_registros WHERE period = ?1",
                params![period],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error contando registros del mes {period}: {e}"))?;
        Ok(cnt.max(0) as usize)
    }

    pub fn save_workers_for_period(
        &self,
        period: &str,
        workers: &[WorkerRecord],
    ) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción plantilla: {e}"))?;
        let month_id = ensure_month_in_tx(&tx, period, period, false)?;
        write_workers_in_tx(&tx, month_id, period, workers)?;
        tx.commit()
            .map_err(|e| format!("Error confirmando mes {period}: {e}"))
    }

    pub fn import_sheets_atomic(
        &self,
        sheets: &[SheetPreviewInfo],
        audits: &[Vec<AuditItem>],
    ) -> Result<Vec<String>, String> {
        if sheets.is_empty() {
            return Err("No hay hojas seleccionadas para importar.".to_string());
        }
        if sheets.len() != audits.len() {
            return Err("Cantidad de hojas y auditorías no coincide.".to_string());
        }

        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error iniciando transacción atómica de importación: {e}"))?;

        let existing_active: Option<String> = tx
            .query_row(
                "SELECT period FROM months WHERE is_active = 1 LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Error verificando mes activo previo: {e}"))?;

        let mut imported_periods = Vec::with_capacity(sheets.len());
        for (idx, (sh, audit_items)) in sheets.iter().zip(audits.iter()).enumerate() {
            let clean_period = sh.target_period.trim();
            if clean_period.is_empty() {
                return Err(format!(
                    "La hoja \"{}\" no tiene período asignado.",
                    sh.sheet_name
                ));
            }
            let clean_label = if sh.target_label.trim().is_empty() {
                clean_period
            } else {
                sh.target_label.trim()
            };
            let month_id = ensure_month_in_tx(&tx, clean_period, clean_label, false)?;
            // Solo activa el primer mes importado si previamente NO existía ningún mes activo en BD.
            if existing_active.is_none() && idx == 0 {
                tx.execute("UPDATE months SET is_active = 0", [])
                    .map_err(|e| format!("Error preparando mes activo inicial: {e}"))?;
                tx.execute(
                    "UPDATE months SET is_active = 1 WHERE id = ?1",
                    params![month_id],
                )
                .map_err(|e| format!("Error marcando mes inicial activo: {e}"))?;
            }
            write_workers_in_tx(&tx, month_id, clean_period, &sh.workers)?;
            write_audit_in_tx(&tx, month_id, clean_period, audit_items)?;
            imported_periods.push(clean_period.to_string());
        }

        tx.commit()
            .map_err(|e| format!("Error confirmando importación atómica: {e}"))?;
        Ok(imported_periods)
    }

    pub fn load_workers_for_period(&self, period: &str) -> Result<Vec<WorkerRecord>, String> {
        let mut extras_map: HashMap<String, HashMap<String, i64>> = HashMap::new();
        {
            let mut estmt = self
                .conn
                .prepare(
                    "SELECT plaza, col_key, value_cents FROM worker_extra_values
                     WHERE period = ?1",
                )
                .map_err(|e| format!("Error consultando extras: {e}"))?;
            let erows = estmt
                .query_map(params![period], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| format!("Error leyendo extras: {e}"))?;
            for row in erows {
                let (plaza, key, val) = row.map_err(|e| format!("Error fila extra: {e}"))?;
                extras_map.entry(plaza).or_default().insert(key, val);
            }
        }

        let mut stmt = self
            .conn
            .prepare(
                "SELECT period, plaza, full_name, ci, cargo, estamento, category,
                        salary_group, vinculo, sex, age_bracket, basic_cents,
                        seniority_years, seniority_cents, special_conditions_cents,
                        sium_cents, maestria_cents, teaching_cat_cents, as_doc_cents,
                        hospitalized_patients_cents, c_espc_cents, g_elec_cents,
                        ptes_hosp_cents, guayabo_cents, reported_total_cents,
                        vacant, in_mission,
                        estamento_id, category_id, vinculo_id, cargo_id
                 FROM plantilla_registros
                 WHERE period = ?1
                 ORDER BY rowid ASC",
            )
            .map_err(|e| format!("Error consultando plantilla: {e}"))?;
        let rows = stmt
            .query_map(params![period], |r| {
                let plaza: String = r.get(1)?;
                let sex_s: String = r.get(9)?;
                let age_s: String = r.get(10)?;
                Ok(WorkerRecord {
                    period: r.get(0)?,
                    plaza,
                    full_name: r.get(2)?,
                    ci: r.get(3)?,
                    cargo: r.get(4)?,
                    estamento: r.get(5)?,
                    category: r.get(6)?,
                    salary_group: r.get(7)?,
                    vinculo: r.get(8)?,
                    sex: static_sex(&sex_s),
                    age_bracket: static_age_bracket(&age_s),
                    basic_cents: r.get(11)?,
                    seniority_years: r.get::<_, i64>(12)?.max(0) as u16,
                    seniority_cents: r.get(13)?,
                    special_conditions_cents: r.get(14)?,
                    sium_cents: r.get(15)?,
                    maestria_cents: r.get(16)?,
                    teaching_cat_cents: r.get(17)?,
                    as_doc_cents: r.get(18)?,
                    hospitalized_patients_cents: r.get(19)?,
                    c_espc_cents: r.get(20)?,
                    g_elec_cents: r.get(21)?,
                    ptes_hosp_cents: r.get(22)?,
                    guayabo_cents: r.get(23)?,
                    reported_total_cents: r.get(24)?,
                    vacant: r.get::<_, i32>(25)? != 0,
                    in_mission: r.get::<_, i32>(26)? != 0,
                    estamento_id: r.get(27)?,
                    category_id: r.get(28)?,
                    vinculo_id: r.get(29)?,
                    cargo_id: r.get(30)?,
                    extra_cents: HashMap::new(),
                })
            })
            .map_err(|e| format!("Error leyendo plantilla: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            let mut w = row.map_err(|e| format!("Error fila plantilla: {e}"))?;
            if let Some(ex) = extras_map.remove(&w.plaza) {
                w.extra_cents = ex;
            }
            out.push(w);
        }
        Ok(out)
    }

    pub fn save_audit_for_period(&self, period: &str, items: &[AuditItem]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción auditoría: {e}"))?;
        let month_id = ensure_month_in_tx(&tx, period, period, false)?;
        write_audit_in_tx(&tx, month_id, period, items)?;
        tx.commit()
            .map_err(|e| format!("Error confirmando auditoría: {e}"))
    }

    pub fn load_audit_for_period(&self, period: &str) -> Result<Vec<AuditItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, rule, title, severity, plaza, worker_name, message,
                        actual_value, suggested_value, fix_label, fix_kind,
                        resolved, ignored, ignore_reason
                 FROM audit_items
                 WHERE period = ?1
                 ORDER BY id ASC",
            )
            .map_err(|e| format!("Error consultando auditoría de {period}: {e}"))?;
        let rows = stmt
            .query_map(params![period], map_audit_row)
            .map_err(|e| format!("Error leyendo auditoría de {period}: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila auditoría: {e}"))?);
        }
        Ok(out)
    }
}

fn ensure_month_in_tx(
    tx: &Transaction<'_>,
    period: &str,
    label: &str,
    closed: bool,
) -> Result<i64, String> {
    let clean_period = period.trim();
    let clean_label = if label.trim().is_empty() {
        clean_period
    } else {
        label.trim()
    };
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM months WHERE period = ?1",
            params![clean_period],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(|e| format!("Error consultando mes {clean_period}: {e}"))?
    {
        if clean_label != clean_period {
            tx.execute(
                "UPDATE months SET label = ?1 WHERE id = ?2",
                params![clean_label, id],
            )
            .map_err(|e| format!("Error actualizando etiqueta de {clean_period}: {e}"))?;
        }
        tx.execute(
            "INSERT INTO months_snapshots (code, label, closed, sort_order)
             VALUES (?1, ?2, ?3, 10)
             ON CONFLICT(code) DO UPDATE SET
               label = excluded.label",
            params![clean_period, clean_label, i32::from(closed)],
        )
        .map_err(|e| format!("Error sincronizando snapshot {clean_period}: {e}"))?;
        return Ok(id);
    }

    let now = format_current_timestamp();
    tx.execute(
        "INSERT INTO months (period, label, closed, is_active, sort_order, created_at)
         VALUES (?1, ?2, ?3, 0, 10, ?4)",
        params![clean_period, clean_label, i32::from(closed), now],
    )
    .map_err(|e| format!("Error insertando mes {clean_period}: {e}"))?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO months_snapshots (code, label, closed, sort_order)
         VALUES (?1, ?2, ?3, 10)
         ON CONFLICT(code) DO UPDATE SET
           label = excluded.label,
           closed = excluded.closed",
        params![clean_period, clean_label, i32::from(closed)],
    )
    .map_err(|e| format!("Error insertando snapshot {clean_period}: {e}"))?;
    Ok(id)
}

fn write_workers_in_tx(
    tx: &Transaction<'_>,
    month_id: i64,
    period: &str,
    workers: &[WorkerRecord],
) -> Result<(), String> {
    tx.execute(
        "DELETE FROM plantilla_registros WHERE month_id = ?1 OR period = ?2",
        params![month_id, period],
    )
    .map_err(|e| format!("Error limpiando mes {period}: {e}"))?;
    tx.execute(
        "DELETE FROM worker_extra_values WHERE month_id = ?1 OR period = ?2",
        params![month_id, period],
    )
    .map_err(|e| format!("Error limpiando extras {period}: {e}"))?;

    for w in workers {
        tx.execute(
            "INSERT INTO plantilla_registros (
                month_id, period, plaza, full_name, ci, cargo, estamento, category,
                salary_group, vinculo, sex, age_bracket, basic_cents,
                seniority_years, seniority_cents, special_conditions_cents,
                sium_cents, maestria_cents, teaching_cat_cents, as_doc_cents,
                hospitalized_patients_cents, c_espc_cents, g_elec_cents,
                ptes_hosp_cents, guayabo_cents, reported_total_cents,
                vacant, in_mission,
                estamento_id, category_id, vinculo_id, cargo_id
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28,
                ?29, ?30, ?31, ?32
             )",
            params![
                month_id,
                period,
                w.plaza,
                w.full_name,
                w.ci,
                w.cargo,
                w.estamento,
                w.category,
                w.salary_group,
                w.vinculo,
                w.sex,
                w.age_bracket,
                w.basic_cents,
                i64::from(w.seniority_years),
                w.seniority_cents,
                w.special_conditions_cents,
                w.sium_cents,
                w.maestria_cents,
                w.teaching_cat_cents,
                w.as_doc_cents,
                w.hospitalized_patients_cents,
                w.c_espc_cents,
                w.g_elec_cents,
                w.ptes_hosp_cents,
                w.guayabo_cents,
                w.reported_total_cents,
                i32::from(w.vacant),
                i32::from(w.in_mission),
                w.estamento_id,
                w.category_id,
                w.vinculo_id,
                w.cargo_id,
            ],
        )
        .map_err(|e| format!("Error guardando plaza {}: {e}", w.plaza))?;
        for (col_key, &cents) in &w.extra_cents {
            if cents != 0 {
                tx.execute(
                    "INSERT INTO worker_extra_values
                     (month_id, period, plaza, col_key, value_text, value_cents)
                     VALUES (?1, ?2, ?3, ?4, '', ?5)",
                    params![month_id, period, w.plaza, col_key, cents],
                )
                .map_err(|e| format!("Error guardando extra {col_key}: {e}"))?;
            }
        }
    }
    Ok(())
}

fn write_audit_in_tx(
    tx: &Transaction<'_>,
    month_id: i64,
    period: &str,
    items: &[AuditItem],
) -> Result<(), String> {
    tx.execute(
        "DELETE FROM audit_items WHERE month_id = ?1 OR period = ?2",
        params![month_id, period],
    )
    .map_err(|e| format!("Error limpiando auditoría de {period}: {e}"))?;
    let base_id: i64 = tx
        .query_row("SELECT COALESCE(MAX(id), 0) FROM audit_items", [], |r| {
            r.get(0)
        })
        .map_err(|e| format!("Error calculando id base de auditoría: {e}"))?;
    for (idx, a) in items.iter().enumerate() {
        let row_id = base_id + idx as i64 + 1;
        let sev = match a.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let fk = match a.fix_kind {
            AuditFixKind::FillTotal => "fill_total",
            AuditFixKind::PrependZero => "prepend_zero",
            AuditFixKind::FixGroupXi => "fix_group_xi",
            AuditFixKind::RecalculateSum => "recalc_sum",
            AuditFixKind::VerifyLink => "verify_link",
            AuditFixKind::ConfirmNote => "confirm_note",
            AuditFixKind::FixInvalidMoney => "fix_invalid_money",
        };
        tx.execute(
            "INSERT INTO audit_items (
                id, month_id, period, rule, title, severity, plaza, worker_name, message,
                actual_value, suggested_value, fix_label, fix_kind,
                resolved, ignored, ignore_reason
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                row_id,
                month_id,
                period,
                a.rule,
                a.title,
                sev,
                a.plaza,
                a.worker_name,
                a.message,
                a.actual_value,
                a.suggested_value,
                a.fix_label,
                fk,
                i32::from(a.resolved),
                i32::from(a.ignored),
                a.ignore_reason,
            ],
        )
        .map_err(|e| format!("Error guardando auditoría de {period}: {e}"))?;
    }
    Ok(())
}

fn map_audit_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AuditItem> {
    let sev_s: String = r.get(3)?;
    let fk_s: String = r.get(10)?;
    let severity = if sev_s == "warning" {
        Severity::Warning
    } else {
        Severity::Error
    };
    let fix_kind = match fk_s.as_str() {
        "fill_total" => AuditFixKind::FillTotal,
        "prepend_zero" => AuditFixKind::PrependZero,
        "fix_group_xi" => AuditFixKind::FixGroupXi,
        "recalc_sum" => AuditFixKind::RecalculateSum,
        "verify_link" => AuditFixKind::VerifyLink,
        "fix_invalid_money" => AuditFixKind::FixInvalidMoney,
        _ => AuditFixKind::ConfirmNote,
    };
    Ok(AuditItem {
        id: r.get::<_, i64>(0)?.max(1) as usize,
        rule: r.get(1)?,
        title: r.get(2)?,
        severity,
        plaza: r.get(4)?,
        worker_name: r.get(5)?,
        message: r.get(6)?,
        actual_value: r.get(7)?,
        suggested_value: r.get(8)?,
        fix_label: r.get(9)?,
        fix_kind,
        resolved: r.get::<_, i32>(11)? != 0,
        ignored: r.get::<_, i32>(12)? != 0,
        ignore_reason: r.get(13)?,
    })
}

fn static_sex(s: &str) -> &'static str {
    match s {
        "F" => "F",
        "M" => "M",
        _ => "—",
    }
}

fn static_age_bracket(s: &str) -> &'static str {
    match s {
        "<30" => "<30",
        "30–44" | "30-44" => "30–44",
        "45–59" | "45-59" => "45–59",
        "60+" => "60+",
        _ => "—",
    }
}
