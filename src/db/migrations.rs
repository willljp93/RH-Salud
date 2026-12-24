use rusqlite::params;

use crate::core::{default_catalog_entries, hash_secret, is_argon2_hash};
use crate::db::Database;

impl Database {
    pub(crate) fn table_has_column(&self, table: &str, column: &str) -> bool {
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

    pub(crate) fn ensure_column(&self, table: &str, column: &str, ddl: &str) -> Result<(), String> {
        if !self.table_has_column(table, column) {
            let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {ddl}");
            self.conn
                .execute(&sql, [])
                .map_err(|e| format!("Error migrando {table}.{column}: {e}"))?;
        }
        Ok(())
    }

    pub fn seed_default_catalogs_if_empty(&self) -> Result<(), String> {
        for entry in default_catalog_entries() {
            let tbl = entry.kind.table_name();
            let sql = format!(
                "INSERT OR IGNORE INTO {tbl}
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
                .map_err(|e| format!("Error sembrando catálogo {}: {e}", entry.kind.label()))?;
        }
        Ok(())
    }

    pub(crate) fn init_schema(&self) -> Result<(), String> {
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
                CREATE TABLE IF NOT EXISTS months (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    period TEXT NOT NULL UNIQUE,
                    label TEXT NOT NULL,
                    closed INTEGER NOT NULL DEFAULT 0,
                    is_active INTEGER NOT NULL DEFAULT 0,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS import_profiles (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    mapping_json TEXT NOT NULL,
                    created_at TEXT NOT NULL DEFAULT ''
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
                    month_id INTEGER REFERENCES months(id) ON DELETE CASCADE,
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
                    month_id INTEGER REFERENCES months(id) ON DELETE CASCADE,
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
                    password_demo TEXT NOT NULL DEFAULT '',
                    password_hash TEXT NOT NULL DEFAULT '',
                    recovery_hash TEXT NOT NULL DEFAULT '',
                    must_change_password INTEGER NOT NULL DEFAULT 0,
                    role TEXT NOT NULL,
                    can_export INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE IF NOT EXISTS audit_items (
                    id INTEGER NOT NULL,
                    month_id INTEGER REFERENCES months(id) ON DELETE CASCADE,
                    period TEXT NOT NULL DEFAULT '',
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
                    ignore_reason TEXT NOT NULL DEFAULT '',
                    PRIMARY KEY (id)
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

    pub(crate) fn migrate_if_needed(&self) -> Result<(), String> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| format!("Error consultando PRAGMA user_version: {e}"))?;

        if version >= 3 {
            return Ok(());
        }

        if version >= 1 && self.db_path.exists() {
            self.backup_database_verified("pre_v3")?;
        }

        if version < 2 {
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

            self.ensure_column("plantilla_registros", "estamento_id", "INTEGER")?;
            self.ensure_column("plantilla_registros", "category_id", "INTEGER")?;
            self.ensure_column("plantilla_registros", "vinculo_id", "INTEGER")?;
            self.ensure_column("plantilla_registros", "cargo_id", "INTEGER")?;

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

            self.seed_default_catalogs_if_empty()?;

            self.conn
                .execute_batch(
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
                    ",
                )
                .map_err(|e| format!("Error completando migración v2: {e}"))?;
        }

        // Migración a v3: meses reales con month_id en cascada + hashes Argon2id.
        self.migrate_to_v3()?;
        Ok(())
    }

    fn migrate_to_v3(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                CREATE TABLE IF NOT EXISTS months (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    period TEXT NOT NULL UNIQUE,
                    label TEXT NOT NULL,
                    closed INTEGER NOT NULL DEFAULT 0,
                    is_active INTEGER NOT NULL DEFAULT 0,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS import_profiles (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    mapping_json TEXT NOT NULL,
                    created_at TEXT NOT NULL DEFAULT ''
                );
                ",
            )
            .map_err(|e| format!("Error creando tablas v3: {e}"))?;

        self.ensure_column(
            "users_accounts",
            "password_hash",
            "TEXT NOT NULL DEFAULT ''",
        )?;
        self.ensure_column(
            "users_accounts",
            "recovery_hash",
            "TEXT NOT NULL DEFAULT ''",
        )?;
        self.ensure_column(
            "users_accounts",
            "must_change_password",
            "INTEGER NOT NULL DEFAULT 0",
        )?;

        // Migra contraseñas heredadas en texto plano a Argon2id y exige cambio en primer acceso.
        {
            let mut stmt = self
                .conn
                .prepare("SELECT username, password_demo, password_hash FROM users_accounts")
                .map_err(|e| format!("Error consultando usuarios heredados: {e}"))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| format!("Error leyendo usuarios heredados: {e}"))?;
            let mut pending = Vec::new();
            for r in rows {
                let row = r.map_err(|e| format!("Error fila usuario heredado: {e}"))?;
                pending.push(row);
            }
            drop(stmt);

            for (username, legacy_pw, existing_hash) in pending {
                if !is_argon2_hash(&existing_hash) && !legacy_pw.trim().is_empty() {
                    let hashed = hash_secret(&legacy_pw)?;
                    self.conn
                        .execute(
                            "UPDATE users_accounts
                                SET password_hash = ?1,
                                    password_demo = '',
                                    must_change_password = 1
                              WHERE username = ?2",
                            params![hashed, username],
                        )
                        .map_err(|e| {
                            format!("Error migrando contraseña de {username} a Argon2id: {e}")
                        })?;
                }
            }
        }

        // Poblar tabla months desde months_snapshots y periodos sueltos existentes.
        self.conn
            .execute_batch(
                "
                INSERT OR IGNORE INTO months (period, label, closed, is_active, sort_order, created_at)
                SELECT code, label, closed, 0, sort_order, ''
                  FROM months_snapshots;

                INSERT OR IGNORE INTO months (period, label, closed, is_active, sort_order, created_at)
                SELECT DISTINCT period, period, 0, 0, 99, ''
                  FROM plantilla_registros
                 WHERE period != '';
                ",
            )
            .map_err(|e| format!("Error rellenando months v3: {e}"))?;

        let active_cnt: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM months WHERE is_active = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error verificando mes activo: {e}"))?;
        if active_cnt == 0 {
            self.conn
                .execute(
                    "UPDATE months
                        SET is_active = 1
                      WHERE id = (
                          SELECT id FROM months ORDER BY closed ASC, period DESC, id DESC LIMIT 1
                      )",
                    [],
                    |_| Ok(()),
                )
                .ok();
            // Nota: usar execute directamente para no ignorar errores SQLite.
            self.conn
                .execute(
                    "UPDATE months
                        SET is_active = 1
                      WHERE id = (
                          SELECT id FROM months ORDER BY closed ASC, period DESC, id DESC LIMIT 1
                      )",
                    [],
                )
                .map_err(|e| format!("Error asignando mes activo por defecto: {e}"))?;
        }

        self.ensure_column(
            "plantilla_registros",
            "month_id",
            "INTEGER REFERENCES months(id) ON DELETE CASCADE",
        )?;
        self.ensure_column(
            "worker_extra_values",
            "month_id",
            "INTEGER REFERENCES months(id) ON DELETE CASCADE",
        )?;
        self.ensure_column(
            "audit_items",
            "month_id",
            "INTEGER REFERENCES months(id) ON DELETE CASCADE",
        )?;
        self.ensure_column("audit_items", "period", "TEXT NOT NULL DEFAULT ''")?;

        // Reconstruir tablas operativas si contienen registros antiguos sin month_id válido.
        let needs_rebuild: i64 = self
            .conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM plantilla_registros WHERE month_id IS NULL)
                      + (SELECT COUNT(*) FROM worker_extra_values WHERE month_id IS NULL)
                      + (SELECT COUNT(*) FROM audit_items WHERE month_id IS NULL)",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error verificando month_id v3: {e}"))?;

        if needs_rebuild > 0 {
            self.conn
                .execute_batch(
                    "
                    UPDATE plantilla_registros
                       SET month_id = (SELECT id FROM months m WHERE m.period = plantilla_registros.period)
                     WHERE month_id IS NULL;

                    UPDATE worker_extra_values
                       SET month_id = (SELECT id FROM months m WHERE m.period = worker_extra_values.period)
                     WHERE month_id IS NULL;

                    UPDATE audit_items
                       SET month_id = COALESCE(
                               (SELECT id FROM months m WHERE m.period = audit_items.period),
                               (SELECT id FROM months WHERE is_active = 1 LIMIT 1)
                           ),
                           period = COALESCE(
                               NULLIF(period, ''),
                               (SELECT period FROM months WHERE is_active = 1 LIMIT 1),
                               ''
                           )
                     WHERE month_id IS NULL;

                    DELETE FROM audit_items WHERE month_id IS NULL;
                    DELETE FROM plantilla_registros WHERE month_id IS NULL;
                    DELETE FROM worker_extra_values WHERE month_id IS NULL;
                    ",
                )
                .map_err(|e| format!("Error enlazando month_id en registros existentes: {e}"))?;
        }

        // Asegurar índice compuesto de integridad por month_id.
        self.conn
            .execute_batch(
                "
                CREATE INDEX IF NOT EXISTS idx_plantilla_month ON plantilla_registros (month_id, plaza);
                CREATE INDEX IF NOT EXISTS idx_extras_month ON worker_extra_values (month_id, plaza);
                CREATE INDEX IF NOT EXISTS idx_audit_month ON audit_items (month_id, id);
                PRAGMA user_version = 3;
                ",
            )
            .map_err(|e| format!("Error actualizando PRAGMA user_version = 3: {e}"))?;

        Ok(())
    }
}
