use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::state::AppState;
use crate::app::tables::*;
use crate::core::{
    age_sex_distribution, compare_snapshots, compute_dashboard_stats_with_schema, format_cents,
    MonthSnapshot,
};
use crate::AppWindow;

pub fn sync_all(app: &AppWindow, state: &AppState) {
    // 1. Estado de Autenticación y Perfil
    let logged_in = state.current_user.is_some();
    app.set_logged_in(logged_in);
    app.set_is_first_boot(state.is_first_boot);
    app.set_active_page(state.active_page as i32);

    if let Some(user) = state.current_user_account() {
        app.set_current_user_name(SharedString::from(&user.display_name));
        let role_label = match user.role {
            crate::core::Role::Admin => "Administrador",
            crate::core::Role::Editor => "Editor",
            crate::core::Role::Reader => "Solo lectura",
        };
        app.set_current_role_label(SharedString::from(role_label));
        app.set_is_admin(user.is_admin());
        app.set_can_export(user.can_export());
    } else {
        app.set_current_user_name(SharedString::default());
        app.set_current_role_label(SharedString::default());
        app.set_is_admin(false);
        app.set_can_export(false);
    }

    // 2. Mes Activo y Gestor de Meses
    app.set_active_period_code(SharedString::from(&state.active_period));
    app.set_active_month(SharedString::from(&state.active_month_label));
    app.set_active_month_closed(state.active_month_closed);
    app.set_dashboard_period(SharedString::from(&state.dashboard_period));

    let month_rows: Vec<crate::MonthItemRow> = state
        .months
        .iter()
        .map(|m| crate::MonthItemRow {
            id: m.id as i32,
            period: SharedString::from(&m.period),
            label: SharedString::from(&m.label),
            closed: m.closed,
            is_active: m.is_active,
            plazas_count: m.plazas_count as i32,
            covered_count: m.covered_count as i32,
        })
        .collect();
    app.set_months_list(ModelRc::new(VecModel::from(month_rows)));

    // 3. Dashboard analítico
    let stats =
        compute_dashboard_stats_with_schema(&state.workers, &state.audit, &state.schema_cols);
    app.set_kpi_plazas(SharedString::from(stats.total_plazas.to_string()));
    app.set_kpi_covered(SharedString::from(format!(
        "{} / {}",
        stats.covered_plazas, stats.vacant_plazas
    )));
    app.set_kpi_women(SharedString::from(format!("{:.1} %", stats.women_pct)));
    app.set_kpi_mission(SharedString::from(stats.mission_count.to_string()));
    app.set_kpi_links(SharedString::from(format!(
        "{} / {}",
        stats.plantilla_links, stats.contrato_links
    )));
    app.set_kpi_unique(SharedString::from(stats.unique_ci_count.to_string()));
    app.set_kpi_payroll(SharedString::from(format_cents(stats.total_payroll_cents)));
    app.set_kpi_alerts(SharedString::from(stats.active_errors_count.to_string()));
    app.set_active_error_count(stats.active_errors_count as i32);
    app.set_active_warning_count(stats.active_warnings_count as i32);
    app.set_resolved_audit_count(stats.resolved_count as i32);
    app.set_audit_error_badge(stats.active_errors_count as i32);

    let est_labels: Vec<SharedString> = stats
        .estamento_bars
        .iter()
        .map(|b| SharedString::from(&b.label))
        .collect();
    let est_covered: Vec<f32> = stats
        .estamento_bars
        .iter()
        .map(|b| b.covered as f32)
        .collect();
    let est_vacant: Vec<f32> = stats
        .estamento_bars
        .iter()
        .map(|b| b.vacant as f32)
        .collect();
    app.set_est_labels(ModelRc::new(VecModel::from(est_labels)));
    app.set_est_covered(ModelRc::new(VecModel::from(est_covered)));
    app.set_est_vacant(ModelRc::new(VecModel::from(est_vacant)));

    let group_labels: Vec<SharedString> = stats
        .group_bars
        .iter()
        .map(|b| SharedString::from(&b.label))
        .collect();
    let group_counts: Vec<f32> = stats.group_bars.iter().map(|b| b.ratio * 100.0).collect();
    app.set_group_labels(ModelRc::new(VecModel::from(group_labels)));
    app.set_group_counts(ModelRc::new(VecModel::from(group_counts)));

    let age_dist = age_sex_distribution(&state.workers, 2026);
    let age_labels: Vec<SharedString> = age_dist
        .iter()
        .map(|a| SharedString::from(&a.bracket))
        .collect();
    let age_women: Vec<f32> = age_dist.iter().map(|a| a.women as f32).collect();
    let age_men: Vec<f32> = age_dist.iter().map(|a| a.men as f32).collect();
    app.set_age_labels(ModelRc::new(VecModel::from(age_labels)));
    app.set_age_women(ModelRc::new(VecModel::from(age_women)));
    app.set_age_men(ModelRc::new(VecModel::from(age_men)));

    // 4. Plantilla / Nómina (Tabla propia potente)
    let plantilla_items = build_plantilla_items(state);
    let total_payroll: i64 = state
        .workers
        .iter()
        .filter(|w| state.filter.matches(w))
        .map(|w| w.calculated_total_cents)
        .sum();
    let filtered_count = state
        .workers
        .iter()
        .filter(|w| state.filter.matches(w))
        .count();
    app.set_filtered_workers_count(filtered_count as i32);
    app.set_filtered_total_sum(SharedString::from(format_cents(total_payroll)));
    app.set_selected_plazas_count(state.selected_plazas.len() as i32);
    app.set_nomina_group_by(state.preferences.nomina_group_by);
    app.set_cargo_display_mode(state.preferences.cargo_display_mode);
    app.set_plantilla_items(ModelRc::new(VecModel::from(plantilla_items)));

    // 5. Tablas Sencillas con Slint Kit KitDataTable
    // Tabla 1: Comparativo
    let snap_base = MonthSnapshot {
        period: state.comp_base_period.clone(),
        label: state.comp_base_period.clone(),
        closed: true,
        workers: state
            .db
            .as_ref()
            .and_then(|d| d.load_workers_for_period(&state.comp_base_period).ok())
            .unwrap_or_default(),
    };
    let snap_target = MonthSnapshot {
        period: state.comp_target_period.clone(),
        label: state.comp_target_period.clone(),
        closed: false,
        workers: state.workers.clone(),
    };
    let comp_rows = compare_snapshots(&snap_base, &snap_target);
    let (comp_cols, comp_dt_rows) = build_comparison_table(state, &comp_rows);
    app.set_comp_columns(ModelRc::new(VecModel::from(comp_cols)));
    app.set_comp_rows(ModelRc::new(VecModel::from(comp_dt_rows)));
    app.set_comp_selected_count(state.selected_comp.len() as i32);
    app.set_comp_base_period(SharedString::from(&state.comp_base_period));
    app.set_comp_target_period(SharedString::from(&state.comp_target_period));

    // Tabla 2: Escalas salariales
    let (scale_cols, scale_dt_rows) = build_scales_table(state);
    app.set_scale_columns(ModelRc::new(VecModel::from(scale_cols)));
    app.set_scale_rows(ModelRc::new(VecModel::from(scale_dt_rows)));
    app.set_scale_selected_count(state.selected_scales.len() as i32);

    // Tabla 3: Actividad
    let (act_cols, act_dt_rows) = build_activity_table(state);
    app.set_activity_columns(ModelRc::new(VecModel::from(act_cols)));
    app.set_activity_rows(ModelRc::new(VecModel::from(act_dt_rows)));
    app.set_activity_selected_count(state.selected_activity.len() as i32);

    // Tabla 4: Auditoría
    let (audit_cols, audit_dt_rows) = build_audit_table(state);
    app.set_audit_columns(ModelRc::new(VecModel::from(audit_cols)));
    app.set_audit_rows(ModelRc::new(VecModel::from(audit_dt_rows)));
    app.set_audit_selected_count(state.selected_audit.len() as i32);
    app.set_audit_filter(state.audit_filter);

    // Tabla 5: Usuarios
    let (user_cols, user_dt_rows) = build_users_table(state);
    app.set_users_columns(ModelRc::new(VecModel::from(user_cols)));
    app.set_users_rows(ModelRc::new(VecModel::from(user_dt_rows)));
    app.set_users_selected_count(state.selected_users.len() as i32);

    // Tabla 6: Mapeo Excel
    let (map_cols, map_dt_rows) = build_mapping_table(state);
    app.set_mapping_columns(ModelRc::new(VecModel::from(map_cols)));
    app.set_mapping_rows(ModelRc::new(VecModel::from(map_dt_rows)));
    app.set_mapping_selected_count(state.selected_mapping.len() as i32);

    // Tabla 7: Esquema
    let (schema_cols_tab, schema_dt_rows) = build_schema_table(state);
    app.set_schema_columns(ModelRc::new(VecModel::from(schema_cols_tab)));
    app.set_schema_rows(ModelRc::new(VecModel::from(schema_dt_rows)));
    app.set_schema_selected_count(state.selected_schema.len() as i32);

    // Tabla 8: Catálogos
    let (cat_cols, cat_dt_rows) = build_catalogs_table(state);
    app.set_catalog_columns(ModelRc::new(VecModel::from(cat_cols)));
    app.set_catalog_data_rows(ModelRc::new(VecModel::from(cat_dt_rows)));
    app.set_catalog_selected_count(state.selected_catalogs.len() as i32);
    app.set_catalog_kind(state.catalog_kind);

    // 6. Estados de Modales y Zona Peligrosa
    app.set_worker_modal_open(state.worker_modal_open);
    app.set_worker_modal_readonly(state.worker_modal_readonly);
    app.set_table_settings_open(state.table_settings_open);
    app.set_table_settings_target(state.table_settings_target);
    app.set_month_modal_open(state.month_modal_open);
    app.set_month_modal_clone(state.month_modal_clone);
    app.set_month_modal_src(SharedString::from(&state.month_modal_src));

    app.set_danger_modal_open(state.danger_modal_open);
    app.set_danger_action_kind(SharedString::from(&state.danger_action_kind));
    app.set_danger_backup_path(SharedString::from(&state.danger_backup_path));
    app.set_last_verified_backup_path(SharedString::from(&state.last_verified_backup_path));
    app.set_last_verified_backup_time(SharedString::from(&state.last_verified_backup_time));

    app.set_recovery_modal_open(state.recovery_modal_open);
    app.set_recovery_code_display(SharedString::from(&state.recovery_code_display));
    app.set_reset_password_modal_open(state.reset_password_modal_open);
    app.set_change_default_pass_modal_open(state.change_default_pass_modal_open);

    if let Some(ref err) = state.db_error {
        app.set_db_fatal_error(true);
        app.set_db_fatal_msg(SharedString::from(err));
        app.set_db_fatal_path(SharedString::from(
            crate::db::database_path().to_string_lossy().to_string(),
        ));
    } else {
        app.set_db_fatal_error(false);
    }

    app.set_admin_tab(state.admin_tab);
}
