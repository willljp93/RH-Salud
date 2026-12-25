use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};

use crate::core::{
    derive_ci_demographics, format_current_timestamp, period_year, MonthMeta, WorkerRecord,
};
use crate::db::Database;

impl Database {
    pub fn list_months(&self) -> Result<Vec<MonthMeta>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT m.id, m.period, m.label, m.closed, m.is_active, m.sort_order, m.created_at,
                        COUNT(p.plaza) AS total_plazas,
                        COALESCE(SUM(CASE WHEN p.vacant = 0 THEN 1 ELSE 0 END), 0) AS covered_plazas,
                        COALESCE(SUM(p.basic_cents), 0) AS payroll_cents
                   FROM months m
              LEFT JOIN plantilla_registros p ON p.month_id = m.id
               GROUP BY m.id
               ORDER BY m.period DESC, m.id DESC",
            )
            .map_err(|e| format!("Error listando meses: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MonthMeta {
                    id: r.get(0)?,
                    period: r.get(1)?,
                    label: r.get(2)?,
                    closed: r.get::<_, i32>(3)? != 0,
                    is_active: r.get::<_, i32>(4)? != 0,
                    sort_order: r.get(5)?,
                    created_at: r.get(6)?,
                    plazas_count: r.get::<_, i64>(7)?.max(0) as usize,
                    covered_count: r.get::<_, i64>(8)?.max(0) as usize,
                    payroll_cents: r.get::<_, i64>(9).unwrap_or(0),
                })
            })
            .map_err(|e| format!("Error leyendo meses: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila de mes: {e}"))?);
        }
        Ok(out)
    }

    pub fn get_active_month(&self) -> Result<Option<MonthMeta>, String> {
        let months = self.list_months()?;
        if let Some(m) = months.iter().find(|m| m.is_active) {
            return Ok(Some(m.clone()));
        }
        Ok(months.into_iter().next())
    }

    pub fn ensure_month_row(
        &self,
        period: &str,
        label: &str,
        closed: bool,
        sort_order: i32,
        activate_if_none: bool,
    ) -> Result<i64, String> {
        let clean_period = period.trim();
        let clean_label = if label.trim().is_empty() {
            clean_period
        } else {
            label.trim()
        };
        if let Some(existing_id) = self
            .conn
            .query_row(
                "SELECT id FROM months WHERE period = ?1",
                params![clean_period],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(|e| format!("Error buscando mes {clean_period}: {e}"))?
        {
            self.conn
                .execute(
                    "UPDATE months SET label = ?1, closed = ?2, sort_order = ?3 WHERE id = ?4",
                    params![clean_label, i32::from(closed), sort_order, existing_id],
                )
                .map_err(|e| format!("Error actualizando mes {clean_period}: {e}"))?;
            self.sync_snapshot_row(clean_period, clean_label, closed, sort_order)?;
            return Ok(existing_id);
        }

        let active_exists: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM months WHERE is_active = 1", [], |r| {
                r.get(0)
            })
            .map_err(|e| format!("Error verificando meses activos: {e}"))?;
        let make_active = activate_if_none && active_exists == 0;
        let now = format_current_timestamp();
        self.conn
            .execute(
                "INSERT INTO months (period, label, closed, is_active, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    clean_period,
                    clean_label,
                    i32::from(closed),
                    i32::from(make_active),
                    sort_order,
                    now
                ],
            )
            .map_err(|e| format!("Error creando mes {clean_period}: {e}"))?;
        let id = self.conn.last_insert_rowid();
        self.sync_snapshot_row(clean_period, clean_label, closed, sort_order)?;
        Ok(id)
    }

    pub fn create_empty_month(
        &self,
        period: &str,
        label: &str,
        activate: bool,
    ) -> Result<i64, String> {
        let clean_period = period.trim();
        if clean_period.len() < 7 || !clean_period.contains('-') {
            return Err("El período debe tener formato YYYY-MM (ejemplo: 2026-03).".to_string());
        }
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM months WHERE period = ?1",
                params![clean_period],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error comprobando mes {clean_period}: {e}"))?;
        if exists > 0 {
            return Err(format!(
                "El mes {clean_period} ya existe en la base de datos."
            ));
        }
        let id = self.ensure_month_row(clean_period, label, false, 10, !activate)?;
        if activate {
            self.set_active_month(clean_period)?;
        }
        Ok(id)
    }

    pub fn clone_month(
        &self,
        src_period: &str,
        dst_period: &str,
        dst_label: &str,
        keep_salaries: bool,
        activate: bool,
    ) -> Result<i64, String> {
        let clean_dst = dst_period.trim();
        if clean_dst.len() < 7 || !clean_dst.contains('-') {
            return Err("El período destino debe tener formato YYYY-MM.".to_string());
        }
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM months WHERE period = ?1",
                params![clean_dst],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error comprobando mes destino {clean_dst}: {e}"))?;
        if exists > 0 {
            return Err(format!(
                "El mes destino {clean_dst} ya existe; elige otro período o vacíalo primero."
            ));
        }

        let mut workers = self.load_workers_for_period(src_period)?;
        let yr = period_year(clean_dst);
        for w in &mut workers {
            w.period = clean_dst.to_string();
            let (sex, age) = derive_ci_demographics(&w.ci, w.vacant, yr);
            w.sex = sex;
            w.age_bracket = age;
            if !keep_salaries {
                w.basic_cents = 0;
                w.seniority_cents = 0;
                w.special_conditions_cents = 0;
                w.sium_cents = 0;
                w.maestria_cents = 0;
                w.teaching_cat_cents = 0;
                w.as_doc_cents = 0;
                w.hospitalized_patients_cents = 0;
                w.c_espc_cents = 0;
                w.g_elec_cents = 0;
                w.ptes_hosp_cents = 0;
                w.guayabo_cents = 0;
                w.reported_total_cents = None;
                w.extra_cents = HashMap::new();
            }
        }

        let id = self.ensure_month_row(clean_dst, dst_label, false, 10, !activate)?;
        self.save_workers_for_period(clean_dst, &workers)?;
        if activate {
            self.set_active_month(clean_dst)?;
        }
        Ok(id)
    }

    pub fn set_active_month(&self, period: &str) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción cambio de mes activo: {e}"))?;
        let exists: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM months WHERE period = ?1",
                params![period],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error buscando mes {period}: {e}"))?;
        if exists == 0 {
            return Err(format!("No existe el mes {period}."));
        }
        tx.execute("UPDATE months SET is_active = 0", [])
            .map_err(|e| format!("Error reiniciando mes activo: {e}"))?;
        tx.execute(
            "UPDATE months SET is_active = 1 WHERE period = ?1",
            params![period],
        )
        .map_err(|e| format!("Error activando mes {period}: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Error confirmando mes activo: {e}"))
    }

    pub fn set_month_closed(&self, period: &str, closed: bool) -> Result<(), String> {
        let updated = self
            .conn
            .execute(
                "UPDATE months SET closed = ?1 WHERE period = ?2",
                params![i32::from(closed), period],
            )
            .map_err(|e| format!("Error cambiando estado de mes {period}: {e}"))?;
        if updated == 0 {
            return Err(format!("No existe el mes {period}."));
        }
        self.conn
            .execute(
                "UPDATE months_snapshots SET closed = ?1 WHERE code = ?2",
                params![i32::from(closed), period],
            )
            .map_err(|e| format!("Error sincronizando snapshot de {period}: {e}"))?;
        Ok(())
    }

    pub fn empty_month_verified(&self, period: &str) -> Result<usize, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error iniciando transacción al vaciar {period}: {e}"))?;
        let month_id: i64 = tx
            .query_row(
                "SELECT id FROM months WHERE period = ?1",
                params![period],
                |r| r.get(0),
            )
            .map_err(|_| format!("El mes {period} no existe."))?;
        tx.execute(
            "DELETE FROM worker_extra_values WHERE month_id = ?1 OR period = ?2",
            params![month_id, period],
        )
        .map_err(|e| format!("Error vaciando columnas extra de {period}: {e}"))?;
        let removed = tx
            .execute(
                "DELETE FROM plantilla_registros WHERE month_id = ?1 OR period = ?2",
                params![month_id, period],
            )
            .map_err(|e| format!("Error vaciando plantilla de {period}: {e}"))?;
        tx.execute(
            "DELETE FROM audit_items WHERE month_id = ?1 OR period = ?2",
            params![month_id, period],
        )
        .map_err(|e| format!("Error vaciando auditoría de {period}: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Error confirmando vaciado del mes {period}: {e}"))?;
        Ok(removed)
    }

    pub fn delete_month_verified(&self, period: &str) -> Result<Option<String>, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error iniciando eliminación del mes {period}: {e}"))?;
        let was_active: i32 = tx
            .query_row(
                "SELECT is_active FROM months WHERE period = ?1",
                params![period],
                |r| r.get(0),
            )
            .map_err(|_| format!("No existe el mes {period}."))?;

        tx.execute(
            "DELETE FROM worker_extra_values WHERE period = ?1",
            params![period],
        )
        .map_err(|e| format!("Error eliminando extras de {period}: {e}"))?;
        tx.execute(
            "DELETE FROM plantilla_registros WHERE period = ?1",
            params![period],
        )
        .map_err(|e| format!("Error eliminando plantilla de {period}: {e}"))?;
        tx.execute("DELETE FROM audit_items WHERE period = ?1", params![period])
            .map_err(|e| format!("Error eliminando auditoría de {period}: {e}"))?;
        tx.execute(
            "DELETE FROM months_snapshots WHERE code = ?1",
            params![period],
        )
        .map_err(|e| format!("Error eliminando snapshot de {period}: {e}"))?;
        tx.execute("DELETE FROM months WHERE period = ?1", params![period])
            .map_err(|e| format!("Error eliminando mes {period}: {e}"))?;

        let mut next_active: Option<String> = None;
        if was_active != 0 {
            next_active = tx
                .query_row(
                    "SELECT period FROM months ORDER BY period DESC, id DESC LIMIT 1",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| format!("Error eligiendo nuevo mes activo: {e}"))?;
            if let Some(ref np) = next_active {
                tx.execute(
                    "UPDATE months SET is_active = 1 WHERE period = ?1",
                    params![np],
                )
                .map_err(|e| format!("Error activando mes siguiente {np}: {e}"))?;
            }
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando eliminación de {period}: {e}"))?;
        Ok(next_active)
    }

    pub fn reset_entire_database_verified(&self) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error iniciando restablecimiento total: {e}"))?;
        tx.execute_batch(
            "
            DELETE FROM worker_extra_values;
            DELETE FROM plantilla_registros;
            DELETE FROM audit_items;
            DELETE FROM months_snapshots;
            DELETE FROM months;
            DELETE FROM import_profiles;
            DELETE FROM activity_log;
            DELETE FROM users_accounts;
            DELETE FROM app_kv;
            ",
        )
        .map_err(|e| format!("Error limpiando tablas durante restablecimiento: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Error confirmando limpieza total de la base: {e}"))?;
        self.seed_structure_only()
    }

    pub(crate) fn sync_snapshot_row(
        &self,
        code: &str,
        label: &str,
        closed: bool,
        sort_order: i32,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO months_snapshots (code, label, closed, sort_order)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(code) DO UPDATE SET
                   label = excluded.label,
                   closed = excluded.closed,
                   sort_order = excluded.sort_order",
                params![code, label, i32::from(closed), sort_order],
            )
            .map_err(|e| format!("Error sincronizando snapshot {code}: {e}"))?;
        Ok(())
    }
}
