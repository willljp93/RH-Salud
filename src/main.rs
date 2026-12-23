#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use slint::{Color, ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::core::{
    AccentPreset, ActivityEntry, AuditItem, ColAlign, DensityMode, NavPage, PlantillaFilter,
    Preferences, Role, ScaleRow, Severity, SortColumn, TextScale, ThemeMode, UserAccount,
    WorkerRecord, ACTIVE_MONTH, CATEGORIES, ESTAMENTOS, FIXED_EXCEL_COLUMNS, PREV_MONTH,
};

slint::include_modules!();

struct AppState {
    users: Vec<UserAccount>,
    current_user: Option<usize>,
    active_page: NavPage,
    workers: Vec<WorkerRecord>,
    audit: Vec<AuditItem>,
    audit_filter: i32,
    scales: Vec<ScaleRow>,
    scale_search: String,
    filter: PlantillaFilter,
    sort_col: SortColumn,
    sort_asc: bool,
    editing_plaza: Option<String>,
    activity: Vec<ActivityEntry>,
    prefs: Preferences,
    system_accent: Option<(u8, u8, u8)>,
    last_dark_state: bool,
    last_export_path: String,
    last_template_path: String,
    last_errors_export_path: String,
    import_file: Option<core::ImportFileSummary>,
    import_status_text: String,
    pending_resolve_id: Option<usize>,
    pending_ignore_id: Option<usize>,
    table_settings_target: i32,
    activity_seq: usize,
}

impl AppState {
    fn new() -> Self {
        let workers = core::demo_workers();
        let audit = core::demo_audit_items(&workers);
        let scales = core::demo_scales();
        let prefs = core::load_preferences();
        let sort_col = SortColumn::from_index(prefs.nomina_sort_col);
        let sort_asc = prefs.nomina_sort_asc;
        let system_accent = core::read_system_accent_rgb();
        let init_msg = format!("Base ficticia cargada: 47 plazas y 8 alertas en {ACTIVE_MONTH}.");
        let comp_msg = format!("Comparativo disponible: {PREV_MONTH} → {ACTIVE_MONTH}.");
        let activity = vec![
            ActivityEntry {
                timestamp: "08:00".to_string(),
                actor: "sistema".to_string(),
                action: init_msg,
            },
            ActivityEntry {
                timestamp: "08:02".to_string(),
                actor: "sistema".to_string(),
                action: comp_msg,
            },
            ActivityEntry {
                timestamp: "08:05".to_string(),
                actor: "sistema".to_string(),
                action: "Preferencias de apariencia y tablas restauradas.".to_string(),
            },
        ];

        Self {
            users: core::demo_users(),
            current_user: None,
            active_page: NavPage::Dashboard,
            workers,
            audit,
            audit_filter: 0,
            scales,
            scale_search: String::new(),
            filter: PlantillaFilter::default(),
            sort_col,
            sort_asc,
            editing_plaza: None,
            activity,
            prefs,
            system_accent,
            last_dark_state: false,
            last_export_path: String::new(),
            last_template_path: String::new(),
            last_errors_export_path: String::new(),
            import_file: None,
            import_status_text: format!(
                "Snapshot activo: {ACTIVE_MONTH} · 47 plazas mapeadas al esquema fijo \
                 (sin archivo Excel cargado)."
            ),
            pending_resolve_id: None,
            pending_ignore_id: None,
            table_settings_target: 0,
            activity_seq: 10,
        }
    }

    fn current_user(&self) -> Option<&UserAccount> {
        self.current_user.and_then(|idx| self.users.get(idx))
    }

    fn actor_name(&self) -> String {
        self.current_user()
            .map_or_else(|| "sistema".to_string(), |u| u.username.clone())
    }

    fn open_error_plazas(&self) -> HashSet<&str> {
        self.audit
            .iter()
            .filter(|a| a.is_open())
            .map(|a| a.plaza.as_str())
            .collect()
    }

    fn log_activity(&mut self, action: impl Into<String>) {
        let mins = self.activity_seq % 60;
        let hours = 8 + (self.activity_seq / 60) % 12;
        self.activity_seq += 3;
        let actor = self.actor_name();
        self.activity.insert(
            0,
            ActivityEntry {
                timestamp: format!("{hours:02}:{mins:02}"),
                actor,
                action: action.into(),
            },
        );
        if self.activity.len() > 24 {
            self.activity.truncate(24);
        }
    }
}

fn build_label() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match option_env!("RH_BUILD_LABEL") {
        Some(label) if !label.trim().is_empty() => {
            format!("RH Salud v{version} · {}", label.trim())
        }
        _ => format!("RH Salud v{version} · build local"),
    }
}

fn short_estamento_label(est: &str) -> &'static str {
    match est {
        "Cuadros" => "Cuadros",
        "Médicos" => "Méd.",
        "Estomatólogos" => "Estom.",
        "Enfermería Superior" => "Enf.Sup.",
        "Enfermería Técnica" => "Enf.Téc.",
        "Tecnólogos" => "Tecnól.",
        "Técnicos" => "Técnicos",
        "Operarios" => "Oper.",
        "Servicios" => "Serv.",
        "Administrativos" => "Admin.",
        _ => "Otro",
    }
}

fn pct_label(part: i64, total: i64) -> String {
    if total <= 0 {
        return "0.0 %".to_string();
    }
    let tenths = ((part * 1000 + total / 2) / total).clamp(0, 1000);
    format!("{}.{} %", tenths / 10, tenths % 10)
}

fn show_toast(ui: &AppWindow, toast_timer: &Timer, message: &str, tone: i32) {
    ui.set_toast_message(message.into());
    ui.set_toast_tone(tone);
    ui.set_toast_visible(true);
    let weak = ui.as_weak();
    toast_timer.start(TimerMode::SingleShot, Duration::from_secs(3), move || {
        if let Some(app) = weak.upgrade() {
            app.set_toast_visible(false);
        }
    });
}

fn apply_preferences(ui: &AppWindow, state: &mut AppState) {
    let theme = ui.global::<Theme>();
    theme.set_theme_mode(state.prefs.theme as i32);
    theme.set_accent_index(state.prefs.accent as i32);
    let is_dark = theme.get_is_dark();
    state.last_dark_state = is_dark;
    let raw = state.prefs.accent.rgb(state.system_accent);
    let (r, g, b) = core::harmonize_accent_rgb(raw, is_dark);
    theme.set_accent(Color::from_rgb_u8(r, g, b));
    theme.set_accent_name(state.prefs.accent.label().into());
    theme.set_compact(state.prefs.density == DensityMode::Compact);
    theme.set_large_text(state.prefs.text_scale == TextScale::Large);
    theme.set_reduce_transparency(state.prefs.reduce_transparency);
}

fn sync_session(ui: &AppWindow, state: &AppState) {
    if let Some(user) = state.current_user() {
        ui.set_logged_in(true);
        ui.set_current_user_name(user.display_name.as_str().into());
        ui.set_current_role_label(user.role.label().into());
        ui.set_is_admin(user.role == Role::Admin);
        ui.set_can_export(core::can_user_export(user));
        ui.set_active_page(state.active_page as i32);
    } else {
        ui.set_logged_in(false);
        ui.set_current_user_name("".into());
        ui.set_current_role_label("".into());
        ui.set_is_admin(false);
        ui.set_can_export(false);
    }
}

fn sync_dashboard(ui: &AppWindow, state: &AppState) {
    let stats = core::compute_dashboard_stats(&state.workers, &state.audit);
    let err_phrase = core::plural_es(stats.active_errors, "error", "errores");
    let warn_phrase = core::plural_es(stats.active_warnings, "aviso", "avisos");
    let resolved_cnt = state.audit.iter().filter(|a| a.resolved).count();
    let ignored_cnt = state.audit.iter().filter(|a| a.ignored).count();

    ui.set_kpi_plazas(stats.total_plazas.to_string().into());
    ui.set_kpi_plazas_detail(
        format!(
            "{} cubiertas · {} vacantes",
            stats.covered_plazas, stats.vacant_plazas
        )
        .into(),
    );
    let men_count = stats.unique_persons.saturating_sub(stats.women_count);
    let shared_plazas = stats.covered_plazas.saturating_sub(stats.unique_persons);
    ui.set_kpi_covered(format!("{} / {}", stats.covered_plazas, stats.vacant_plazas).into());
    let cov_detail = format!("Ver vacantes · {}", stats.coverage_pct_label());
    ui.set_kpi_covered_detail(cov_detail.into());
    ui.set_kpi_women(stats.women_pct_label().into());
    ui.set_kpi_women_detail(format!("{} mujeres · {men_count} hombres", stats.women_count).into());
    ui.set_kpi_mission(stats.in_mission_count.to_string().into());
    ui.set_kpi_mission_detail("Colaboración externa activa".into());
    ui.set_kpi_links(format!("{} / {}", stats.pluriempleo_count, stats.contrato_count).into());
    ui.set_kpi_links_detail("Vínculos distintos de plantilla".into());
    ui.set_kpi_unique(stats.unique_persons.to_string().into());
    ui.set_kpi_unique_detail(format!("{shared_plazas} plaza(s) compartida(s)").into());
    ui.set_kpi_payroll(core::format_cents(stats.total_payroll_cents).into());
    ui.set_kpi_alerts(stats.active_alerts().to_string().into());
    ui.set_kpi_alerts_detail(format!("{err_phrase} · {warn_phrase}").into());

    ui.set_alert_banner_text(
        format!("Calidad crítica: {err_phrase} pendientes de auditoría.").into(),
    );
    ui.set_active_error_count(stats.active_errors as i32);
    ui.set_active_warning_count(stats.active_warnings as i32);
    ui.set_resolved_audit_count(resolved_cnt as i32);
    ui.set_ignored_audit_count(ignored_cnt as i32);
    ui.set_audit_error_badge(stats.active_alerts() as i32);

    let err_active = if stats.active_errors == 1 {
        "1 error activo".to_string()
    } else {
        format!("{} errores activos", stats.active_errors)
    };
    let warn_active = if stats.active_warnings == 1 {
        "1 aviso activo".to_string()
    } else {
        format!("{} avisos activos", stats.active_warnings)
    };
    let res_chip = core::plural_es(resolved_cnt, "resuelta", "resueltas");
    ui.set_audit_errors_chip(err_active.into());
    ui.set_audit_warnings_chip(warn_active.into());
    ui.set_audit_resolved_chip(res_chip.into());

    // 1. Barras verticales apiladas por los 9 estamentos reales
    let mut est_counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for w in &state.workers {
        let entry = est_counts.entry(w.estamento.as_str()).or_insert((0, 0));
        if w.vacant {
            entry.1 += 1;
        } else {
            entry.0 += 1;
        }
    }
    let raw_max = est_counts.values().map(|&(c, v)| c + v).max().unwrap_or(1);
    let axis_max = raw_max.max(4).div_ceil(3) * 3;
    let axis_step = (axis_max / 4).max(1);
    let axis_max_f = axis_max as f32;
    ui.set_estamento_axis_max(axis_max as i32);
    ui.set_estamento_axis_q3((axis_max - axis_step) as i32);
    ui.set_estamento_axis_mid((axis_max / 2) as i32);
    ui.set_estamento_axis_q1(axis_step as i32);

    let est_items: Vec<EstamentoBarItem> = ESTAMENTOS
        .iter()
        .map(|&name| {
            let (covered, vacant) = est_counts.get(name).copied().unwrap_or((0, 0));
            let total = covered + vacant;
            EstamentoBarItem {
                label: name.into(),
                short_label: short_estamento_label(name).into(),
                covered: covered as i32,
                vacant: vacant as i32,
                total: total as i32,
                covered_ratio: (covered as f32 / axis_max_f).clamp(0.0, 1.0),
                vacant_ratio: (vacant as f32 / axis_max_f).clamp(0.0, 1.0),
                filter_key: name.into(),
            }
        })
        .collect();
    ui.set_chart_estamento(ModelRc::new(VecModel::from(est_items)));

    // 2. Por grupo salarial
    let buckets = ["IV–IX", "X–XIV", "XV–XIX", "XX–XXV"];
    let mut grp_counts: HashMap<&str, usize> = HashMap::new();
    for w in &state.workers {
        *grp_counts.entry(w.group_bucket()).or_insert(0) += 1;
    }
    let grp_max = grp_counts.values().copied().max().unwrap_or(1).max(1) as f32;
    let total_plazas_i64 = stats.total_plazas.max(1) as i64;
    let grp_items: Vec<BarItem> = buckets
        .iter()
        .enumerate()
        .map(|(i, &bucket)| {
            let count = grp_counts.get(bucket).copied().unwrap_or(0);
            BarItem {
                label: bucket.into(),
                value_text: core::plural_es(count, "plaza", "plazas").into(),
                pct_text: pct_label(count as i64, total_plazas_i64).into(),
                ratio: (count as f32 / grp_max).clamp(0.0, 1.0),
                filter_key: bucket.into(),
                tone: i as i32,
            }
        })
        .collect();
    ui.set_chart_group(ModelRc::new(VecModel::from(grp_items)));

    // 3. Desglose de nómina con importes y porcentaje
    let pay_parts = [
        ("Salario básico", stats.basic_total_cents, 0),
        ("Antigüedad", stats.seniority_total_cents, 1),
        ("Nocturnidad y guardia", stats.night_total_cents, 2),
        ("Otros pagos", stats.other_total_cents, 3),
    ];
    let pay_max = stats.total_payroll_cents.max(1) as f32;
    let pay_total = stats.total_payroll_cents.max(1);
    let pay_items: Vec<BarItem> = pay_parts
        .iter()
        .map(|&(label, cents, tone)| BarItem {
            label: label.into(),
            value_text: core::format_cents(cents).into(),
            pct_text: pct_label(cents, pay_total).into(),
            ratio: (cents as f32 / pay_max).clamp(0.0, 1.0),
            filter_key: "".into(),
            tone,
        })
        .collect();
    ui.set_chart_payroll(ModelRc::new(VecModel::from(pay_items)));

    // 4. Edad y sexo agrupado vertical
    let dist = core::age_sex_distribution(&state.workers);
    let age_max = dist
        .iter()
        .map(|&(_, f, m)| f.max(m))
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let age_rows: Vec<AgeSexRow> = dist
        .into_iter()
        .map(|(bracket, women, men)| AgeSexRow {
            bracket: bracket.into(),
            women: women as i32,
            men: men as i32,
            women_ratio: (women as f32 / age_max).clamp(0.0, 1.0),
            men_ratio: (men as f32 / age_max).clamp(0.0, 1.0),
        })
        .collect();
    ui.set_chart_age_sex(ModelRc::new(VecModel::from(age_rows)));
}

fn sync_workers(ui: &AppWindow, state: &AppState) {
    let err_plazas = state.open_error_plazas();
    let mut filtered: Vec<&WorkerRecord> = state
        .workers
        .iter()
        .filter(|w| state.filter.matches(w, &err_plazas))
        .collect();
    core::sort_workers(&mut filtered, state.sort_col, state.sort_asc);

    let basic_sum: i64 = filtered.iter().map(|w| w.basic_cents).sum();
    let other_sum: i64 = filtered
        .iter()
        .map(|w| w.seniority_cents + w.additionals_total_cents())
        .sum();
    let total_sum: i64 = filtered.iter().map(|w| w.total_cents()).sum();

    let rows: Vec<WorkerRow> = filtered
        .iter()
        .map(|w| WorkerRow {
            plaza: w.plaza.as_str().into(),
            full_name: w.full_name.as_str().into(),
            ci: w.ci.as_str().into(),
            cargo: w.cargo.as_str().into(),
            estamento: w.estamento.as_str().into(),
            category: w.category.as_str().into(),
            salary_group: w.salary_group.as_str().into(),
            vinculo: w.vinculo.as_str().into(),
            status: w.status_label().into(),
            basic_label: core::format_cents(w.basic_cents).into(),
            seniority_years: i32::from(w.seniority_years),
            seniority_label: core::format_cents(w.seniority_cents).into(),
            night_label: core::format_cents(w.special_conditions_cents).into(),
            other_label: core::format_cents(w.additional_fixed_cents()).into(),
            additionals_label: core::format_cents(w.additionals_total_cents()).into(),
            total_label: core::format_cents(w.total_cents()).into(),
            vacant: w.vacant,
            in_mission: w.in_mission,
            has_error: err_plazas.contains(w.plaza.as_str()),
        })
        .collect();

    ui.set_filtered_workers_count(rows.len() as i32);
    ui.set_filtered_basic_sum(core::format_cents(basic_sum).into());
    ui.set_filtered_other_sum(core::format_cents(other_sum).into());
    ui.set_filtered_total_sum(core::format_cents(total_sum).into());
    ui.set_workers(ModelRc::new(VecModel::from(rows)));

    ui.set_worker_search(state.filter.query.as_str().into());
    ui.set_worker_status_filter(state.filter.status.as_str().into());
    ui.set_worker_estamento_filter(state.filter.estamento.as_str().into());
    ui.set_worker_category_filter(state.filter.category.as_str().into());
    ui.set_worker_group_filter(state.filter.group_bucket.as_str().into());
    ui.set_worker_vinculo_filter(state.filter.vinculo.as_str().into());
    ui.set_worker_only_mission(state.filter.only_mission);
    ui.set_worker_only_errors(state.filter.only_errors);
    ui.set_sort_col_index(state.sort_col as i32);
    ui.set_sort_asc(state.sort_asc);

    let mut chips = Vec::new();
    if !state.filter.status.is_empty() {
        chips.push(format!("Estado: {}", state.filter.status));
    }
    if !state.filter.estamento.is_empty() {
        chips.push(format!("Estamento: {}", state.filter.estamento));
    }
    if !state.filter.category.is_empty() {
        chips.push(format!("Categoría: {}", state.filter.category));
    }
    if !state.filter.group_bucket.is_empty() {
        chips.push(format!("Grupo: {}", state.filter.group_bucket));
    }
    if !state.filter.vinculo.is_empty() {
        chips.push(format!("Vínculo: {}", state.filter.vinculo));
    }
    if !state.filter.age_bracket.is_empty() {
        chips.push(format!("Edad: {} años", state.filter.age_bracket));
    }
    if state.filter.only_mission {
        chips.push("Solo en misión".to_string());
    }
    if state.filter.only_errors {
        chips.push("Solo con errores".to_string());
    }
    if !state.filter.query.trim().is_empty() {
        chips.push(format!("Búsqueda: «{}»", state.filter.query.trim()));
    }
    ui.set_has_active_filter(!state.filter.is_empty());
    ui.set_active_filter_summary(chips.join(" · ").into());
}

fn to_audit_row(a: &AuditItem, workers: &[WorkerRecord]) -> AuditRow {
    let estamento = workers
        .iter()
        .find(|w| w.plaza == a.plaza)
        .map_or("—", |w| w.estamento.as_str());
    AuditRow {
        id: a.id as i32,
        rule: a.rule.as_str().into(),
        title: a.title.as_str().into(),
        severity: a.severity.label().into(),
        is_error: a.severity == Severity::Error,
        plaza: a.plaza.as_str().into(),
        worker_name: a.worker_name.as_str().into(),
        estamento: estamento.into(),
        message: a.message.as_str().into(),
        actual_value: a.actual_value.as_str().into(),
        suggested_value: a.suggested_value.as_str().into(),
        fix_label: a.fix_label.as_str().into(),
        resolved: a.resolved,
        ignored: a.ignored,
        ignore_reason: a.ignore_reason.as_str().into(),
    }
}

fn sync_audit(ui: &AppWindow, state: &AppState) {
    let rows: Vec<AuditRow> = state
        .audit
        .iter()
        .filter(|a| match state.audit_filter {
            1 => a.is_open(),
            2 => !a.is_open(),
            _ => true,
        })
        .map(|a| to_audit_row(a, &state.workers))
        .collect();
    ui.set_audit_items(ModelRc::new(VecModel::from(rows)));
    ui.set_audit_filter(state.audit_filter);
}

fn sync_comparison(ui: &AppWindow, state: &AppState) {
    let mut rows = core::demo_comparison();
    let total_jan: i64 = rows.iter().map(|r| r.jan_payroll_cents).sum();
    let total_feb: i64 = rows.iter().map(|r| r.feb_payroll_cents).sum();
    let delta = total_feb - total_jan;
    let delta_sign = if delta > 0 { "+" } else { "" };

    core::sort_comparison(
        &mut rows,
        state.prefs.comp_sort_col,
        state.prefs.comp_sort_asc,
    );

    ui.set_comp_sort_col(state.prefs.comp_sort_col);
    ui.set_comp_sort_asc(state.prefs.comp_sort_asc);
    ui.set_comp_summary_delta(format!("{delta_sign}{}", core::format_cents(delta)).into());
    ui.set_comp_summary_altas("2 altas".into());
    ui.set_comp_summary_bajas("1 baja".into());
    ui.set_comp_summary_net("+1 cubierta".into());
    ui.set_comp_jan_total(core::format_cents(total_jan).into());
    ui.set_comp_feb_total(core::format_cents(total_feb).into());

    let items: Vec<ComparisonItem> = rows
        .into_iter()
        .map(|r| {
            let d = r.feb_payroll_cents - r.jan_payroll_cents;
            let sign = if d > 0 { "+" } else { "" };
            ComparisonItem {
                estamento: r.estamento.into(),
                jan_label: format!("{} cub.", r.jan_covered).into(),
                feb_label: format!("{} cub.", r.feb_covered).into(),
                delta_label: format!("{sign}{}", core::format_cents(d)).into(),
                jan_payroll: core::format_cents(r.jan_payroll_cents).into(),
                feb_payroll: core::format_cents(r.feb_payroll_cents).into(),
                positive: d > 0,
                negative: d < 0,
            }
        })
        .collect();
    ui.set_comparison_rows(ModelRc::new(VecModel::from(items)));

    let movements: Vec<MovementItem> = core::demo_movements()
        .into_iter()
        .map(|m| {
            let sign = if m.delta_cents > 0 { "+" } else { "" };
            MovementItem {
                kind: m.kind.into(),
                plaza: m.plaza.into(),
                person: m.person.into(),
                estamento: m.estamento.into(),
                detail: m.detail.into(),
                delta_label: format!("{sign}{}", core::format_cents(m.delta_cents)).into(),
                positive: m.delta_cents > 0,
                negative: m.delta_cents < 0,
            }
        })
        .collect();
    ui.set_movement_rows(ModelRc::new(VecModel::from(movements)));
}

fn sync_scales(ui: &AppWindow, state: &AppState) {
    let q = state.scale_search.trim().to_lowercase();
    let mut filtered: Vec<&ScaleRow> = state
        .scales
        .iter()
        .filter(|s| q.is_empty() || s.group.to_lowercase().contains(&q))
        .collect();
    core::sort_scales(
        &mut filtered,
        state.prefs.scale_sort_col,
        state.prefs.scale_sort_asc,
    );
    ui.set_scale_sort_col(state.prefs.scale_sort_col);
    ui.set_scale_sort_asc(state.prefs.scale_sort_asc);
    let items: Vec<ScaleItem> = filtered
        .into_iter()
        .map(|s| ScaleItem {
            group: s.group.as_str().into(),
            base_label: core::format_cents(s.base_cents).into(),
            seniority_label: core::format_cents(s.seniority_cents).into(),
            night_label: core::format_cents(s.night_cents).into(),
            extra_label: core::format_cents(s.extra_cents).into(),
            total_label: core::format_cents(s.total_cents()).into(),
        })
        .collect();
    ui.set_scale_rows(ModelRc::new(VecModel::from(items)));
}

fn sync_users_and_activity(ui: &AppWindow, state: &AppState) {
    let users: Vec<UserRow> = state
        .users
        .iter()
        .map(|u| UserRow {
            username: u.username.as_str().into(),
            display_name: u.display_name.as_str().into(),
            role_label: u.role.label().into(),
            is_admin: u.role == Role::Admin,
            can_export: core::can_user_export(u),
        })
        .collect();
    ui.set_user_rows(ModelRc::new(VecModel::from(users)));

    let mut acts_ref: Vec<&ActivityEntry> = state.activity.iter().collect();
    core::sort_activity(
        &mut acts_ref,
        state.prefs.activity_sort_col,
        state.prefs.activity_sort_asc,
    );
    ui.set_activity_sort_col(state.prefs.activity_sort_col);
    ui.set_activity_sort_asc(state.prefs.activity_sort_asc);
    let acts: Vec<ActivityRow> = acts_ref
        .into_iter()
        .map(|a| ActivityRow {
            timestamp: a.timestamp.as_str().into(),
            actor: a.actor.as_str().into(),
            action: a.action.as_str().into(),
        })
        .collect();
    ui.set_activity_rows(ModelRc::new(VecModel::from(acts)));
}

fn sync_table_settings(ui: &AppWindow, state: &AppState) {
    let mask = state.prefs.nomina_extra_cols;
    ui.set_col_show_cargo((mask & 1) != 0);
    ui.set_col_show_basic((mask & 2) != 0);
    ui.set_col_show_seniority((mask & 4) != 0);
    ui.set_col_show_additionals((mask & 8) != 0);
    ui.set_col_show_vinculo((mask & 16) != 0);

    ui.set_nomina_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .nomina_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_comp_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .comp_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_scale_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .scale_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_activity_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .activity_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));

    let target = state.table_settings_target;
    let title = match target {
        1 => "Ajustes de tabla — Comparativo",
        2 => "Ajustes de tabla — Escalas IV–XXV",
        3 => "Ajustes de tabla — Actividad",
        _ => "Ajustes de tabla — Plantilla / Nómina",
    };
    ui.set_table_settings_target(target);
    ui.set_table_settings_title(title.into());

    let rows: Vec<TableSettingRow> = match target {
        1 => {
            let names = [
                "Estamento",
                "Ene cub.",
                "Feb cub.",
                "Nómina ene",
                "Nómina feb",
                "Diferencia",
            ];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.comp_align[i] as i32,
                    is_sorted: state.prefs.comp_sort_col == i as i32,
                    sort_asc: state.prefs.comp_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        2 => {
            let names = [
                "Grupo",
                "Salario básico",
                "Antigüedad",
                "Nocturnidad",
                "Otros",
                "Total escala",
            ];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.scale_align[i] as i32,
                    is_sorted: state.prefs.scale_sort_col == i as i32,
                    sort_asc: state.prefs.scale_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        3 => {
            let names = ["Hora", "Usuario", "Acción"];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.activity_align[i] as i32,
                    is_sorted: state.prefs.activity_sort_col == i as i32,
                    sort_asc: state.prefs.activity_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        _ => {
            let cols: [(&str, i32); 12] = [
                ("Plaza", -1),
                ("Nombre y apellidos", -1),
                ("CI", -1),
                ("Estamento", -1),
                ("Cat.", -1),
                ("Grupo", -1),
                ("Cargo actual", 0),
                ("Salario escala", 1),
                ("Antigüedad", 2),
                ("Adicionales", 3),
                ("Vínculo", 4),
                ("Total a cobrar", -1),
            ];
            cols.iter()
                .enumerate()
                .map(|(i, (n, bit))| {
                    let visible = *bit < 0 || ((mask & (1u8 << (*bit as u8))) != 0);
                    TableSettingRow {
                        col_index: i as i32,
                        name: (*n).into(),
                        align: state.prefs.nomina_align[i] as i32,
                        is_sorted: state.sort_col as i32 == i as i32,
                        sort_asc: state.sort_asc,
                        can_toggle: *bit >= 0,
                        visible,
                        toggle_bit: *bit,
                    }
                })
                .collect()
        }
    };
    ui.set_table_settings_rows(ModelRc::new(VecModel::from(rows)));
}

fn sync_filter_menu(ui: &AppWindow, state: &AppState, kind: &str) {
    let groups = ["IV–IX", "X–XIV", "XV–XIX", "XX–XXV"];
    let statuses = ["Cubiertas", "Vacantes"];
    let links = ["Plantilla", "Pluriempleo", "Contrato", "Adicionales"];
    let (title, current, options): (&str, &str, &[&str]) = match kind {
        "estamento" => (
            "Filtrar por estamento",
            &state.filter.estamento,
            &ESTAMENTOS,
        ),
        "category" => ("Filtrar por categoría", &state.filter.category, &CATEGORIES),
        "group" => (
            "Filtrar por grupo salarial",
            &state.filter.group_bucket,
            &groups,
        ),
        "status" => ("Filtrar por estado", &state.filter.status, &statuses),
        _ => ("Filtrar por vínculo", &state.filter.vinculo, &links),
    };
    let mut rows = Vec::with_capacity(options.len() + 1);
    rows.push(FilterOption {
        label: if kind == "category" {
            "Todas las categorías".into()
        } else {
            "Todos".into()
        },
        value: "".into(),
        selected: current.is_empty(),
    });
    for &opt in options {
        rows.push(FilterOption {
            label: opt.into(),
            value: opt.into(),
            selected: current == opt,
        });
    }
    ui.set_filter_menu_kind(kind.into());
    ui.set_filter_menu_title(title.into());
    ui.set_filter_menu_options(ModelRc::new(VecModel::from(rows)));
    ui.set_filter_menu_open(true);
}

fn sync_import_export(ui: &AppWindow, state: &AppState) {
    let file_info = state.import_file.as_ref();
    let has_file = file_info.is_some();
    let mapping: Vec<SchemaFieldRow> = FIXED_EXCEL_COLUMNS
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let matched = file_info
                .and_then(|s| s.matched_fields.get(i).copied())
                .unwrap_or(false);
            SchemaFieldRow {
                excel_header: f.excel_header.into(),
                db_column: f.db_column.into(),
                data_type: f.data_type.into(),
                role: f.role.into(),
                matched,
            }
        })
        .collect();
    ui.set_import_mapping_rows(ModelRc::new(VecModel::from(mapping)));

    let mut errors = 0i32;
    let mut warnings = 0i32;
    let err_rows: Vec<ImportErrorRow> = state
        .audit
        .iter()
        .filter(|a| a.is_open())
        .map(|a| {
            let is_err = a.severity == Severity::Error;
            if is_err {
                errors += 1;
            } else {
                warnings += 1;
            }
            let (col_name, target) = core::audit_error_mapping(&a.rule);
            ImportErrorRow {
                plaza: a.plaza.as_str().into(),
                column_name: col_name.into(),
                target_field: target.into(),
                severity: a.severity.label().into(),
                is_error: is_err,
                message: a.message.as_str().into(),
            }
        })
        .collect();

    if let Some(info) = file_info {
        let size_lbl = core::format_file_size(info.size_bytes);
        let summary = if info.is_binary_excel {
            format!(
                "Archivo local: {} ({size_lbl}). Formato Excel binario listo para \
                 mapear al esquema fijo de 23 columnas (sin subir datos; lectura de \
                 filas .xlsx pendiente para la próxima fase).",
                info.file_name
            )
        } else {
            format!(
                "Archivo local: {} ({size_lbl}) · {} col. detectadas · {}/23 \
                 mapeadas al esquema fijo · ~{} filas de datos (solo vista previa local).",
                info.file_name,
                info.detected_columns,
                info.matched_columns,
                info.data_rows_estimate
            )
        };
        ui.set_import_file_name(info.file_name.as_str().into());
        ui.set_import_file_summary(summary.into());
        ui.set_import_has_file(has_file);
        ui.set_import_matched_count(info.matched_columns as i32);
    } else {
        ui.set_import_file_name("".into());
        ui.set_import_file_summary("".into());
        ui.set_import_has_file(false);
        ui.set_import_matched_count(0);
    }

    ui.set_import_errors_count(errors);
    ui.set_import_warnings_count(warnings);
    ui.set_import_error_rows(ModelRc::new(VecModel::from(err_rows)));
    ui.set_import_status_text(state.import_status_text.as_str().into());
    ui.set_last_export_path(state.last_export_path.as_str().into());
    ui.set_last_template_path(state.last_template_path.as_str().into());
    ui.set_last_errors_export_path(state.last_errors_export_path.as_str().into());
}

fn sync_commands(ui: &AppWindow, state: &AppState, raw_query: &str) {
    let role = state.current_user().map_or(Role::Reader, |u| u.role);
    let q = raw_query.trim().to_lowercase();
    let mut results = Vec::new();

    let pages = [
        NavPage::Dashboard,
        NavPage::Plantilla,
        NavPage::Auditoria,
        NavPage::Comparativo,
        NavPage::Escalas,
        NavPage::ImportarExportar,
        NavPage::Usuarios,
        NavPage::Ajustes,
    ];
    for page in pages {
        if !core::can_access_page(role, page) {
            continue;
        }
        let title = page.title();
        if q.is_empty() || title.to_lowercase().contains(&q) {
            results.push(CommandResult {
                kind: "Pantalla".into(),
                title: title.into(),
                subtitle: "Navegación rápida".into(),
                target_page: page as i32,
                query: "".into(),
            });
        }
    }

    if !q.is_empty() {
        for w in &state.workers {
            let hit = w.full_name.to_lowercase().contains(&q)
                || w.ci.to_lowercase().contains(&q)
                || w.plaza.to_lowercase().contains(&q)
                || w.cargo.to_lowercase().contains(&q);
            if hit {
                let ci_label = if w.ci.is_empty() { "vacante" } else { &w.ci };
                results.push(CommandResult {
                    kind: "Plaza".into(),
                    title: format!("{} · {}", w.plaza, w.full_name).into(),
                    subtitle: format!("{} · CI: {ci_label}", w.cargo).into(),
                    target_page: NavPage::Plantilla as i32,
                    query: w.plaza.as_str().into(),
                });
            }
            if results.len() >= 10 {
                break;
            }
        }
    }
    if results.len() > 8 {
        results.truncate(8);
    }
    ui.set_command_results(ModelRc::new(VecModel::from(results)));
}

fn sync_all(ui: &AppWindow, state: &mut AppState) {
    apply_preferences(ui, state);
    sync_session(ui, state);
    sync_dashboard(ui, state);
    sync_workers(ui, state);
    sync_audit(ui, state);
    sync_comparison(ui, state);
    sync_scales(ui, state);
    sync_users_and_activity(ui, state);
    sync_table_settings(ui, state);
    sync_import_export(ui, state);
}

fn persist_prefs(ui: &AppWindow, toast_timer: &Timer, state: &mut AppState, action: &str) {
    apply_preferences(ui, state);
    state.log_activity(action);
    sync_users_and_activity(ui, state);
    if let Err(err) = core::save_preferences(&state.prefs) {
        show_toast(ui, toast_timer, &err, 2);
    }
}

fn category_for_estamento(estamento: &str) -> &'static str {
    match estamento {
        "Cuadros" => "C",
        "Administrativos" => "A",
        "Operarios" => "O",
        "Servicios" => "S",
        _ => "T",
    }
}

fn wire_callbacks(ui: &AppWindow, state: &Rc<RefCell<AppState>>, toast_timer: &Rc<Timer>) {
    // Login manual
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_login_submitted(move |user: SharedString, pass: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let found = core::authenticate(&st.users, &user, &pass)
                .map(|u| (u.username.clone(), u.display_name.clone(), u.role));
            if let Some((uname, display, role)) = found {
                let idx = st.users.iter().position(|u| u.username == uname);
                st.current_user = idx;
                st.active_page = NavPage::Dashboard;
                st.log_activity(format!("Inició sesión ({}).", role.label()));
                app.set_login_error("".into());
                app.set_login_password("".into());
                sync_all(&app, &mut st);
                app.invoke_focus_shortcuts();
                show_toast(&app, &timer, &format!("Bienvenido, {display}."), 4);
            } else {
                app.set_login_error(
                    "Credenciales no válidas. Usa admin / Admin123! o consulta / Lectura123!."
                        .into(),
                );
            }
        });
    }

    // Acceso rápido de demostración
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_demo_login(move |as_admin| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let target = if as_admin { "admin" } else { "consulta" };
            let idx = st.users.iter().position(|u| u.username == target);
            st.current_user = idx;
            st.active_page = NavPage::Dashboard;
            let role_lbl = st.current_user().map_or("", |u| u.role.label()).to_string();
            let name = st
                .current_user()
                .map_or("", |u| u.display_name.as_str())
                .to_string();
            st.log_activity(format!("Acceso demo como {role_lbl}."));
            app.set_login_error("".into());
            app.set_login_username(target.into());
            app.set_login_password("".into());
            sync_all(&app, &mut st);
            app.invoke_focus_shortcuts();
            show_toast(&app, &timer, &format!("Sesión demo iniciada: {name}."), 1);
        });
    }

    // Cerrar sesión
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_logout_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.log_activity("Cerró sesión.");
            st.current_user = None;
            st.active_page = NavPage::Dashboard;
            st.editing_plaza = None;
            app.set_command_open(false);
            app.set_worker_modal_open(false);
            app.set_audit_confirm_open(false);
            app.set_audit_ignore_open(false);
            app.set_table_settings_open(false);
            app.set_filter_menu_open(false);
            app.set_shortcuts_open(false);
            app.set_login_username("admin".into());
            app.set_login_password("Admin123!".into());
            app.set_login_error("".into());
            sync_session(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(&app, &timer, "Sesión cerrada.", 1);
        });
    }

    // Navegación con control de permisos
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_navigate(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let page = NavPage::from_index(idx);
            let role = st.current_user().map_or(Role::Reader, |u| u.role);
            if !core::can_access_page(role, page) {
                show_toast(
                    &app,
                    &timer,
                    "Tu rol de solo lectura no tiene acceso a esta sección.",
                    2,
                );
                return;
            }
            st.active_page = page;
            app.set_active_page(page as i32);
            if app.get_is_narrow() {
                app.set_sidebar_open(false);
            }
        });
    }

    // Filtros cruzados desde KPIs o gráficos del Dashboard / Comparativo
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_filter_plantilla_by(move |kind: SharedString, value: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.clear();
            match kind.as_str() {
                "status" => st.filter.status = value.to_string(),
                "estamento" => st.filter.estamento = value.to_string(),
                "group" => st.filter.group_bucket = value.to_string(),
                "vinculo" => st.filter.vinculo = value.to_string(),
                "age" => st.filter.age_bracket = value.to_string(),
                "mission" => st.filter.only_mission = true,
                "errors" => st.filter.only_errors = true,
                _ => {}
            }
            st.active_page = NavPage::Plantilla;
            app.set_active_page(NavPage::Plantilla as i32);
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_clear_plantilla_filters(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.clear();
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_worker_search_changed(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.query = val.to_string();
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_worker_status_changed(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.status = val.to_string();
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_filter_menu(move |kind: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            sync_filter_menu(&app, &st, kind.as_str());
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_apply_filter_option(move |kind: SharedString, value: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let val = value.to_string();
            match kind.as_str() {
                "estamento" => st.filter.estamento = val,
                "category" => st.filter.category = val,
                "group" => st.filter.group_bucket = val,
                "status" => st.filter.status = val,
                "vinculo" => st.filter.vinculo = val,
                _ => {}
            }
            app.set_filter_menu_open(false);
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_mission_filter(move |checked| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.only_mission = checked;
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_errors_filter(move |checked| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.only_errors = checked;
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_workers_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let col = SortColumn::from_index(col_idx);
            if st.sort_col == col {
                st.sort_asc = !st.sort_asc;
            } else {
                st.sort_col = col;
                st.sort_asc = true;
            }
            st.prefs.nomina_sort_col = st.sort_col as i32;
            st.prefs.nomina_sort_asc = st.sort_asc;
            let _ = core::save_preferences(&st.prefs);
            sync_workers(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_comparison_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 5);
            if st.prefs.comp_sort_col == c {
                st.prefs.comp_sort_asc = !st.prefs.comp_sort_asc;
            } else {
                st.prefs.comp_sort_col = c;
                st.prefs.comp_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_comparison(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_scales_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 5);
            if st.prefs.scale_sort_col == c {
                st.prefs.scale_sort_asc = !st.prefs.scale_sort_asc;
            } else {
                st.prefs.scale_sort_col = c;
                st.prefs.scale_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_scales(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_activity_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 2);
            if st.prefs.activity_sort_col == c {
                st.prefs.activity_sort_asc = !st.prefs.activity_sort_asc;
            } else {
                st.prefs.activity_sort_col = c;
                st.prefs.activity_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_users_and_activity(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    // Ajustes de tabla (tuerca: ordenación, alineación por columna y columnas visibles)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_table_settings(move |table_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.table_settings_target = table_idx.clamp(0, 3);
            sync_table_settings(&app, &st);
            app.set_table_settings_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_table_col_align(move |table_idx, col_idx, align_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let align = ColAlign::from_index(align_idx);
            let ci = col_idx.max(0) as usize;
            match table_idx {
                1 => {
                    if ci < st.prefs.comp_align.len() {
                        st.prefs.comp_align[ci] = align;
                    }
                }
                2 => {
                    if ci < st.prefs.scale_align.len() {
                        st.prefs.scale_align[ci] = align;
                    }
                }
                3 => {
                    if ci < st.prefs.activity_align.len() {
                        st.prefs.activity_align[ci] = align;
                    }
                }
                _ => {
                    if ci < st.prefs.nomina_align.len() {
                        st.prefs.nomina_align[ci] = align;
                    }
                }
            }
            let _ = core::save_preferences(&st.prefs);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_nomina_col(move |bit_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if (0..5).contains(&bit_idx) {
                st.prefs.nomina_extra_cols ^= 1u8 << (bit_idx as u8);
                let _ = core::save_preferences(&st.prefs);
                sync_table_settings(&app, &st);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_reset_table_settings(move |table_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.reset_table_prefs(table_idx);
            if table_idx == 0 {
                st.sort_col = SortColumn::from_index(st.prefs.nomina_sort_col);
                st.sort_asc = st.prefs.nomina_sort_asc;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_workers(&app, &st);
            sync_comparison(&app, &st);
            sync_scales(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_table_settings(&app, &st);
            show_toast(&app, &timer, "Ajustes de tabla restaurados por defecto.", 1);
        });
    }

    // Modal: Nuevo trabajador (solo admin)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_open_new_worker(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let allowed = st.current_user().is_some_and(core::can_user_edit_workers);
            if !allowed {
                show_toast(
                    &app,
                    &timer,
                    "Solo un administrador puede añadir trabajadores.",
                    2,
                );
                return;
            }
            st.editing_plaza = None;
            app.set_worker_modal_editing(false);
            app.set_worker_modal_readonly(false);
            app.set_wm_title("Nuevo trabajador".into());
            app.set_wm_plaza(core::suggest_next_plaza(&st.workers, "Médicos").into());
            app.set_wm_name("".into());
            app.set_wm_ci("".into());
            app.set_wm_cargo("".into());
            app.set_wm_estamento("Médicos".into());
            app.set_wm_category("T".into());
            app.set_wm_group("XX".into());
            app.set_wm_vinculo("Plantilla".into());
            app.set_wm_salary("".into());
            app.set_wm_sen_years("0".into());
            app.set_wm_seniority("0.00".into());
            app.set_wm_night("0.00".into());
            app.set_wm_sium("0.00".into());
            app.set_wm_maestria("0.00".into());
            app.set_wm_doc("0.00".into());
            app.set_wm_as_doc("0.00".into());
            app.set_wm_pac_hosp("0.00".into());
            app.set_wm_c_espc("0.00".into());
            app.set_wm_g_elec("0.00".into());
            app.set_wm_ptes_hosp("0.00".into());
            app.set_wm_guayabo("0.00".into());
            app.set_wm_error("".into());
            app.set_worker_modal_open(true);
        });
    }

    // Modal: Ver / Editar trabajador existente
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_worker_modal(move |plaza: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let can_edit = st.current_user().is_some_and(core::can_user_edit_workers);
            let Some(w) = st
                .workers
                .iter()
                .find(|w| w.plaza == plaza.as_str())
                .cloned()
            else {
                return;
            };
            st.editing_plaza = Some(w.plaza.clone());
            app.set_worker_modal_editing(true);
            app.set_worker_modal_readonly(!can_edit);
            let title = if can_edit {
                format!("Editar plaza {}", w.plaza)
            } else {
                format!("Detalle de plaza {}", w.plaza)
            };
            app.set_wm_title(title.into());
            app.set_wm_plaza(w.plaza.as_str().into());
            app.set_wm_name(w.full_name.as_str().into());
            app.set_wm_ci(w.ci.as_str().into());
            app.set_wm_cargo(w.cargo.as_str().into());
            app.set_wm_estamento(w.estamento.as_str().into());
            app.set_wm_category(w.category.as_str().into());
            app.set_wm_group(w.salary_group.as_str().into());
            app.set_wm_vinculo(w.vinculo.as_str().into());
            app.set_wm_salary(core::format_cents(w.basic_cents).into());
            app.set_wm_sen_years(w.seniority_years.to_string().into());
            app.set_wm_seniority(core::format_cents(w.seniority_cents).into());
            app.set_wm_night(core::format_cents(w.special_conditions_cents).into());
            app.set_wm_sium(core::format_cents(w.sium_cents).into());
            app.set_wm_maestria(core::format_cents(w.maestria_cents).into());
            app.set_wm_doc(core::format_cents(w.teaching_cat_cents).into());
            app.set_wm_as_doc(core::format_cents(w.as_doc_cents).into());
            app.set_wm_pac_hosp(core::format_cents(w.hospitalized_patients_cents).into());
            app.set_wm_c_espc(core::format_cents(w.c_espc_cents).into());
            app.set_wm_g_elec(core::format_cents(w.g_elec_cents).into());
            app.set_wm_ptes_hosp(core::format_cents(w.ptes_hosp_cents).into());
            app.set_wm_guayabo(core::format_cents(w.guayabo_cents).into());
            app.set_wm_error("".into());
            app.set_worker_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_cancel_worker_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let was_readonly = app.get_worker_modal_readonly();
            state.borrow_mut().editing_plaza = None;
            app.set_worker_modal_open(false);
            app.set_wm_error("".into());
            if !was_readonly {
                show_toast(
                    &app,
                    &timer,
                    "Operación cancelada. No se guardó ningún cambio.",
                    1,
                );
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_worker_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let allowed = st.current_user().is_some_and(core::can_user_edit_workers);
            if !allowed {
                app.set_worker_modal_open(false);
                return;
            }
            let plaza = app.get_wm_plaza().trim().to_string();
            let full_name = app.get_wm_name().trim().to_string();
            let ci = app.get_wm_ci().trim().to_string();
            let cargo = app.get_wm_cargo().trim().to_string();
            let estamento = app.get_wm_estamento().trim().to_string();
            let group = app.get_wm_group().trim().to_uppercase();
            let vinculo = app.get_wm_vinculo().trim().to_string();

            if full_name.is_empty() || cargo.is_empty() || plaza.is_empty() {
                app.set_wm_error("Completa plaza, nombre y cargo.".into());
                return;
            }
            let is_vacant_edit =
                st.editing_plaza.is_some() && full_name.eq_ignore_ascii_case("vacante");
            if !is_vacant_edit && !core::ci_shape_ok(&ci) {
                app.set_wm_error("El CI debe tener exactamente 11 dígitos numéricos.".into());
                return;
            }
            let Some(basic_cents) = core::parse_cents(&app.get_wm_salary()) else {
                app.set_wm_error("Ingresa un salario escala válido (ej. 5200.00).".into());
                return;
            };
            let seniority_years: u16 = app.get_wm_sen_years().trim().parse().unwrap_or(0);
            let seniority_cents = core::parse_cents(&app.get_wm_seniority()).unwrap_or(0);
            let special_conditions_cents = core::parse_cents(&app.get_wm_night()).unwrap_or(0);
            let sium_cents = core::parse_cents(&app.get_wm_sium()).unwrap_or(0);
            let maestria_cents = core::parse_cents(&app.get_wm_maestria()).unwrap_or(0);
            let teaching_cat_cents = core::parse_cents(&app.get_wm_doc()).unwrap_or(0);
            let as_doc_cents = core::parse_cents(&app.get_wm_as_doc()).unwrap_or(0);
            let hospitalized_patients_cents =
                core::parse_cents(&app.get_wm_pac_hosp()).unwrap_or(0);
            let c_espc_cents = core::parse_cents(&app.get_wm_c_espc()).unwrap_or(0);
            let g_elec_cents = core::parse_cents(&app.get_wm_g_elec()).unwrap_or(0);
            let ptes_hosp_cents = core::parse_cents(&app.get_wm_ptes_hosp()).unwrap_or(0);
            let guayabo_cents = core::parse_cents(&app.get_wm_guayabo()).unwrap_or(0);

            let est_clean = if estamento.is_empty() {
                "Médicos".to_string()
            } else {
                estamento
            };
            let cat_clean = category_for_estamento(&est_clean).to_string();
            let grp_clean = if group.is_empty() {
                "XX".to_string()
            } else {
                group
            };
            let link_clean = if vinculo.is_empty() {
                "Plantilla".to_string()
            } else {
                vinculo
            };

            let toast_msg = if let Some(target_plaza) = st.editing_plaza.take() {
                if let Some(w) = st.workers.iter_mut().find(|w| w.plaza == target_plaza) {
                    w.full_name = full_name.clone();
                    w.ci = if is_vacant_edit { String::new() } else { ci };
                    w.cargo = cargo;
                    w.estamento = est_clean;
                    w.category = cat_clean;
                    w.salary_group = grp_clean;
                    w.vinculo = link_clean;
                    w.basic_cents = basic_cents;
                    w.seniority_years = seniority_years;
                    w.seniority_cents = seniority_cents;
                    w.special_conditions_cents = special_conditions_cents;
                    w.sium_cents = sium_cents;
                    w.maestria_cents = maestria_cents;
                    w.teaching_cat_cents = teaching_cat_cents;
                    w.as_doc_cents = as_doc_cents;
                    w.hospitalized_patients_cents = hospitalized_patients_cents;
                    w.c_espc_cents = c_espc_cents;
                    w.g_elec_cents = g_elec_cents;
                    w.ptes_hosp_cents = ptes_hosp_cents;
                    w.guayabo_cents = guayabo_cents;
                    w.vacant = is_vacant_edit;
                }
                st.log_activity(format!("Plaza actualizada: {target_plaza} · {full_name}."));
                format!("Cambios guardados en {target_plaza}.")
            } else {
                st.workers.insert(
                    0,
                    WorkerRecord {
                        period: "2026-02".to_string(),
                        plaza: plaza.clone(),
                        full_name: full_name.clone(),
                        ci,
                        cargo,
                        estamento: est_clean,
                        category: cat_clean,
                        salary_group: grp_clean,
                        vinculo: link_clean,
                        sex: "F",
                        age_bracket: "30–44",
                        basic_cents,
                        seniority_years,
                        seniority_cents,
                        special_conditions_cents,
                        sium_cents,
                        maestria_cents,
                        teaching_cat_cents,
                        as_doc_cents,
                        hospitalized_patients_cents,
                        c_espc_cents,
                        g_elec_cents,
                        ptes_hosp_cents,
                        guayabo_cents,
                        reported_total_cents: None,
                        vacant: false,
                        in_mission: false,
                    },
                );
                st.log_activity(format!("Alta registrada: {plaza} · {full_name}."));
                st.active_page = NavPage::Plantilla;
                st.filter.clear();
                app.set_active_page(NavPage::Plantilla as i32);
                format!("Trabajador {full_name} guardado en {plaza}.")
            };

            app.set_worker_modal_open(false);
            sync_dashboard(&app, &st);
            sync_workers(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
            show_toast(&app, &timer, &toast_msg, 4);
        });
    }

    // Auditoría: filtro, aplicar corrección con confirmación, ignorar y deshacer
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_audit_filter_changed(move |mode| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.audit_filter = mode;
            sync_audit(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_request_resolve_audit(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(item) = st.audit.iter().find(|a| a.id == id as usize) {
                let title = item.title.clone();
                let plaza = item.plaza.clone();
                let actual = item.actual_value.clone();
                let suggested = item.suggested_value.clone();
                let action = item.fix_label.clone();
                st.pending_resolve_id = Some(id as usize);
                app.set_audit_confirm_id(id);
                app.set_audit_confirm_title(format!("{title} ({plaza})").into());
                let msg = format!(
                    "Se cambiará «{actual}» → «{suggested}». Podrás revertirlo con «Deshacer»."
                );
                app.set_audit_confirm_text(msg.into());
                app.set_audit_confirm_action(action.into());
                app.set_audit_confirm_open(true);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_confirm_resolve_audit(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let target_id = st.pending_resolve_id.take();
            app.set_audit_confirm_open(false);
            if let Some(id) = target_id {
                let idx = st.audit.iter().position(|a| a.id == id);
                if let Some(i) = idx {
                    let mut item = st.audit[i].clone();
                    core::apply_audit_fix(&mut st.workers, &mut item);
                    let desc = format!("{} ({})", item.title, item.plaza);
                    st.audit[i] = item;
                    st.log_activity(format!("Corrección aplicada: {desc}."));
                    sync_dashboard(&app, &st);
                    sync_workers(&app, &st);
                    sync_audit(&app, &st);
                    sync_users_and_activity(&app, &st);
                    sync_import_export(&app, &st);
                    show_toast(
                        &app,
                        &timer,
                        &format!("Corregido: {desc}. Usa «Deshacer» para revertir."),
                        4,
                    );
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_request_ignore_audit(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let found = st
                .audit
                .iter()
                .find(|a| a.id == id as usize)
                .map(|a| (a.title.clone(), a.plaza.clone()));
            if let Some((title, plaza)) = found {
                st.pending_ignore_id = Some(id as usize);
                app.set_audit_ignore_title(format!("Ignorar: {title} ({plaza})").into());
                app.set_audit_ignore_reason("".into());
                app.set_audit_ignore_error("".into());
                app.set_audit_ignore_open(true);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_confirm_ignore_audit(move || {
            let Some(app) = weak.upgrade() else { return };
            let reason = app.get_audit_ignore_reason().trim().to_string();
            if reason.is_empty() {
                app.set_audit_ignore_error("Escribe un motivo para ignorar esta alerta.".into());
                return;
            }
            let mut st = state.borrow_mut();
            let target_id = st.pending_ignore_id.take();
            app.set_audit_ignore_open(false);
            let mut label = None;
            if let Some(id) = target_id {
                if let Some(item) = st.audit.iter_mut().find(|a| a.id == id) {
                    item.ignored = true;
                    item.ignore_reason = reason.clone();
                    label = Some(format!("{} ({})", item.title, item.plaza));
                }
            }
            if let Some(desc) = label {
                st.log_activity(format!("Alerta ignorada: {desc} · Motivo: {reason}."));
                sync_dashboard(&app, &st);
                sync_workers(&app, &st);
                sync_audit(&app, &st);
                sync_users_and_activity(&app, &st);
                sync_import_export(&app, &st);
                show_toast(&app, &timer, &format!("Alerta ignorada: {desc}."), 1);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_undo_audit(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let idx = st.audit.iter().position(|a| a.id == id as usize);
            if let Some(i) = idx {
                let mut item = st.audit[i].clone();
                core::undo_audit_change(&mut st.workers, &mut item);
                let desc = format!("{} ({})", item.title, item.plaza);
                st.audit[i] = item;
                st.log_activity(format!("Cambio revertido en alerta: {desc}."));
                sync_dashboard(&app, &st);
                sync_workers(&app, &st);
                sync_audit(&app, &st);
                sync_users_and_activity(&app, &st);
                sync_import_export(&app, &st);
                show_toast(&app, &timer, &format!("Alerta reactivada: {desc}."), 1);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_jump_to_plaza(move |plaza: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.clear();
            st.filter.query = plaza.to_string();
            st.active_page = NavPage::Plantilla;
            app.set_active_page(NavPage::Plantilla as i32);
            sync_workers(&app, &st);
        });
    }

    // Escalas IV–XXV
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_scale_search_changed(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.scale_search = val.to_string();
            sync_scales(&app, &st);
        });
    }

    // Exportación con diálogo nativo (Excel CSV/TSV, plantilla limpia y lista de errores)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_export_demo_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let (allowed, workers_snapshot) = {
                let st = state.borrow();
                let ok = st.current_user().is_some_and(core::can_user_export);
                (ok, st.workers.clone())
            };
            if !allowed {
                show_toast(
                    &app,
                    &timer,
                    "No tienes permiso para exportar. Pide acceso al administrador.",
                    2,
                );
                return;
            }
            let Some(path) = core::save_export_file_dialog(
                "RH-Salud-Febrero-2026.csv",
                "Exportar nómina como Excel",
            ) else {
                show_toast(&app, &timer, "Exportación cancelada.", 1);
                return;
            };
            match core::export_workers_to_path(&path, &workers_snapshot) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_export_path = path_str.clone();
                    st.log_activity("Exportación demo guardada (esquema fijo completo).");
                    app.set_last_export_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(&app, &timer, &format!("Archivo guardado: {path_str}"), 4);
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_download_template_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let allowed = state
                .borrow()
                .current_user()
                .is_some_and(core::can_user_export);
            if !allowed {
                show_toast(&app, &timer, "No tienes permiso para exportar.", 2);
                return;
            }
            let Some(path) = core::save_export_file_dialog(
                "RH-Salud-plantilla-limpia.csv",
                "Guardar plantilla limpia",
            ) else {
                show_toast(&app, &timer, "Guardado de plantilla cancelado.", 1);
                return;
            };
            match core::export_template_to_path(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_template_path = path_str.clone();
                    st.log_activity("Plantilla limpia del esquema fijo guardada.");
                    app.set_last_template_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(&app, &timer, &format!("Plantilla guardada: {path_str}"), 4);
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_export_errors_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let (allowed, audit_snapshot) = {
                let st = state.borrow();
                let ok = st.current_user().is_some_and(core::can_user_export);
                (ok, st.audit.clone())
            };
            if !allowed {
                show_toast(&app, &timer, "No tienes permiso para exportar.", 2);
                return;
            }
            let Some(path) = core::save_export_file_dialog(
                "RH-Salud-errores-Febrero-2026.csv",
                "Exportar lista de errores",
            ) else {
                show_toast(&app, &timer, "Exportación de errores cancelada.", 1);
                return;
            };
            match core::export_errors_to_path(&path, &audit_snapshot) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_errors_export_path = path_str.clone();
                    st.log_activity("Lista de errores de auditoría exportada.");
                    app.set_last_errors_export_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(&app, &timer, &format!("Errores guardados: {path_str}"), 4);
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
        });
    }

    // Selección local de archivo Excel / CSV + asistente de mapeo fijo
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_pick_import_file_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = core::pick_import_file_dialog("Abrir Excel o CSV") else {
                show_toast(&app, &timer, "Selección de archivo cancelada.", 1);
                return;
            };
            match core::inspect_import_file(&path) {
                Ok(info) => {
                    let fname = info.file_name.clone();
                    let mut st = state.borrow_mut();
                    st.import_status_text = format!(
                        "Archivo seleccionado localmente: {fname} · Esquema fijo invariable \
                         de 23 columnas (sin subir datos)."
                    );
                    st.import_file = Some(info);
                    st.log_activity(format!("Archivo seleccionado para mapeo: {fname}."));
                    sync_import_export(&app, &st);
                    sync_users_and_activity(&app, &st);
                    show_toast(&app, &timer, &format!("Archivo cargado: {fname}"), 4);
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_clear_import_file_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.import_file = None;
            st.import_status_text = format!(
                "Snapshot activo: {ACTIVE_MONTH} · 47 plazas mapeadas al esquema fijo \
                 (sin archivo Excel cargado)."
            );
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_simulate_import_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let stats = core::compute_dashboard_stats(&st.workers, &st.audit);
            let msg = format!(
                "Validación simulada ({ACTIVE_MONTH}): {} filas mapeadas al esquema fijo \
                 · {} err. · {} avisos.",
                stats.total_plazas, stats.active_errors, stats.active_warnings
            );
            st.import_status_text = msg.clone();
            st.log_activity("Simulación de importación Excel validada contra el esquema fijo.");
            sync_import_export(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(&app, &timer, &msg, 1);
        });
    }

    // Permiso «Permitir exportar» por usuario lector
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_toggle_user_export(move |username: SharedString, allowed: bool| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let is_admin = st.current_user().is_some_and(|u| u.role == Role::Admin);
            if !is_admin {
                return;
            }
            if let Some(target) = st
                .users
                .iter_mut()
                .find(|u| u.username == username.as_str() && u.role == Role::Reader)
            {
                target.can_export = allowed;
                let msg = if allowed {
                    format!("Exportación habilitada para «{}».", target.username)
                } else {
                    format!("Exportación deshabilitada para «{}».", target.username)
                };
                st.log_activity(msg.clone());
                sync_users_and_activity(&app, &st);
                show_toast(&app, &timer, &msg, 1);
            }
        });
    }

    // Ajustes de apariencia (persistentes entre arranques)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_set_theme_mode(move |mode| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.theme = ThemeMode::from_index(mode);
            let key = st.prefs.theme.as_key();
            persist_prefs(&app, &timer, &mut st, &format!("Tema cambiado a {key}."));
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_set_accent_preset(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.accent = AccentPreset::from_index(idx);
            if st.prefs.accent == AccentPreset::System {
                st.system_accent = core::read_system_accent_rgb();
            }
            let lbl = st.prefs.accent.label();
            persist_prefs(&app, &timer, &mut st, &format!("Acento cambiado a {lbl}."));
            show_toast(&app, &timer, &format!("Acento aplicado: {lbl}."), 1);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_set_density(move |compact| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.density = if compact {
                DensityMode::Compact
            } else {
                DensityMode::Comfortable
            };
            let lbl = st.prefs.density.as_key();
            persist_prefs(&app, &timer, &mut st, &format!("Densidad: {lbl}."));
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_set_text_scale(move |large| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.text_scale = if large {
                TextScale::Large
            } else {
                TextScale::Normal
            };
            let lbl = st.prefs.text_scale.as_key();
            persist_prefs(&app, &timer, &mut st, &format!("Texto: {lbl}."));
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_set_reduce_transparency(move |reduce| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.prefs.reduce_transparency = reduce;
            let msg = if reduce {
                "Transparencias reducidas (superficies sólidas)."
            } else {
                "Efecto acrílico reactivado."
            };
            persist_prefs(&app, &timer, &mut st, msg);
            show_toast(&app, &timer, msg, 1);
        });
    }

    // Paleta Ctrl+K
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_command_query_changed(move |query: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            sync_commands(&app, &st, &query);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_execute_command(move |target_page, query: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let page = NavPage::from_index(target_page);
            let role = st.current_user().map_or(Role::Reader, |u| u.role);
            if !core::can_access_page(role, page) {
                return;
            }
            app.set_command_open(false);
            if !query.is_empty() {
                st.filter.clear();
                st.filter.query = query.to_string();
            }
            st.active_page = page;
            app.set_active_page(page as i32);
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        ui.on_dismiss_toast(move || {
            if let Some(app) = weak.upgrade() {
                app.set_toast_visible(false);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_close_overlays(move || {
            if let Some(app) = weak.upgrade() {
                let mut st = state.borrow_mut();
                st.editing_plaza = None;
                st.pending_ignore_id = None;
                app.set_command_open(false);
                app.set_worker_modal_open(false);
                app.set_audit_confirm_open(false);
                app.set_audit_ignore_open(false);
                app.set_table_settings_open(false);
                app.set_filter_menu_open(false);
                app.set_shortcuts_open(false);
            }
        });
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::new()));
    let toast_timer = Rc::new(Timer::default());

    ui.set_build_label(build_label().into());
    ui.set_active_month(ACTIVE_MONTH.into());
    ui.set_active_period_code("2026-02".into());
    ui.set_prev_month(PREV_MONTH.into());
    sync_all(&ui, &mut state.borrow_mut());
    wire_callbacks(&ui, &state, &toast_timer);

    // Sigue cambios del acento y modo claro/oscuro de Windows en vivo.
    let accent_timer = Timer::default();
    let weak = ui.as_weak();
    let state_poll = Rc::clone(&state);
    accent_timer.start(TimerMode::Repeated, Duration::from_secs(3), move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = state_poll.borrow_mut();
        let current_dark = app.global::<Theme>().get_is_dark();
        let latest = if st.prefs.accent == AccentPreset::System {
            core::read_system_accent_rgb()
        } else {
            st.system_accent
        };
        if latest != st.system_accent || current_dark != st.last_dark_state {
            st.system_accent = latest;
            apply_preferences(&app, &mut st);
        }
    });

    ui.run()
}
