use std::collections::HashMap;

use rusqlite::params;

use crate::core::{format_current_timestamp, ImportProfile};
use crate::db::Database;

impl Database {
    pub fn load_import_profiles(&self) -> Result<Vec<ImportProfile>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, mapping_json, created_at
                   FROM import_profiles
               ORDER BY name ASC",
            )
            .map_err(|e| format!("Error consultando perfiles de importación: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let raw_json: String = r.get(2)?;
                let mapping = decode_mapping_lines(&raw_json);
                Ok(ImportProfile {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    mapping,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| format!("Error leyendo perfiles de importación: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Error fila de perfil: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_import_profile(
        &self,
        name: &str,
        mapping: &HashMap<String, String>,
    ) -> Result<i64, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Escribe un nombre para guardar el perfil de mapeo.".to_string());
        }
        let encoded = encode_mapping_lines(mapping);
        let now = format_current_timestamp();
        self.conn
            .execute(
                "INSERT INTO import_profiles (name, mapping_json, created_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET
                   mapping_json = excluded.mapping_json,
                   created_at = excluded.created_at",
                params![clean, encoded, now],
            )
            .map_err(|e| format!("Error guardando perfil de mapeo {clean}: {e}"))?;
        let id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM import_profiles WHERE name = ?1",
                params![clean],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error consultando id de perfil {clean}: {e}"))?;
        Ok(id)
    }

    pub fn delete_import_profile(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM import_profiles WHERE id = ?1", params![id])
            .map_err(|e| format!("Error eliminando perfil de mapeo: {e}"))?;
        Ok(())
    }
}

fn encode_mapping_lines(map: &HashMap<String, String>) -> String {
    let mut pairs: Vec<(&String, &String)> = map.iter().collect();
    pairs.sort_by(|a, b| a.0.cmp(b.0));
    pairs
        .into_iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                k.replace(['\n', '\r'], " "),
                v.replace(['\n', '\r'], " ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode_mapping_lines(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                out.insert(key.to_string(), val.to_string());
            }
        }
    }
    out
}
