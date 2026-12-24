use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::core::{
    app_data_dir, default_catalog_entries, default_dashboard_widgets, default_schema_columns,
    demo_audit_items, demo_scales, demo_users, demo_workers, ActivityEntry, AuditFixKind,
    AuditItem, CatalogEntry, CatalogKind, DashboardWidget, MonthSnapshot, Preferences, Role,
    ScaleRow, SchemaColumnDef, SchemaDataType, Severity, UserAccount, WorkerRecord, ACTIVE_MONTH,
    ACTIVE_PERIOD,
};

pub fn database_path() -> PathBuf {
    app_data_dir().join("rh_salud.db")
}

pub struct Database {
    conn: Connection,
    db_path: PathBuf,
}

impl Database {
    pub fn open_default() -> Result<Self, String> {
        let path = database_path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
        }
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> Result<Self, String> {
        let conn =
            Connection::open(path).map_err(|e| format!("No se pudo abrir la base SQLite: {e}"))?;
        let db = Self {
            conn,
            db_path: path.to_path_buf(),
        };
        db.init_schema()?;
        db.migrate_if_needed()?;
        Ok(db)
    }

    pub fn backup_database(&self, tag: &str) -> Result<PathBuf, String> {
        if !self.db_path.exists() {
            return Ok(self.db_path.clone());
        }
        let meta = fs::metadata(&self.db_path).map_err(|e| format!("Error leyendo BD: {e}"))?;
        if meta.len() == 0 {
            return Ok(self.db_path.clone());
        }
        let dir = self.db_path.parent().unwrap_or_else(|| Path::new("."));
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let backup_name = format!("rh_salud_backup_{tag}_{ts}.db");
        let backup_path = dir.join(backup_name);
        fs::copy(&self.db_path, &backup_path)
            .map_err(|e| format!("No se pudo respaldar la base SQLite: {e}"))?;
        // Mantener solo los 5 respaldos más recientes con el mismo prefijo.
        let prefix = format!("rh_salud_backup_{tag}_");
        if let Ok(entries) = fs::read_dir(dir) {
            let mut matching: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".db"))
                })
                .collect();
            matching.sort();
            while matching.len() > 5 {
                if let Some(old) = matching.first().cloned() {
                    let _ = fs::remove_file(old);
                    matching.remove(0);
                }
            }
        }
        Ok(backup_path)
    }

    fn table_has_column(&self, table: &str, column: &str) -> bool {
        let sql = format!("PRAGMA table_info({table})");
        let Ok(mut stmt) = self.conn.prepare(&sql) else {
            return false;
        };
        let mut exists = false;
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
            exists = rows.filter_map(Result::ok).any(|name| name == column);
        }
        exists
    }

    fn ensure_column(&self, table: &str, column: &str, ddl: &str) -> Result<(), String> {
        if !self.table_has_column(table, column) {
            let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {ddl}");
            self.conn
                .execute(&sql, [])
                .map_err(|e| format!("Error migrando {table}.{column}: {e}"))?;
        }
        Ok(())
    }

    fn migrate_if_needed(&self) -> Result<(), String> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap_or(0);
        if version >= 2 {
            return Ok(());
        }
        if version == 1 {
            let _ = self.backup_database("pre_v2");
        }
        self.conn
            .execute_batch(
                "
                CREATE TABLE IF NOT EXISTS cat_estamentos (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    code TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL UNIQUE,
                    plaza_prefix TEXT NOT NULL DEFAULT 'AD',
                    match_aliases TEXT NOT NULL DEFAULT '',
                    default_estamento_id INTEGER,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1,
                    note TEXT NOT NULL DEFAULT '',
                    is_system INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_cat_estamentos_active
                    ON cat_estamentos (active, sort_order);

                CREATE TABLE IF NOT EXISTS cat_categorias (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    code TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL UNIQUE,
                    plaza_prefix TEXT NOT NULL DEFAULT '',
                    match_aliases TEXT NOT NULL DEFAULT '',
                    default_estamento_id INTEGER,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1,
                    note TEXT NOT NULL DEFAULT '',
                    is_system INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_cat_categorias_active
                    ON cat_categorias (active, sort_order);

                CREATE TABLE IF NOT EXISTS cat_vinculos (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    code TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL UNIQUE,
                    plaza_prefix TEXT NOT NULL DEFAULT '',
                    match_aliases TEXT NOT NULL DEFAULT '',
                    default_estamento_id INTEGER,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1,
                    note TEXT NOT NULL DEFAULT '',
                    is_system INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_cat_vinculos_active
                    ON cat_vinculos (active, sort_order);

                CREATE TABLE IF NOT EXISTS cat_cargos (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    code TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL UNIQUE,
                    plaza_prefix TEXT NOT NULL DEFAULT '',
                    match_aliases TEXT NOT NULL DEFAULT '',
                    default_estamento_id INTEGER,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1,
                    note TEXT NOT NULL DEFAULT '',
                    is_system INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_cat_cargos_active
                    ON cat_cargos (active, sort_order);
                ",
            )
            .map_err(|e| format!("Error creando catálogos SQLite v2: {e}"))?;

        // Columnas nuevas de catálogo (id + etiqueta histórica) en plantilla_registros.
        self.ensure_column("plantilla_registros", "estamento_id", "INTEGER")?;
        self.ensure_column("plantilla_registros", "category_id", "INTEGER")?;
        self.ensure_column("plantilla_registros", "vinculo_id", "INTEGER")?;
        self.ensure_column("plantilla_registros", "cargo_id", "INTEGER")?;

        // Metadatos extendidos en schema_columns.
        self.ensure_column("schema_columns", "required", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("schema_columns", "is_unique", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column(
            "schema_columns",
            "default_value",
            "TEXT NOT NULL DEFAULT ''",
        )?;
        self.ensure_column("schema_columns", "catalog_key", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("schema_columns", "formula_expr", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("schema_columns", "format_hint", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column(
            "schema_columns",
            "suggested_width",
            "INTEGER NOT NULL DEFAULT 120",
        )?;
        self.ensure_column(
            "schema_columns",
            "editable_role",
            "TEXT NOT NULL DEFAULT 'admin'",
        )?;
        self.ensure_column("schema_columns", "exportable", "INTEGER NOT NULL DEFAULT 1")?;
        self.ensure_column("schema_columns", "is_locked", "INTEGER NOT NULL DEFAULT 0")?;

        // Semilla idempotente de catálogos canónicos.
        for entry in default_catalog_entries() {
            let tbl = entry.kind.table_name();
            let sql = format!(
                "INSERT OR IGNORE INTO {tbl}
                 (code, name, plaza_prefix, match_aliases, default_estamento_id,
                  sort_order, active, note, is_system)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
            );
            let _ = self.conn.execute(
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
            );
        }

        // Backfill de etiquetas existentes sin sobrescribir la historia guardada.
        let _ = self.conn.execute_batch(
            "
            UPDATE schema_columns
               SET is_locked = 1
             WHERE col_key IN (
                 'nombre_apellidos', 'ci', 'estamento', 'categoria',
                 'grupo', 'salario_escala_cents', 'total_a_cobrar_cents'
             );
            UPDATE schema_columns SET catalog_key = 'estamento'
             WHERE col_key = 'estamento' AND catalog_key = '';
            UPDATE schema_columns SET catalog_key = 'categoria'
             WHERE col_key = 'categoria' AND catalog_key = '';
            UPDATE schema_columns SET catalog_key = 'vinculo'
             WHERE col_key = 'vinculo' AND catalog_key = '';
            UPDATE schema_columns SET catalog_key = 'cargo'
             WHERE col_key = 'cargo' AND catalog_key = '';

            UPDATE plantilla_registros
               SET estamento_id = (
                   SELECT id FROM cat_estamentos e WHERE e.name = plantilla_registros.estamento
               )
             WHERE estamento_id IS NULL;
            UPDATE plantilla_registros
               SET category_id = (
                   SELECT id FROM cat_categorias c
                    WHERE c.code = plantilla_registros.category
                       OR c.name = plantilla_registros.category
                    LIMIT 1
               )
             WHERE category_id IS NULL;
            UPDATE plantilla_registros
               SET vinculo_id = (
                   SELECT id FROM cat_vinculos v WHERE v.name = plantilla_registros.vinculo
               )
             WHERE vinculo_id IS NULL;
            UPDATE plantilla_registros
               SET cargo_id = (
                   SELECT id FROM cat_cargos g WHERE g.name = plantilla_registros.cargo
               )
             WHERE cargo_id IS NULL;

            PRAGMA user_version = 2;
            ",
        );
        Ok(())
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA foreign_keys = ON;
                CREATE TABLE IF NOT EXISTS months_snapshots (
                    code TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    closed INTEGER NOT NULL DEFAULT 0,
                    sort_order INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS schema_columns (
                    col_key TEXT PRIMARY KEY,
                    display_name TEXT NOT NULL,
                    data_type TEXT NOT NULL,
                    note TEXT NOT NULL DEFAULT '',
                    sort_order INTEGER NOT NULL,
                    visible INTEGER NOT NULL DEFAULT 1,
                    sum_in_total INTEGER NOT NULL DEFAULT 0,
                    excel_source TEXT NOT NULL DEFAULT '',
                    is_provisional INTEGER NOT NULL DEFAULT 0,
                    is_system INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS plantilla_registros (
                    period TEXT NOT NULL,
                    plaza TEXT NOT NULL,
                    full_name TEXT NOT NULL,
                    ci TEXT NOT NULL,
                    cargo TEXT NOT NULL,
                    estamento TEXT NOT NULL,
                    category TEXT NOT NULL,
                    salary_group TEXT NOT NULL,
                    vinculo TEXT NOT NULL DEFAULT 'Plantilla',
                    sex TEXT NOT NULL DEFAULT '—',
                    age_bracket TEXT NOT NULL DEFAULT '—',
                    basic_cents INTEGER NOT NULL DEFAULT 0,
                    seniority_years INTEGER NOT NULL DEFAULT 0,
                    seniority_cents INTEGER NOT NULL DEFAULT 0,
                    special_conditions_cents INTEGER NOT NULL DEFAULT 0,
                    sium_cents INTEGER NOT NULL DEFAULT 0,
                    maestria_cents INTEGER NOT NULL DEFAULT 0,
                    teaching_cat_cents INTEGER NOT NULL DEFAULT 0,
                    as_doc_cents INTEGER NOT NULL DEFAULT 0,
                    hospitalized_patients_cents INTEGER NOT NULL DEFAULT 0,
                    c_espc_cents INTEGER NOT NULL DEFAULT 0,
                    g_elec_cents INTEGER NOT NULL DEFAULT 0,
                    ptes_hosp_cents INTEGER NOT NULL DEFAULT 0,
                    guayabo_cents INTEGER NOT NULL DEFAULT 0,
                    reported_total_cents INTEGER,
                    vacant INTEGER NOT NULL DEFAULT 0,
                    in_mission INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (period, plaza)
                );
                CREATE TABLE IF NOT EXISTS worker_extra_values (
                    period TEXT NOT NULL,
                    plaza TEXT NOT NULL,
                    col_key TEXT NOT NULL,
                    value_text TEXT NOT NULL DEFAULT '',
                    value_cents INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (period, plaza, col_key)
                );
                CREATE TABLE IF NOT EXISTS dashboard_widgets (
                    id INTEGER PRIMARY KEY,
                    widget_kind TEXT NOT NULL,
                    title TEXT NOT NULL,
                    source_col TEXT NOT NULL,
                    group_by TEXT NOT NULL,
                    metric TEXT NOT NULL,
                    sort_order INTEGER NOT NULL,
                    visible INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE IF NOT EXISTS salary_scales (
                    grp TEXT PRIMARY KEY,
                    sort_order INTEGER NOT NULL,
                    base_cents INTEGER NOT NULL,
                    seniority_cents INTEGER NOT NULL,
                    night_cents INTEGER NOT NULL,
                    extra_cents INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS users_accounts (
                    username TEXT PRIMARY KEY,
                    display_name TEXT NOT NULL,
                    password_demo TEXT NOT NULL,
                    role TEXT NOT NULL,
                    can_export INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE IF NOT EXISTS audit_items (
                    id INTEGER PRIMARY KEY,
                    rule TEXT NOT NULL,
                    title TEXT NOT NULL,
                    severity TEXT NOT NULL,
                    plaza TEXT NOT NULL,
                    worker_name TEXT NOT NULL,
                    message TEXT NOT NULL,
                    actual_value TEXT NOT NULL,
                    suggested_value TEXT NOT NULL,
                    fix_label TEXT NOT NULL,
                    fix_kind TEXT NOT NULL,
                    resolved INTEGER NOT NULL DEFAULT 0,
                    ignored INTEGER NOT NULL DEFAULT 0,
                    ignore_reason TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS activity_log (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp TEXT NOT NULL,
                    actor TEXT NOT NULL,
                    action TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS app_kv (
                    k TEXT PRIMARY KEY,
                    v TEXT NOT NULL
                );
                ",
            )
            .map_err(|e| format!("Error inicializando esquema SQLite: {e}"))
    }

    pub fn seed_if_empty(&self, closed_snapshots: &[MonthSnapshot]) -> Result<(), String> {
        let schema_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM schema_columns", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo schema_columns: {e}"))?;
        if schema_cnt == 0 {
            self.save_schema_columns(&default_schema_columns())?;
        }

        let widget_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM dashboard_widgets", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo dashboard_widgets: {e}"))?;
        if widget_cnt == 0 {
            self.save_dashboard_widgets(&default_dashboard_widgets())?;
        }

        let users_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM users_accounts", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo users_accounts: {e}"))?;
        if users_cnt == 0 {
            self.save_users(&demo_users())?;
        }

        let scales_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM salary_scales", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo salary_scales: {e}"))?;
        if scales_cnt == 0 {
            self.save_scales(&demo_scales())?;
        }

        let months_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM months_snapshots", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo months_snapshots: {e}"))?;
        if months_cnt == 0 {
            let workers = demo_workers();
            for (idx, snap) in closed_snapshots.iter().enumerate() {
                self.upsert_month(snap.code, snap.label, snap.closed, idx as i32)?;
                self.save_workers_for_period(snap.code, &snap.workers)?;
            }
            self.upsert_month(ACTIVE_PERIOD, ACTIVE_MONTH, false, 10)?;
            self.save_workers_for_period(ACTIVE_PERIOD, &workers)?;
            self.save_audit(&demo_audit_items(&workers))?;
            self.append_activity(
                "08:00",
                "sistema",
                "Base SQLite embebida inicializada con datos ficticios.",
            )?;
        }
        Ok(())
    }

    pub fn upsert_month(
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
            .map_err(|e| format!("Error guardando mes {code}: {e}"))?;
        Ok(())
    }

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

    pub fn set_last_import_meta(&self, text: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_kv (k, v) VALUES ('last_import_meta', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![text],
            )
            .map_err(|e| format!("Error guardando origen de importación: {e}"))?;
        Ok(())
    }

    pub fn get_last_import_meta(&self) -> Option<String> {
        self.conn
            .query_row(
                "SELECT v FROM app_kv WHERE k = 'last_import_meta'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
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

    pub fn save_workers_for_period(
        &self,
        period: &str,
        workers: &[WorkerRecord],
    ) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción plantilla: {e}"))?;
        tx.execute(
            "DELETE FROM plantilla_registros WHERE period = ?1",
            params![period],
        )
        .map_err(|e| format!("Error limpiando mes {period}: {e}"))?;
        tx.execute(
            "DELETE FROM worker_extra_values WHERE period = ?1",
            params![period],
        )
        .map_err(|e| format!("Error limpiando extras {period}: {e}"))?;
        for w in workers {
            tx.execute(
                "INSERT INTO plantilla_registros (
                    period, plaza, full_name, ci, cargo, estamento, category,
                    salary_group, vinculo, sex, age_bracket, basic_cents,
                    seniority_years, seniority_cents, special_conditions_cents,
                    sium_cents, maestria_cents, teaching_cat_cents, as_doc_cents,
                    hospitalized_patients_cents, c_espc_cents, g_elec_cents,
                    ptes_hosp_cents, guayabo_cents, reported_total_cents,
                    vacant, in_mission,
                    estamento_id, category_id, vinculo_id, cargo_id
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27,
                    ?28, ?29, ?30, ?31
                 )",
                params![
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
                         (period, plaza, col_key, value_text, value_cents)
                         VALUES (?1, ?2, ?3, '', ?4)",
                        params![period, w.plaza, col_key, cents],
                    )
                    .map_err(|e| format!("Error guardando extra {col_key}: {e}"))?;
                }
            }
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando mes {period}: {e}"))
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
                    plaza: plaza.clone(),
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

    pub fn save_users(&self, users: &[UserAccount]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción usuarios: {e}"))?;
        tx.execute("DELETE FROM users_accounts", [])
            .map_err(|e| format!("Error limpiando usuarios: {e}"))?;
        for u in users {
            let role_code = match u.role {
                Role::Admin => "admin",
                Role::Reader => "reader",
            };
            tx.execute(
                "INSERT INTO users_accounts
                 (username, display_name, password_demo, role, can_export, active)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    u.username,
                    u.display_name,
                    u.password_demo,
                    role_code,
                    i32::from(u.can_export),
                    i32::from(u.active),
                ],
            )
            .map_err(|e| format!("Error guardando usuario: {e}"))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando usuarios: {e}"))
    }

    pub fn load_users(&self) -> Result<Vec<UserAccount>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT username, display_name, password_demo, role, can_export, active
                 FROM users_accounts ORDER BY rowid ASC",
            )
            .map_err(|e| format!("Error consultando usuarios: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let role_code: String = r.get(3)?;
                let role = if role_code == "admin" {
                    Role::Admin
                } else {
                    Role::Reader
                };
                Ok(UserAccount {
                    username: r.get(0)?,
                    display_name: r.get(1)?,
                    password_demo: r.get(2)?,
                    role,
                    can_export: r.get::<_, i32>(4)? != 0,
                    active: r.get::<_, i32>(5)? != 0,
                })
            })
            .map_err(|e| format!("Error leyendo usuarios: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila usuario: {e}"))?);
        }
        Ok(out)
    }

    pub fn save_audit(&self, items: &[AuditItem]) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("Error transacción auditoría: {e}"))?;
        tx.execute("DELETE FROM audit_items", [])
            .map_err(|e| format!("Error limpiando auditoría: {e}"))?;
        for a in items {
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
            };
            tx.execute(
                "INSERT INTO audit_items (
                    id, rule, title, severity, plaza, worker_name, message,
                    actual_value, suggested_value, fix_label, fix_kind,
                    resolved, ignored, ignore_reason
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    a.id as i64,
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
            .map_err(|e| format!("Error guardando auditoría: {e}"))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando auditoría: {e}"))
    }

    pub fn load_audit(&self) -> Result<Vec<AuditItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, rule, title, severity, plaza, worker_name, message,
                        actual_value, suggested_value, fix_label, fix_kind,
                        resolved, ignored, ignore_reason
                 FROM audit_items ORDER BY id ASC",
            )
            .map_err(|e| format!("Error consultando auditoría: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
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
            })
            .map_err(|e| format!("Error leyendo auditoría: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila auditoría: {e}"))?);
        }
        Ok(out)
    }

    pub fn append_activity(
        &self,
        timestamp: &str,
        actor: &str,
        action: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO activity_log (timestamp, actor, action) VALUES (?1, ?2, ?3)",
                params![timestamp, actor, action],
            )
            .map_err(|e| format!("Error registrando actividad: {e}"))?;
        Ok(())
    }

    pub fn load_activity(&self, limit: usize) -> Result<Vec<ActivityEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT timestamp, actor, action FROM activity_log
                 ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| format!("Error consultando actividad: {e}"))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(ActivityEntry {
                    timestamp: r.get(0)?,
                    actor: r.get(1)?,
                    action: r.get(2)?,
                })
            })
            .map_err(|e| format!("Error leyendo actividad: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila actividad: {e}"))?);
        }
        Ok(out)
    }

    pub fn save_prefs_kv(&self, prefs: &Preferences) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_kv (k, v) VALUES ('prefs_conf', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![prefs.to_conf()],
            )
            .map_err(|e| format!("Error guardando preferencias en SQLite: {e}"))?;
        Ok(())
    }

    pub fn load_prefs_kv(&self) -> Option<Preferences> {
        let conf: Option<String> = self
            .conn
            .query_row("SELECT v FROM app_kv WHERE k = 'prefs_conf'", [], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten();
        conf.map(|c| Preferences::from_conf(&c))
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_roundtrip_seeds_and_persists_schema_and_widgets() {
        let tmp = std::env::temp_dir().join("rh_salud_sqlite_test.db");
        let _ = fs::remove_file(&tmp);
        let db = Database::open_at(&tmp).expect("open sqlite");
        let workers = demo_workers();
        let closed = crate::core::build_closed_snapshots(&workers);
        db.seed_if_empty(&closed).expect("seed");
        assert!(db.load_schema_columns().expect("schema").len() >= 25);
        assert!(!db.load_dashboard_widgets().expect("widgets").is_empty());
        assert_eq!(
            db.load_workers_for_period(ACTIVE_PERIOD)
                .expect("workers")
                .len(),
            workers.len()
        );
        // Verificar migración v2 y catálogos sembrados.
        let est = db.load_catalog(CatalogKind::Estamento).expect("est");
        assert!(est.len() >= 10);
        let cat = db.load_catalog(CatalogKind::Categoria).expect("cat");
        assert!(cat.len() >= 5);
        let vin = db.load_catalog(CatalogKind::Vinculo).expect("vin");
        assert!(vin.len() >= 3);
        let custom = CatalogEntry {
            id: 0,
            kind: CatalogKind::Cargo,
            code: "CRG-TEST".to_string(),
            name: "Cargo Prueba Ficticio".to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: 99,
            active: true,
            note: "test".to_string(),
            is_system: false,
        };
        let new_id = db.upsert_catalog_entry(&custom).expect("insert cargo");
        assert!(new_id > 0);
        db.set_catalog_active(CatalogKind::Cargo, new_id, false)
            .expect("deactivate");
        assert_eq!(
            db.count_catalog_refs(CatalogKind::Cargo, new_id, &custom.name)
                .expect("refs"),
            0
        );
        db.delete_catalog_entry(CatalogKind::Cargo, new_id)
            .expect("delete");
        let bkp = db.backup_database("test").expect("backup");
        assert!(bkp.exists());
        let _ = fs::remove_file(&bkp);
        let _ = fs::remove_file(&tmp);
    }
}
