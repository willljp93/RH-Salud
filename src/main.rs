#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use slint::{Color, ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::core::{
    AccentPreset, ActivityEntry, AuditItem, DensityMode, NavPage, PlantillaFilter, Preferences,
    Role, ScaleRow, Severity, TextScale, ThemeMode, UserAccount, WorkerRecord, ACTIVE_MONTH,
    PREV_MONTH,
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
    activity: Vec<ActivityEntry>,
    prefs: Preferences,
    system_accent: Option<(u8, u8, u8)>,
    last_export_path: String,
    pending_resolve_id: Option<usize>,
    activity_seq: usize,
}

impl AppState {
    fn new() -> Self {
        let workers = core::demo_workers();
        let audit = core::demo_audit_items(&workers);
        let scales = core::demo_scales();
        let prefs = core::load_preferences();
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
                action: "Preferencias de apariencia restauradas.".to_string(),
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
            activity,
            prefs,
            system_accent,
            last_export_path: String::new(),
            pending_resolve_id: None,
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

fn show_toast(ui: &AppWindow, toast_timer: &Timer, message: &str, tone: i32) {
    ui.set_toast_message(message.into());
    ui.set_toast_tone(tone);
    ui.set_toast_visible(true);
    let weak = ui.as_weak();
    toast_timer.start(TimerMode::SingleShot, Duration::from_secs(4), move || {
        if let Some(app) = weak.upgrade() {
            app.set_toast_visible(false);
        }
    });
}

fn apply_preferences(ui: &AppWindow, state: &AppState) {
    let theme = ui.global::<Theme>();
    theme.set_theme_mode(state.prefs.theme as i32);
    theme.set_accent_index(state.prefs.accent as i32);
    let (r, g, b) = state.prefs.accent.rgb(state.system_accent);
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
    ui.set_kpi_plazas(stats.total_plazas.to_string().into());
    ui.set_kpi_plazas_detail(
        format!(
            "{} cubiertas · {} vacantes",
            stats.covered_plazas, stats.vacant_plazas
        )
        .into(),
    );
    ui.set_kpi_unique(stats.unique_persons.to_string().into());
    ui.set_kpi_unique_detail(
        format!(
            "{} mujeres · {} en misión",
            stats.women_pct_label(),
            stats.in_mission_count
        )
        .into(),
    );
    ui.set_kpi_payroll(core::format_cents(stats.total_payroll_cents).into());
    ui.set_kpi_alerts(stats.active_alerts().to_string().into());
    let err_word = if stats.active_errors == 1 {
        "error"
    } else {
        "errores"
    };
    let warn_word = if stats.active_warnings == 1 {
        "aviso"
    } else {
        "avisos"
    };
    ui.set_kpi_alerts_detail(
        format!(
            "{} {err_word} · {} {warn_word}",
            stats.active_errors, stats.active_warnings
        )
        .into(),
    );
    ui.set_active_error_count(stats.active_errors as i32);
    ui.set_active_warning_count(stats.active_warnings as i32);
    ui.set_resolved_audit_count(state.audit.iter().filter(|a| a.resolved).count() as i32);

    // 1. Por estamento
    let estamentos = [
        "Médicos",
        "Enfermería",
        "Tecnólogos",
        "Servicios",
        "Administrativo",
    ];
    let mut est_counts: HashMap<&str, usize> = HashMap::new();
    for w in &state.workers {
        *est_counts.entry(w.estamento.as_str()).or_insert(0) += 1;
    }
    let est_max = est_counts.values().copied().max().unwrap_or(1).max(1) as f32;
    let est_items: Vec<BarItem> = estamentos
        .iter()
        .enumerate()
        .map(|(i, &name)| {
            let count = est_counts.get(name).copied().unwrap_or(0);
            BarItem {
                label: name.into(),
                value_text: format!("{count} plazas").into(),
                ratio: (count as f32 / est_max).clamp(0.0, 1.0),
                filter_key: name.into(),
                is_accent: i == 0,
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
    let grp_items: Vec<BarItem> = buckets
        .iter()
        .enumerate()
        .map(|(i, &bucket)| {
            let count = grp_counts.get(bucket).copied().unwrap_or(0);
            BarItem {
                label: bucket.into(),
                value_text: format!("{count} plazas").into(),
                ratio: (count as f32 / grp_max).clamp(0.0, 1.0),
                filter_key: bucket.into(),
                is_accent: i >= 2,
            }
        })
        .collect();
    ui.set_chart_group(ModelRc::new(VecModel::from(grp_items)));

    // 3. Desglose de nómina
    let pay_parts = [
        ("Salario básico", stats.basic_total_cents, true),
        ("Antigüedad", stats.seniority_total_cents, false),
        ("Nocturnidad y guardia", stats.night_total_cents, false),
        ("Otros pagos", stats.other_total_cents, false),
    ];
    let pay_max = stats.total_payroll_cents.max(1) as f32;
    let pay_items: Vec<BarItem> = pay_parts
        .iter()
        .map(|&(label, cents, is_accent)| BarItem {
            label: label.into(),
            value_text: core::format_cents(cents).into(),
            ratio: (cents as f32 / pay_max).clamp(0.0, 1.0),
            filter_key: "".into(),
            is_accent,
        })
        .collect();
    ui.set_chart_payroll(ModelRc::new(VecModel::from(pay_items)));

    // 4. Edad y sexo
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
    let rows: Vec<WorkerRow> = state
        .workers
        .iter()
        .filter(|w| state.filter.matches(w))
        .map(|w| WorkerRow {
            plaza: w.plaza.as_str().into(),
            full_name: w.full_name.as_str().into(),
            ci: w.ci.as_str().into(),
            cargo: w.cargo.as_str().into(),
            estamento: w.estamento.as_str().into(),
            salary_group: w.salary_group.as_str().into(),
            status: w.status_label().into(),
            total_label: core::format_cents(w.total_cents()).into(),
            vacant: w.vacant,
            in_mission: w.in_mission,
        })
        .collect();
    ui.set_filtered_workers_count(rows.len() as i32);
    ui.set_workers(ModelRc::new(VecModel::from(rows)));

    ui.set_worker_search(state.filter.query.as_str().into());
    ui.set_worker_status_filter(state.filter.status.as_str().into());

    let mut chips = Vec::new();
    if !state.filter.status.is_empty() {
        chips.push(format!("Estado: {}", state.filter.status));
    }
    if !state.filter.estamento.is_empty() {
        chips.push(format!("Estamento: {}", state.filter.estamento));
    }
    if !state.filter.group_bucket.is_empty() {
        chips.push(format!("Grupo: {}", state.filter.group_bucket));
    }
    if !state.filter.age_bracket.is_empty() {
        chips.push(format!("Edad: {} años", state.filter.age_bracket));
    }
    if !state.filter.query.trim().is_empty() {
        chips.push(format!("Búsqueda: «{}»", state.filter.query.trim()));
    }
    ui.set_has_active_filter(!state.filter.is_empty());
    ui.set_active_filter_summary(chips.join(" · ").into());
}

fn to_audit_row(a: &AuditItem) -> AuditRow {
    AuditRow {
        id: a.id as i32,
        rule: a.rule.as_str().into(),
        severity: a.severity.label().into(),
        is_error: a.severity == Severity::Error,
        plaza: a.plaza.as_str().into(),
        worker_name: a.worker_name.as_str().into(),
        message: a.message.as_str().into(),
        detail: a.detail.as_str().into(),
        resolved: a.resolved,
    }
}

fn sync_audit(ui: &AppWindow, state: &AppState) {
    let rows: Vec<AuditRow> = state
        .audit
        .iter()
        .filter(|a| match state.audit_filter {
            1 => !a.resolved,
            2 => a.resolved,
            _ => true,
        })
        .map(to_audit_row)
        .collect();
    ui.set_audit_items(ModelRc::new(VecModel::from(rows)));
}

fn sync_comparison(ui: &AppWindow) {
    let rows = core::demo_comparison();
    let total_jan: i64 = rows.iter().map(|r| r.jan_payroll_cents).sum();
    let total_feb: i64 = rows.iter().map(|r| r.feb_payroll_cents).sum();
    let delta = total_feb - total_jan;
    let delta_sign = if delta > 0 { "+" } else { "" };
    ui.set_comp_summary_delta(format!("{delta_sign}{}", core::format_cents(delta)).into());
    ui.set_comp_summary_altas("2 altas".into());
    ui.set_comp_summary_bajas("1 baja".into());
    ui.set_comp_summary_net("+1 cubierta".into());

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
}

fn sync_scales(ui: &AppWindow, state: &AppState) {
    let q = state.scale_search.trim().to_lowercase();
    let items: Vec<ScaleItem> = state
        .scales
        .iter()
        .filter(|s| q.is_empty() || s.group.to_lowercase().contains(&q))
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

    let acts: Vec<ActivityRow> = state
        .activity
        .iter()
        .map(|a| ActivityRow {
            timestamp: a.timestamp.as_str().into(),
            actor: a.actor.as_str().into(),
            action: a.action.as_str().into(),
        })
        .collect();
    ui.set_activity_rows(ModelRc::new(VecModel::from(acts)));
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

fn sync_all(ui: &AppWindow, state: &AppState) {
    apply_preferences(ui, state);
    sync_session(ui, state);
    sync_dashboard(ui, state);
    sync_workers(ui, state);
    sync_audit(ui, state);
    sync_comparison(ui);
    sync_scales(ui, state);
    sync_users_and_activity(ui, state);
    ui.set_last_export_path(state.last_export_path.as_str().into());
}

fn persist_prefs(ui: &AppWindow, toast_timer: &Timer, state: &mut AppState, action: &str) {
    apply_preferences(ui, state);
    state.log_activity(action);
    sync_users_and_activity(ui, state);
    if let Err(err) = core::save_preferences(&state.prefs) {
        show_toast(ui, toast_timer, &err, 2);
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
                sync_all(&app, &st);
                show_toast(&app, &timer, &format!("Bienvenido, {display}."), 4);
            } else {
                app.set_login_error(
                    "Credenciales no válidas. Usa admin/admin123 o lector/lector123.".into(),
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
            let target = if as_admin { "admin" } else { "lector" };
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
            sync_all(&app, &st);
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
            app.set_command_open(false);
            app.set_new_worker_open(false);
            app.set_audit_detail_open(false);
            app.set_audit_confirm_open(false);
            app.set_shortcuts_open(false);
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

    // Filtros cruzados desde KPIs o gráficos del Dashboard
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
                "age" => st.filter.age_bracket = value.to_string(),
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

    // Nuevo trabajador (solo admin, alta en blanco con plaza sugerida)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_open_new_worker(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            let allowed = st.current_user().is_some_and(core::can_user_add_worker);
            if !allowed {
                show_toast(
                    &app,
                    &timer,
                    "Solo un administrador puede añadir trabajadores.",
                    2,
                );
                return;
            }
            app.set_nw_plaza(core::suggest_next_plaza(&st.workers).into());
            app.set_nw_name("".into());
            app.set_nw_ci("".into());
            app.set_nw_cargo("".into());
            app.set_nw_estamento("Médicos".into());
            app.set_nw_group("XX".into());
            app.set_nw_salary("".into());
            app.set_nw_error("".into());
            app.set_new_worker_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let timer = Rc::clone(toast_timer);
        ui.on_cancel_new_worker(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_new_worker_open(false);
            app.set_nw_error("".into());
            show_toast(
                &app,
                &timer,
                "Alta cancelada. No se guardó ningún cambio.",
                1,
            );
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_new_worker(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let allowed = st.current_user().is_some_and(core::can_user_add_worker);
            if !allowed {
                app.set_new_worker_open(false);
                return;
            }
            let plaza = app.get_nw_plaza().trim().to_string();
            let full_name = app.get_nw_name().trim().to_string();
            let ci = app.get_nw_ci().trim().to_string();
            let cargo = app.get_nw_cargo().trim().to_string();
            let estamento = app.get_nw_estamento().trim().to_string();
            let group = app.get_nw_group().trim().to_uppercase();
            let salary_raw = app.get_nw_salary().to_string();

            if full_name.is_empty() || cargo.is_empty() || plaza.is_empty() {
                app.set_nw_error("Completa plaza, nombre y cargo.".into());
                return;
            }
            if !core::ci_shape_ok(&ci) {
                app.set_nw_error("El CI debe tener exactamente 11 dígitos numéricos.".into());
                return;
            }
            let Some(basic_cents) = core::parse_cents(&salary_raw) else {
                app.set_nw_error("Ingresa un salario básico válido (ej. 5200.00).".into());
                return;
            };
            let est_clean = if estamento.is_empty() {
                "Médicos".to_string()
            } else {
                estamento
            };
            let grp_clean = if group.is_empty() {
                "XX".to_string()
            } else {
                group
            };

            st.workers.insert(
                0,
                WorkerRecord {
                    plaza: plaza.clone(),
                    full_name: full_name.clone(),
                    ci,
                    cargo,
                    estamento: est_clean,
                    salary_group: grp_clean,
                    sex: "F",
                    age_bracket: "30–44",
                    basic_cents,
                    seniority_cents: 0,
                    night_cents: 0,
                    other_cents: 0,
                    vacant: false,
                    in_mission: false,
                    secondary_plaza: false,
                },
            );
            st.log_activity(format!("Alta registrada: {plaza} · {full_name}."));
            st.active_page = NavPage::Plantilla;
            st.filter.clear();
            app.set_new_worker_open(false);
            app.set_active_page(NavPage::Plantilla as i32);
            sync_dashboard(&app, &st);
            sync_workers(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(
                &app,
                &timer,
                &format!("Trabajador {full_name} guardado en {plaza}."),
                4,
            );
        });
    }

    // Auditoría: filtro, Ver, Resolver (con confirmación) y Deshacer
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
        ui.on_open_audit_detail(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            if let Some(item) = st.audit.iter().find(|a| a.id == id as usize) {
                app.set_selected_audit(to_audit_row(item));
                app.set_audit_detail_open(true);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_request_resolve_audit(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(item) = st.audit.iter().find(|a| a.id == id as usize) {
                let rule = item.rule.clone();
                let plaza = item.plaza.clone();
                st.pending_resolve_id = Some(id as usize);
                app.set_audit_confirm_id(id);
                app.set_audit_confirm_text(
                    format!("¿Marcar como resuelta la alerta «{rule}» ({plaza})?").into(),
                );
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
                let mut label = None;
                if let Some(item) = st.audit.iter_mut().find(|a| a.id == id) {
                    item.resolved = true;
                    label = Some(format!("{} ({})", item.rule, item.plaza));
                }
                if let Some(desc) = label {
                    st.log_activity(format!("Alerta resuelta: {desc}."));
                    sync_dashboard(&app, &st);
                    sync_audit(&app, &st);
                    sync_users_and_activity(&app, &st);
                    show_toast(
                        &app,
                        &timer,
                        &format!("Alerta resuelta: {desc}. Usa «Deshacer» si fue un error."),
                        4,
                    );
                }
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
            let mut label = None;
            if let Some(item) = st.audit.iter_mut().find(|a| a.id == id as usize) {
                item.resolved = false;
                label = Some(format!("{} ({})", item.rule, item.plaza));
            }
            if let Some(desc) = label {
                st.log_activity(format!("Se deshizo resolución de alerta: {desc}."));
                sync_dashboard(&app, &st);
                sync_audit(&app, &st);
                sync_users_and_activity(&app, &st);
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

    // Exportación de demostración
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_export_demo_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let allowed = st.current_user().is_some_and(core::can_user_export);
            if !allowed {
                show_toast(
                    &app,
                    &timer,
                    "No tienes permiso para exportar. Pide acceso al administrador.",
                    2,
                );
                return;
            }
            match core::write_demo_export(&st.workers) {
                Ok(path) => {
                    let path_str = path.display().to_string();
                    st.last_export_path = path_str.clone();
                    st.log_activity("Exportación demo generada (formato tabular).");
                    app.set_last_export_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(
                        &app,
                        &timer,
                        &format!("Exportación demo lista: {path_str}"),
                        4,
                    );
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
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
        ui.on_close_overlays(move || {
            if let Some(app) = weak.upgrade() {
                app.set_command_open(false);
                app.set_new_worker_open(false);
                app.set_audit_detail_open(false);
                app.set_audit_confirm_open(false);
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
    sync_all(&ui, &state.borrow());
    wire_callbacks(&ui, &state, &toast_timer);

    // Sigue cambios del color de acento del sistema Windows en vivo.
    let accent_timer = Timer::default();
    let weak = ui.as_weak();
    let state_poll = Rc::clone(&state);
    accent_timer.start(TimerMode::Repeated, Duration::from_secs(3), move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = state_poll.borrow_mut();
        if st.prefs.accent != AccentPreset::System {
            return;
        }
        let latest = core::read_system_accent_rgb();
        if latest != st.system_accent {
            st.system_accent = latest;
            apply_preferences(&app, &st);
        }
    });

    ui.run()
}
