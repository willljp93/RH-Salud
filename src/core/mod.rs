//! Núcleo puro de RH Salud: sin interfaz, sin red y sin datos reales.
//!
//! Reglas que este módulo protege:
//! - El dinero se maneja en centavos enteros, nunca en flotantes.
//! - El carnet de identidad (CI) se guarda como texto, nunca como número.
//! - Las reglas de auditoría devuelven hallazgos explicables y corregibles.

pub mod audit;
pub mod auth;
pub mod export;
pub mod formula;
pub mod import;
pub mod locale;
pub mod model;
pub mod prefs;
pub mod schema;

#[cfg(test)]
pub mod test_fixtures;
#[cfg(test)]
mod tests;

pub const ESTAMENTOS: [&str; 10] = [
    "Cuadros",
    "Médicos",
    "Estomatólogos",
    "Enfermería Superior",
    "Enfermería Técnica",
    "Tecnólogos",
    "Técnicos",
    "Operarios",
    "Servicios",
    "Administrativos",
];

pub const CATEGORIES: [&str; 5] = ["A", "C", "T", "O", "S"];

pub use audit::{
    apply_audit_fix, audit_error_mapping, audit_kind_label, build_errors_export_csv,
    build_errors_export_tsv, duplicate_ci_findings, rebuild_audit_items,
    rebuild_audit_items_with_errors, undo_audit_change, AuditFinding, AuditFixKind, AuditItem,
    MoneyCellError, Severity,
};
pub use auth::{
    authenticate, can_access_page, can_user_edit_workers, can_user_export, generate_recovery_code,
    hash_secret, is_argon2_hash, normalize_recovery_code, verify_recovery_for_user, verify_secret,
    Role, UserAccount,
};
pub use export::{
    build_clean_template_csv, build_clean_template_tsv, build_export_csv_with_schema,
    build_export_tsv_with_schema, export_errors_to_path, export_errors_xlsx, export_months_to_path,
    export_months_with_schema_to_path, export_months_xlsx_with_schema, export_template_to_path,
    export_template_xlsx, is_xlsx_path,
};
pub use formula::{eval_safe_formula, extract_formula_refs, validate_formula_no_cycles};
pub use import::{
    infer_period_from_sheet_name, inspect_import_file, inspect_import_file_with_options,
    match_headers_to_fixed_schema, pick_import_file_dialog, save_export_file_dialog,
    ImportFileSummary, SheetPreviewInfo,
};
pub use locale::{
    ci_shape_ok, current_year, derive_ci_demographics, detect_windows_locale, format_cents,
    format_clock_hm, format_current_timestamp, format_file_size, parse_cents,
    parse_cents_with_locale, parse_money_cell_strict, period_year, plural_es, LocaleNumberFormat,
};
pub use model::{
    age_sex_distribution, compare_snapshots, compute_dashboard_stats_with_schema,
    compute_widget_kpi, compute_widget_series, default_dashboard_widgets, demo_scales,
    estamento_distribution, group_bucket_for, harmonize_accent_rgb, normalize_roman_group,
    parse_reg_accent_color, read_system_accent_rgb, recalculate_workers_from_scales,
    roman_group_rank, salary_group_distribution, sort_activity, sort_audit, sort_catalog,
    sort_comparison, sort_scales, sort_schema, sort_users, sort_workers, suggest_next_plaza,
    summarize_worker_groups, AccentPreset, ActivityEntry, CargoDisplayMode, ColAlign,
    ComparisonRow, DashboardStats, DashboardWidget, DensityMode, EstamentoBucket, GroupByField,
    ImportProfile, MonthMeta, MonthSnapshot, MovementRow, NavPage, PlantillaFilter,
    PlantillaGroupSummary, SalaryGroupBucket, ScaleRow, SortColumn, TextScale, ThemeMode,
    WorkerRecord,
};
pub use prefs::{
    app_data_dir, load_preferences_checked, preferences_path, save_preferences, Preferences,
    DEFAULT_ACTIVITY_ALIGN, DEFAULT_ACTIVITY_WIDTHS, DEFAULT_AUDIT_ALIGN, DEFAULT_AUDIT_WIDTHS,
    DEFAULT_CATALOG_ALIGN, DEFAULT_CATALOG_WIDTHS, DEFAULT_COMP_ALIGN, DEFAULT_COMP_WIDTHS,
    DEFAULT_MAPPING_ALIGN, DEFAULT_MAPPING_WIDTHS, DEFAULT_NOMINA_ALIGN, DEFAULT_NOMINA_WIDTHS,
    DEFAULT_SCALE_ALIGN, DEFAULT_SCALE_WIDTHS, DEFAULT_SCHEMA_ALIGN, DEFAULT_SCHEMA_WIDTHS,
    DEFAULT_USERS_ALIGN, DEFAULT_USERS_WIDTHS,
};
pub use schema::{
    default_catalog_entries, default_schema_columns, human_col_label, human_group_label,
    human_metric_label, make_col, CatalogEntry, CatalogKind, FixedSchemaField, SchemaColumnDef,
    SchemaDataType, FIXED_EXCEL_COLUMNS,
};
