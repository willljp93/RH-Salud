use rusqlite::params;

use crate::core::{
    CatalogEntry, CatalogKind, DashboardWidget, ScaleRow, SchemaColumnDef, SchemaDataType,
};
use crate::db::Database;

impl Database {
    pub fn save_schema_columns(&self, cols: &[SchemaColumnDef]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción esquema: {e}"))?;
        tx.execute("DELETE FROM schema_columns", [])
            .map_err(|e| format!("Error limpiando esquema: {e}"))?;
        for col in cols {
            tx.execute(
                "INSERT INTO schema_columns
                 (col_key, display_name, data_type, note, sort_order,
                  visible, sum_in_total, excel_source, is_provisional, is_system,
                  required, is_unique, default_value, catalog_key, formula_expr,
                  format_hint, suggested_width, editable_role, exportable, is_locked)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                         ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    col.key,
                    col.display_name,
                    col.data_type.code(),
                    col.note,
                    col.sort_order,
                    i32::from(col.visible),
                    i32::from(col.sum_in_total),
                    col.excel_source,
                    i32::from(col.is_provisional),
                    i32::from(col.is_system),
                    i32::from(col.required),
                    i32::from(col.is_unique),
                    col.default_value,
                    col.catalog_key,
                    col.formula_expr,
                    col.format_hint,
                    col.suggested_width,
                    col.editable_role,
                    i32::from(col.exportable),
                    i32::from(col.is_locked),
                ],
            )
            .map_err(|e| format!("Error guardando columna {}: {e}", col.key))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando esquema: {e}"))
    }

    pub fn load_schema_columns(&self) -> Result<Vec<SchemaColumnDef>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT col_key, display_name, data_type, note, sort_order,
                        visible, sum_in_total, excel_source, is_provisional, is_system,
                        required, is_unique, default_value, catalog_key, formula_expr,
                        format_hint, suggested_width, editable_role, exportable, is_locked
                 FROM schema_columns
                 ORDER BY sort_order ASC, col_key ASC",
            )
            .map_err(|e| format!("Error consultando esquema: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let dt_code: String = r.get(2)?;
                Ok(SchemaColumnDef {
                    key: r.get(0)?,
                    display_name: r.get(1)?,
                    data_type: SchemaDataType::from_code(&dt_code),
                    note: r.get(3)?,
                    sort_order: r.get(4)?,
                    visible: r.get::<_, i32>(5)? != 0,
                    sum_in_total: r.get::<_, i32>(6)? != 0,
                    excel_source: r.get(7)?,
                    is_provisional: r.get::<_, i32>(8)? != 0,
                    is_system: r.get::<_, i32>(9)? != 0,
                    required: r.get::<_, i32>(10)? != 0,
                    is_unique: r.get::<_, i32>(11)? != 0,
                    default_value: r.get(12)?,
                    catalog_key: r.get(13)?,
                    formula_expr: r.get(14)?,
                    format_hint: r.get(15)?,
                    suggested_width: r.get(16)?,
                    editable_role: r.get(17)?,
                    exportable: r.get::<_, i32>(18)? != 0,
                    is_locked: r.get::<_, i32>(19)? != 0,
                })
            })
            .map_err(|e| format!("Error leyendo esquema: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila esquema: {e}"))?);
        }
        Ok(out)
    }

    pub fn load_catalog(&self, kind: CatalogKind) -> Result<Vec<CatalogEntry>, String> {
        let tbl = kind.table_name();
        let sql = format!(
            "SELECT id, code, name, plaza_prefix, match_aliases, default_estamento_id,
                    sort_order, active, note, is_system
             FROM {tbl}
             ORDER BY sort_order ASC, name ASC"
        );
        let mut stmt = self
            .conn
            .prepare(&sql)
            .map_err(|e| format!("Error consultando catálogo {}: {e}", kind.label()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CatalogEntry {
                    id: r.get(0)?,
                    kind,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    plaza_prefix: r.get(3)?,
                    match_aliases: r.get(4)?,
                    default_estamento_id: r.get(5)?,
                    sort_order: r.get(6)?,
                    active: r.get::<_, i32>(7)? != 0,
                    note: r.get(8)?,
                    is_system: r.get::<_, i32>(9)? != 0,
                })
            })
            .map_err(|e| format!("Error leyendo catálogo {}: {e}", kind.label()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila catálogo: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_catalog_entry(&self, entry: &CatalogEntry) -> Result<i64, String> {
        let tbl = entry.kind.table_name();
        if entry.id > 0 {
            let sql = format!(
                "UPDATE {tbl}
                    SET code = ?1, name = ?2, plaza_prefix = ?3, match_aliases = ?4,
                        default_estamento_id = ?5, sort_order = ?6, active = ?7, note = ?8
                  WHERE id = ?9"
            );
            self.conn
                .execute(
                    &sql,
                    params![
                        entry.code,
                        entry.name,
                        entry.plaza_prefix,
                        entry.match_aliases,
                        entry.default_estamento_id,
                        entry.sort_order,
                        i32::from(entry.active),
                        entry.note,
                        entry.id,
                    ],
                )
                .map_err(|e| format!("Error actualizando {}: {e}", entry.name))?;
            Ok(entry.id)
        } else {
            let sql = format!(
                "INSERT INTO {tbl}
                 (code, name, plaza_prefix, match_aliases, default_estamento_id,
                  sort_order, active, note, is_system)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
            );
            self.conn
                .execute(
                    &sql,
                    params![
                        entry.code,
                        entry.name,
                        entry.plaza_prefix,
                        entry.match_aliases,
                        entry.default_estamento_id,
                        entry.sort_order,
                        i32::from(entry.active),
                        entry.note,
                        i32::from(entry.is_system),
                    ],
                )
                .map_err(|e| format!("Error creando {}: {e}", entry.name))?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn set_catalog_active(
        &self,
        kind: CatalogKind,
        id: i64,
        active: bool,
    ) -> Result<(), String> {
        let tbl = kind.table_name();
        let sql = format!("UPDATE {tbl} SET active = ?1 WHERE id = ?2");
        self.conn
            .execute(&sql, params![i32::from(active), id])
            .map_err(|e| format!("Error actualizando estado en catálogo: {e}"))?;
        Ok(())
    }

    pub fn count_catalog_refs(
        &self,
        kind: CatalogKind,
        id: i64,
        name: &str,
    ) -> Result<usize, String> {
        let (id_col, text_col) = match kind {
            CatalogKind::Estamento => ("estamento_id", "estamento"),
            CatalogKind::Categoria => ("category_id", "category"),
            CatalogKind::Vinculo => ("vinculo_id", "vinculo"),
            CatalogKind::Cargo => ("cargo_id", "cargo"),
        };
        let sql = format!(
            "SELECT COUNT(*) FROM plantilla_registros
              WHERE {id_col} = ?1 OR {text_col} = ?2"
        );
        let cnt: i64 = self
            .conn
            .query_row(&sql, params![id, name], |r| r.get(0))
            .map_err(|e| format!("Error contando referencias: {e}"))?;
        Ok(cnt.max(0) as usize)
    }

    pub fn delete_catalog_entry(&self, kind: CatalogKind, id: i64) -> Result<(), String> {
        let tbl = kind.table_name();
        let sql = format!("DELETE FROM {tbl} WHERE id = ?1 AND is_system = 0");
        self.conn
            .execute(&sql, params![id])
            .map_err(|e| format!("Error eliminando opción de catálogo: {e}"))?;
        Ok(())
    }

    pub fn count_extra_values_for_column(&self, col_key: &str) -> Result<usize, String> {
        let cnt: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM worker_extra_values
                 WHERE col_key = ?1 AND (value_text != '' OR value_cents != 0)",
                params![col_key],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error contando valores de columna: {e}"))?;
        Ok(cnt.max(0) as usize)
    }

    pub fn delete_extra_values_for_column(&self, col_key: &str) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM worker_extra_values WHERE col_key = ?1",
                params![col_key],
            )
            .map_err(|e| format!("Error eliminando valores de columna: {e}"))?;
        Ok(())
    }

    pub fn save_dashboard_widgets(&self, widgets: &[DashboardWidget]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción widgets: {e}"))?;
        tx.execute("DELETE FROM dashboard_widgets", [])
            .map_err(|e| format!("Error limpiando widgets: {e}"))?;
        for w in widgets {
            tx.execute(
                "INSERT INTO dashboard_widgets
                 (id, widget_kind, title, source_col, group_by, metric, sort_order, visible)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    w.id as i64,
                    w.kind,
                    w.title,
                    w.source_col,
                    w.group_by,
                    w.metric,
                    w.sort_order,
                    i32::from(w.visible),
                ],
            )
            .map_err(|e| format!("Error guardando widget: {e}"))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando widgets: {e}"))
    }

    pub fn load_dashboard_widgets(&self) -> Result<Vec<DashboardWidget>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, widget_kind, title, source_col, group_by, metric, sort_order, visible
                 FROM dashboard_widgets
                 ORDER BY sort_order ASC, id ASC",
            )
            .map_err(|e| format!("Error consultando widgets: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DashboardWidget {
                    id: r.get::<_, i64>(0)?.max(1) as usize,
                    kind: r.get(1)?,
                    title: r.get(2)?,
                    source_col: r.get(3)?,
                    group_by: r.get(4)?,
                    metric: r.get(5)?,
                    sort_order: r.get(6)?,
                    visible: r.get::<_, i32>(7)? != 0,
                })
            })
            .map_err(|e| format!("Error leyendo widgets: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila widget: {e}"))?);
        }
        Ok(out)
    }

    pub fn save_scales(&self, scales: &[ScaleRow]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción escalas: {e}"))?;
        tx.execute("DELETE FROM salary_scales", [])
            .map_err(|e| format!("Error limpiando escalas: {e}"))?;
        for (idx, s) in scales.iter().enumerate() {
            tx.execute(
                "INSERT INTO salary_scales
                 (grp, sort_order, base_cents, seniority_cents, night_cents, extra_cents)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    s.group,
                    idx as i32,
                    s.base_cents,
                    s.seniority_cents,
                    s.night_cents,
                    s.extra_cents,
                ],
            )
            .map_err(|e| format!("Error guardando escala: {e}"))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando escalas: {e}"))
    }

    pub fn load_scales(&self) -> Result<Vec<ScaleRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT grp, base_cents, seniority_cents, night_cents, extra_cents
                 FROM salary_scales
                 ORDER BY sort_order ASC",
            )
            .map_err(|e| format!("Error consultando escalas: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ScaleRow {
                    group: r.get(0)?,
                    base_cents: r.get(1)?,
                    seniority_cents: r.get(2)?,
                    night_cents: r.get(3)?,
                    extra_cents: r.get(4)?,
                })
            })
            .map_err(|e| format!("Error leyendo escalas: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila escala: {e}"))?);
        }
        Ok(out)
    }
}
