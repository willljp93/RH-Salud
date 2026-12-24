use std::collections::HashSet;

use crate::core::{
    detect_windows_locale, load_preferences_checked, ActivityEntry, AuditItem, CatalogEntry,
    CatalogKind, ImportFileSummary, ImportProfile, LocaleNumberFormat, MonthMeta, NavPage,
    PlantillaFilter, Preferences, ScaleRow, SchemaColumnDef, SheetPreviewInfo, SortColumn,
    UserAccount, WorkerRecord,
};
use crate::db::Database;

pub struct AppState {
    pub db: Option<Database>,
    pub db_error: Option<String>,
    pub users: Vec<UserAccount>,
    pub current_user: Option<usize>,
    pub is_first_boot: bool,
    pub active_page: NavPage,

    // Períodos y Meses
    pub active_period: String,
    pub active_month_label: String,
    pub active_month_closed: bool,
    pub dashboard_period: String,
    pub months: Vec<MonthMeta>,

    // Datos del mes activo
    pub workers: Vec<WorkerRecord>,
    pub audit: Vec<AuditItem>,
    pub audit_filter: i32,
    pub audit_severity_filter: i32,
    pub audit_type_filter: String,

    // Comparativo (meses reales de SQLite)
    pub comp_base_period: String,
    pub comp_target_period: String,

    // Catálogos, escalas, esquemas y actividad
    pub scales: Vec<ScaleRow>,
    pub scale_search: String,
    pub schema_cols: Vec<SchemaColumnDef>,
    pub catalogs: Vec<CatalogEntry>,
    pub catalog_kind: i32,
    pub catalog_search: String,
    pub activity: Vec<ActivityEntry>,
    pub import_profiles: Vec<ImportProfile>,
    pub preferences: Preferences,
    pub locale: LocaleNumberFormat,

    // Filtros de Plantilla
    pub filter: PlantillaFilter,
    pub sort_col: SortColumn,
    pub sort_asc: bool,
    pub collapsed_groups: HashSet<String>,

    // Multi-selecciones (8 tablas)
    pub selected_plazas: HashSet<String>, // 0: Plantilla
    pub selected_comp: HashSet<i32>,      // 1: Comparativo
    pub selected_scales: HashSet<String>, // 2: Escalas
    pub selected_activity: HashSet<i32>,  // 3: Actividad
    pub selected_audit: HashSet<usize>,   // 4: Auditoría
    pub selected_users: HashSet<String>,  // 5: Usuarios
    pub selected_mapping: HashSet<i32>,   // 6: Mapeo
    pub selected_schema: HashSet<String>, // 7: Esquema
    pub selected_catalogs: HashSet<i64>,  // 8: Catálogos

    // Estados de modales
    pub editing_plaza: Option<String>,
    pub worker_modal_open: bool,
    pub worker_modal_readonly: bool,

    pub table_settings_open: bool,
    pub table_settings_target: i32,

    pub month_modal_open: bool,
    pub month_modal_clone: bool,
    pub month_modal_src: String,

    pub danger_modal_open: bool,
    pub danger_action_kind: String,
    pub danger_backup_path: String,

    pub recovery_modal_open: bool,
    pub recovery_code_display: String,

    pub reset_password_modal_open: bool,
    pub change_default_pass_modal_open: bool,

    pub user_modal_open: bool,
    pub editing_username: Option<String>,

    pub schema_modal_open: bool,
    pub editing_schema_key: Option<String>,

    pub catalog_modal_open: bool,
    pub editing_catalog_id: Option<i64>,

    pub scale_modal_open: bool,
    pub editing_scale_group: Option<String>,

    // Importación / Exportación
    pub import_summary: Option<ImportFileSummary>,
    pub import_sheets: Vec<SheetPreviewInfo>,
    pub last_export_path: String,
    pub last_template_path: String,
    pub last_errors_export_path: String,
    pub export_scope: i32,

    // Pestaña activa en Administración
    pub admin_tab: i32,
    pub last_verified_backup_path: String,
    pub last_verified_backup_time: String,
}

impl AppState {
    pub fn new() -> Self {
        let locale = detect_windows_locale();
        let preferences = load_preferences_checked().unwrap_or_default();

        let mut db_inst = None;
        let mut db_err = None;
        let mut users = Vec::new();
        let mut is_first_boot = false;
        let mut months = Vec::new();
        let mut active_period = "2026-02".to_string();
        let mut active_month_label = "Febrero 2026".to_string();
        let mut active_month_closed = false;
        let mut workers = Vec::new();
        let mut audit = Vec::new();
        let mut scales = Vec::new();
        let mut schema_cols = Vec::new();
        let mut catalogs = Vec::new();
        let mut activity = Vec::new();
        let mut import_profiles = Vec::new();

        match Database::open_default() {
            Ok(database) => {
                if let Err(e) = database.seed_structure_only() {
                    eprintln!("Aviso sembrando estructura inicial: {e}");
                }
                users = database.load_users().unwrap_or_default();
                if users.is_empty() {
                    is_first_boot = true;
                }

                months = database.list_months().unwrap_or_default();
                if let Some(active) = months.iter().find(|m| m.is_active).cloned() {
                    active_period = active.period.clone();
                    active_month_label = active.label.clone();
                    active_month_closed = active.closed;
                } else if let Some(first) = months.first().cloned() {
                    active_period = first.period.clone();
                    active_month_label = first.label.clone();
                    active_month_closed = first.closed;
                }

                workers = database
                    .load_workers_for_period(&active_period)
                    .unwrap_or_default();
                audit = database
                    .load_audit_for_period(&active_period)
                    .unwrap_or_default();
                scales = database.load_scales().unwrap_or_default();
                schema_cols = database.load_schema_columns().unwrap_or_default();
                catalogs = database
                    .load_catalog(CatalogKind::Estamento)
                    .unwrap_or_default();
                activity = database.load_activity(200).unwrap_or_default();
                import_profiles = database.load_import_profiles().unwrap_or_default();

                db_inst = Some(database);
            }
            Err(e) => {
                db_err = Some(e);
            }
        }

        let comp_base_period = if months.len() > 1 {
            months[1].period.clone()
        } else {
            active_period.clone()
        };
        let comp_target_period = active_period.clone();
        let dashboard_period = active_period.clone();

        Self {
            db: db_inst,
            db_error: db_err,
            users,
            current_user: None,
            is_first_boot,
            active_page: NavPage::Dashboard,
            active_period,
            active_month_label,
            active_month_closed,
            dashboard_period,
            months,
            workers,
            audit,
            audit_filter: 0,
            audit_severity_filter: 0,
            audit_type_filter: String::new(),
            comp_base_period,
            comp_target_period,
            scales,
            scale_search: String::new(),
            schema_cols,
            catalogs,
            catalog_kind: 0,
            catalog_search: String::new(),
            activity,
            import_profiles,
            preferences,
            locale,
            filter: PlantillaFilter::default(),
            sort_col: SortColumn::Plaza,
            sort_asc: true,
            collapsed_groups: HashSet::new(),
            selected_plazas: HashSet::new(),
            selected_comp: HashSet::new(),
            selected_scales: HashSet::new(),
            selected_activity: HashSet::new(),
            selected_audit: HashSet::new(),
            selected_users: HashSet::new(),
            selected_mapping: HashSet::new(),
            selected_schema: HashSet::new(),
            selected_catalogs: HashSet::new(),
            editing_plaza: None,
            worker_modal_open: false,
            worker_modal_readonly: false,
            table_settings_open: false,
            table_settings_target: 0,
            month_modal_open: false,
            month_modal_clone: false,
            month_modal_src: String::new(),
            danger_modal_open: false,
            danger_action_kind: "empty_month".to_string(),
            danger_backup_path: String::new(),
            recovery_modal_open: false,
            recovery_code_display: String::new(),
            reset_password_modal_open: false,
            change_default_pass_modal_open: false,
            user_modal_open: false,
            editing_username: None,
            schema_modal_open: false,
            editing_schema_key: None,
            catalog_modal_open: false,
            editing_catalog_id: None,
            scale_modal_open: false,
            editing_scale_group: None,
            import_summary: None,
            import_sheets: Vec::new(),
            last_export_path: String::new(),
            last_template_path: String::new(),
            last_errors_export_path: String::new(),
            export_scope: 0,
            admin_tab: 0,
            last_verified_backup_path: String::new(),
            last_verified_backup_time: String::new(),
        }
    }

    pub fn current_user_account(&self) -> Option<&UserAccount> {
        self.current_user.and_then(|idx| self.users.get(idx))
    }

    pub fn is_admin(&self) -> bool {
        self.current_user_account()
            .map(|u| u.role == crate::core::Role::Admin)
            .unwrap_or(false)
    }

    pub fn can_export(&self) -> bool {
        self.current_user_account()
            .map(|u| crate::core::can_user_export(u))
            .unwrap_or(false)
    }
}
