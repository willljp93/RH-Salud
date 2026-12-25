use std::collections::HashMap;
use std::fs;

use rusqlite::{params, Connection};

use crate::core::test_fixtures::{demo_audit_items, demo_workers, TEST_ACTIVE_PERIOD};
use crate::core::{authenticate, is_argon2_hash, CatalogEntry, CatalogKind, SheetPreviewInfo};
use crate::db::Database;

#[test]
fn structure_only_seed_leaves_business_data_empty_and_persists_catalogs() {
    let tmp = std::env::temp_dir().join("rh_salud_sqlite_v3_empty_test.db");
    let _ = fs::remove_file(&tmp);
    let db = Database::open_at(&tmp).expect("open sqlite");
    db.seed_structure_only().expect("seed structure");

    assert!(db.load_schema_columns().expect("schema").len() >= 25);
    assert!(!db.load_dashboard_widgets().expect("widgets").is_empty());
    assert!(db.load_users().expect("users").is_empty());
    assert!(db.list_months().expect("months").is_empty());

    let est = db.load_catalog(CatalogKind::Estamento).expect("est");
    assert!(est.len() >= 10);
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

    let bkp = db
        .backup_database_verified("test_v3")
        .expect("verified backup");
    assert!(bkp.quick_check_ok);
    assert!(bkp.path.exists());
    let _ = fs::remove_file(&bkp.path);
    let _ = fs::remove_file(&tmp);
}

#[test]
fn months_lifecycle_clone_empty_delete_and_full_reset() {
    let tmp = std::env::temp_dir().join("rh_salud_months_lifecycle_test.db");
    let _ = fs::remove_file(&tmp);
    let db = Database::open_at(&tmp).expect("open sqlite");
    db.seed_structure_only().expect("seed structure");

    // Crear mes vacío manual sin Excel y rellenar una plaza.
    db.create_empty_month(TEST_ACTIVE_PERIOD, "Febrero 2026", true)
        .expect("create empty month");
    let workers = demo_workers();
    db.save_workers_for_period(TEST_ACTIVE_PERIOD, &workers)
        .expect("save workers");
    db.save_audit_for_period(TEST_ACTIVE_PERIOD, &demo_audit_items(&workers))
        .expect("save audit");

    // Clonar a Marzo 2026 manteniendo salarios y activándolo.
    db.clone_month(TEST_ACTIVE_PERIOD, "2026-03", "Marzo 2026", true, true)
        .expect("clone month");
    let active = db.get_active_month().expect("active").expect("some");
    assert_eq!(active.period, "2026-03");
    assert_eq!(
        db.load_workers_for_period("2026-03").expect("cloned").len(),
        workers.len()
    );

    // Cerrar y reabrir mes.
    db.set_month_closed("2026-03", true).expect("close");
    assert!(db.get_active_month().expect("active").unwrap().closed);
    db.set_month_closed("2026-03", false).expect("reopen");
    assert!(!db.get_active_month().expect("active").unwrap().closed);

    // Vaciar mes.
    let emptied = db.empty_month_verified("2026-03").expect("empty");
    assert_eq!(emptied, workers.len());
    assert!(db
        .load_workers_for_period("2026-03")
        .expect("loaded")
        .is_empty());

    // Borrar mes activo activa el anterior disponible.
    let next = db.delete_month_verified("2026-03").expect("delete");
    assert_eq!(next.as_deref(), Some(TEST_ACTIVE_PERIOD));
    assert_eq!(db.list_months().expect("months").len(), 1);

    // Perfil de mapeo Excel editable.
    let mut map = HashMap::new();
    map.insert("nombre_apellidos".to_string(), "Colaborador".to_string());
    let pid = db
        .upsert_import_profile("Planilla Salud Base", &map)
        .expect("save profile");
    assert!(pid > 0);
    assert_eq!(db.load_import_profiles().expect("profiles").len(), 1);
    db.delete_import_profile(pid).expect("delete profile");

    // Restablecimiento completo de BD deja estructura limpia y sin meses/usuarios.
    db.reset_entire_database_verified().expect("reset db");
    assert!(db.list_months().expect("months").is_empty());
    assert!(db.load_users().expect("users").is_empty());
    assert!(db.load_schema_columns().expect("schema").len() >= 25);

    let _ = fs::remove_file(&tmp);
}

#[test]
fn atomic_multi_sheet_import_preserves_active_month() {
    let tmp = std::env::temp_dir().join("rh_salud_atomic_import_test.db");
    let _ = fs::remove_file(&tmp);
    let db = Database::open_at(&tmp).expect("open sqlite");
    db.seed_structure_only().expect("seed structure");

    db.create_empty_month("2026-02", "Febrero 2026", true)
        .expect("create active month");
    let workers = demo_workers();
    db.save_workers_for_period("2026-02", &workers)
        .expect("save feb");

    let mut jan_workers = workers.clone();
    for w in &mut jan_workers {
        w.period = "2026-01".to_string();
    }
    let mut mar_workers = workers;
    for w in &mut mar_workers {
        w.period = "2026-03".to_string();
    }

    let sheets = vec![
        SheetPreviewInfo {
            sheet_name: "Enero".to_string(),
            target_period: "2026-01".to_string(),
            target_label: "Enero 2026".to_string(),
            needs_year: false,
            selected: true,
            plazas_count: jan_workers.len(),
            covered_count: 44,
            vacant_count: 3,
            total_cents: 0,
            audit_diff_count: 0,
            workers: jan_workers,
            money_errors: Vec::new(),
            skipped_separators: 0,
            separator_summary: String::new(),
            detected_headers: Vec::new(),
        },
        SheetPreviewInfo {
            sheet_name: "Marzo".to_string(),
            target_period: "2026-03".to_string(),
            target_label: "Marzo 2026".to_string(),
            needs_year: false,
            selected: true,
            plazas_count: mar_workers.len(),
            covered_count: 44,
            vacant_count: 3,
            total_cents: 0,
            audit_diff_count: 0,
            workers: mar_workers,
            money_errors: Vec::new(),
            skipped_separators: 0,
            separator_summary: String::new(),
            detected_headers: Vec::new(),
        },
    ];
    let imported = db
        .import_sheets_atomic(&sheets, &[Vec::new(), Vec::new()])
        .expect("atomic import");
    assert_eq!(imported, vec!["2026-01", "2026-03"]);
    // La última hoja importada NO debe pisar el mes activo previo ("2026-02").
    assert_eq!(
        db.get_active_month().expect("active").unwrap().period,
        "2026-02"
    );

    let _ = fs::remove_file(&tmp);
}

#[test]
fn v1_legacy_plaintext_passwords_migrate_to_argon2id() {
    let tmp = std::env::temp_dir().join("rh_salud_legacy_v1_migration_test.db");
    let _ = fs::remove_file(&tmp);
    {
        let raw = Connection::open(&tmp).expect("create legacy v1 db");
        raw.execute_batch(
            "
            PRAGMA user_version = 1;
            CREATE TABLE months_snapshots (
                code TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                closed INTEGER NOT NULL DEFAULT 0,
                sort_order INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE users_accounts (
                username TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                password_demo TEXT NOT NULL,
                role TEXT NOT NULL,
                can_export INTEGER NOT NULL DEFAULT 0,
                active INTEGER NOT NULL DEFAULT 1
            );
            INSERT INTO users_accounts VALUES ('admin', 'Admin Legacy', 'ClaveLegacy1!', 'admin', 1, 1);
            ",
        )
        .expect("seed v1");
        raw.execute(
            "INSERT INTO months_snapshots VALUES ('2026-01', 'Enero 2026', 1, 1)",
            params![],
        )
        .expect("insert snapshot");
    }

    let db = Database::open_at(&tmp).expect("upgrade to v3");
    let users = db.load_users().expect("load migrated users");
    assert_eq!(users.len(), 1);
    assert!(is_argon2_hash(&users[0].password_hash));
    assert!(users[0].must_change_password);
    assert!(authenticate(&users, "admin", "ClaveLegacy1!").is_some());

    // Verificar limpieza del texto plano en SQLite.
    let plain_left: String = db
        .conn
        .query_row(
            "SELECT password_demo FROM users_accounts WHERE username = 'admin'",
            [],
            |r| r.get(0),
        )
        .expect("check cleaned");
    assert!(plain_left.is_empty());

    let _ = fs::remove_file(&tmp);
}
