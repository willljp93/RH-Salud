pub mod catalogs;
pub mod migrations;
pub mod months;
pub mod profiles;
pub mod users;
pub mod workers;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{backup::Backup, Connection};

use crate::core::{app_data_dir, default_dashboard_widgets, default_schema_columns, demo_scales};

pub fn database_path() -> PathBuf {
    app_data_dir().join("rh_salud.db")
}

#[derive(Debug, Clone)]
pub struct VerifiedBackup {
    pub path: PathBuf,
    pub quick_check_ok: bool,
    pub size_bytes: u64,
}

pub struct Database {
    pub(crate) conn: Connection,
    pub(crate) db_path: PathBuf,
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
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| format!("Error activando claves foráneas SQLite: {e}"))?;
        let db = Self {
            conn,
            db_path: path.to_path_buf(),
        };
        db.init_schema()?;
        db.migrate_if_needed()?;
        Ok(db)
    }

    /// Respalda la base de datos usando la API de respaldo en línea de SQLite y valida con `PRAGMA quick_check`.
    pub fn backup_database_verified(&self, tag: &str) -> Result<VerifiedBackup, String> {
        let dir = self.db_path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir)
            .map_err(|e| format!("No se pudo preparar la carpeta de respaldos: {e}"))?;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let safe_tag: String = tag
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let backup_name = format!("rh_salud_backup_{safe_tag}_{ts}.db");
        let backup_path = dir.join(backup_name);

        {
            let mut dst = Connection::open(&backup_path)
                .map_err(|e| format!("No se pudo crear el archivo de respaldo: {e}"))?;
            let backup = Backup::new(&self.conn, &mut dst)
                .map_err(|e| format!("No se pudo iniciar la API de respaldo SQLite: {e}"))?;
            backup
                .run_to_completion(100, Duration::from_millis(15), None)
                .map_err(|e| format!("Error copiando páginas SQLite al respaldo: {e}"))?;
        }

        let verify_conn = Connection::open(&backup_path)
            .map_err(|e| format!("No se pudo abrir el respaldo para verificación: {e}"))?;
        let quick_res: String = verify_conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|e| format!("Error ejecutando quick_check en el respaldo: {e}"))?;
        drop(verify_conn);

        let quick_check_ok = quick_res.eq_ignore_ascii_case("ok");
        if !quick_check_ok {
            fs::remove_file(&backup_path).map_err(|e| {
                format!("El respaldo falló quick_check ({quick_res}) y no pudo eliminarse: {e}")
            })?;
            return Err(format!(
                "El respaldo generado no pasó PRAGMA quick_check ({quick_res})."
            ));
        }

        let size_bytes = fs::metadata(&backup_path)
            .map_err(|e| format!("No se pudo inspeccionar el respaldo creado: {e}"))?
            .len();

        // Mantener los 5 respaldos más recientes con el mismo prefijo.
        let prefix = format!("rh_salud_backup_{safe_tag}_");
        let entries =
            fs::read_dir(dir).map_err(|e| format!("Error revisando respaldos previos: {e}"))?;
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
                fs::remove_file(&old).map_err(|e| {
                    format!("No se pudo rotar respaldo antiguo {}: {e}", old.display())
                })?;
                matching.remove(0);
            }
        }

        Ok(VerifiedBackup {
            path: backup_path,
            quick_check_ok,
            size_bytes,
        })
    }

    pub fn backup_database(&self, tag: &str) -> Result<PathBuf, String> {
        self.backup_database_verified(tag).map(|v| v.path)
    }

    /// Semilla puramente estructural (esquema, widgets, escalas, catálogos).
    /// Nunca crea trabajadores, meses ni cuentas de demostración.
    pub fn seed_structure_only(&self) -> Result<(), String> {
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

        let scales_cnt: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM salary_scales", [], |r| r.get(0))
            .map_err(|e| format!("Error leyendo salary_scales: {e}"))?;
        if scales_cnt == 0 {
            self.save_scales(&demo_scales())?;
        }

        self.seed_default_catalogs_if_empty()?;
        Ok(())
    }
}
