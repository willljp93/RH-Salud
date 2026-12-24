use rusqlite::{params, OptionalExtension};

use crate::core::{ActivityEntry, Preferences, Role, UserAccount};
use crate::db::Database;

impl Database {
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
                 (username, display_name, password_demo, password_hash, recovery_hash,
                  must_change_password, role, can_export, active)
                 VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    u.username,
                    u.display_name,
                    u.password_hash,
                    u.recovery_hash,
                    i32::from(u.must_change_password),
                    role_code,
                    i32::from(u.can_export),
                    i32::from(u.active),
                ],
            )
            .map_err(|e| format!("Error guardando usuario {}: {e}", u.username))?;
        }
        tx.commit()
            .map_err(|e| format!("Error confirmando usuarios: {e}"))
    }

    pub fn load_users(&self) -> Result<Vec<UserAccount>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT username, display_name, password_hash, recovery_hash,
                        must_change_password, role, can_export, active
                 FROM users_accounts ORDER BY rowid ASC",
            )
            .map_err(|e| format!("Error consultando usuarios: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let role_code: String = r.get(5)?;
                let role = if role_code == "admin" {
                    Role::Admin
                } else {
                    Role::Reader
                };
                Ok(UserAccount {
                    username: r.get(0)?,
                    display_name: r.get(1)?,
                    password_hash: r.get(2)?,
                    recovery_hash: r.get(3)?,
                    must_change_password: r.get::<_, i32>(4)? != 0,
                    role,
                    can_export: r.get::<_, i32>(6)? != 0,
                    active: r.get::<_, i32>(7)? != 0,
                })
            })
            .map_err(|e| format!("Error leyendo usuarios: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila usuario: {e}"))?);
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

    pub fn load_prefs_kv(&self) -> Result<Option<Preferences>, String> {
        let conf: Option<String> = self
            .conn
            .query_row("SELECT v FROM app_kv WHERE k = 'prefs_conf'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| format!("Error leyendo preferencias en SQLite: {e}"))?;
        Ok(conf.map(|c| Preferences::from_conf(&c)))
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

    pub fn get_last_import_meta(&self) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT v FROM app_kv WHERE k = 'last_import_meta'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Error leyendo origen de importación: {e}"))
    }
}
