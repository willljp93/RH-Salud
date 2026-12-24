#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod db;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use slint::{Color, ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::core::{
    AccentPreset, ActivityEntry, AuditItem, CatalogEntry, CatalogKind, ColAlign, DashboardWidget,
    DensityMode, NavPage, PlantillaFilter, Preferences, Role, ScaleRow, SchemaColumnDef,
    SchemaDataType, Severity, SortColumn, TextScale, ThemeMode, UserAccount, WorkerRecord,
    ACTIVE_MONTH, ACTIVE_PERIOD, CATEGORIES, ESTAMENTOS, FIXED_EXCEL_COLUMNS, OLDER_MONTH,
    OLDER_PERIOD, PREV_MONTH, PREV_PERIOD,
};

slint::include_modules!();

struct AppState {
    db: Option<db::Database>,
    users: Vec<UserAccount>,
    current_user: Option<usize>,
    active_page: NavPage,
    workers: Vec<WorkerRecord>,
    closed_snapshots: Vec<core::MonthSnapshot>,
    comp_base_period: String,
    comp_target_period: String,
    audit: Vec<AuditItem>,
    audit_filter: i32,
    audit_severity_filter: i32,
    audit_type_filter: String,
    scales: Vec<ScaleRow>,
    scale_search: String,
    schema_cols: Vec<SchemaColumnDef>,
    editing_schema_key: Option<String>,
    dashboard_widgets: Vec<DashboardWidget>,
    editing_widget_id: Option<usize>,
    collapsed_estamentos: HashSet<String>,
    selected_plazas: HashSet<String>,
    selected_audit_ids: HashSet<usize>,
    selected_users: HashSet<String>,
    selected_scales: HashSet<String>,
    selected_schema_keys: HashSet<String>,
    pending_delete_kind: String,
    pending_delete_key: String,
    pending_delete_require_text: String,
    filter: PlantillaFilter,
    sort_col: SortColumn,
    sort_asc: bool,
    inline_filter_kind: String,
    inline_filter_x: i32,
    editing_plaza: Option<String>,
    editing_username: Option<String>,
    editing_scale_group: Option<String>,
    admin_tab: i32,
    activity: Vec<ActivityEntry>,
    prefs: Preferences,
    system_accent: Option<(u8, u8, u8)>,
    last_dark_state: bool,
    last_export_path: String,
    last_template_path: String,
    last_errors_export_path: String,
    export_scope: i32,
    export_month_from: String,
    export_month_to: String,
    import_file: Option<core::ImportFileSummary>,
    import_preview_open: bool,
    import_errors_expanded: bool,
    import_status_text: String,
    import_year_input: String,
    pending_resolve_id: Option<usize>,
    pending_ignore_id: Option<usize>,
    table_settings_target: i32,
    activity_seq: usize,
    catalog_estamentos: Vec<CatalogEntry>,
    catalog_categorias: Vec<CatalogEntry>,
    catalog_vinculos: Vec<CatalogEntry>,
    catalog_cargos: Vec<CatalogEntry>,
    active_catalog_kind: CatalogKind,
    catalog_search: String,
    editing_catalog_id: Option<i64>,
    wm_picker_kind: String,
    wm_picker_search: String,
    pending_reimport: Option<core::ImportFileSummary>,
    data_origin_label: String,
}

impl AppState {
    fn new() -> Self {
        let seed_workers = core::demo_workers();
        let closed_snapshots = core::build_closed_snapshots(&seed_workers);
        let db = db::Database::open_default().ok();
        if let Some(ref conn) = db {
            let _ = conn.seed_if_empty(&closed_snapshots);
        }

        let workers = db
            .as_ref()
            .and_then(|c| c.load_workers_for_period(ACTIVE_PERIOD).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or(seed_workers);
        let users = db
            .as_ref()
            .and_then(|c| c.load_users().ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(core::demo_users);
        let audit = db
            .as_ref()
            .and_then(|c| c.load_audit().ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| core::demo_audit_items(&workers));
        let scales = db
            .as_ref()
            .and_then(|c| c.load_scales().ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(core::demo_scales);
        let schema_cols = db
            .as_ref()
            .and_then(|c| c.load_schema_columns().ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(core::default_schema_columns);
        let dashboard_widgets = db
            .as_ref()
            .and_then(|c| c.load_dashboard_widgets().ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(core::default_dashboard_widgets);
        let prefs = db
            .as_ref()
            .and_then(db::Database::load_prefs_kv)
            .unwrap_or_else(core::load_preferences);
        let sort_col = SortColumn::from_index(prefs.nomina_sort_col);
        let sort_asc = prefs.nomina_sort_asc;
        let system_accent = core::read_system_accent_rgb();
        let init_msg = format!(
            "Base SQLite lista: {} plazas en {ACTIVE_MONTH}.",
            workers.len()
        );
        let comp_msg =
            format!("Histórico cerrado disponible: {OLDER_MONTH}, {PREV_MONTH} y {ACTIVE_MONTH}.");
        let activity = db
            .as_ref()
            .and_then(|c| c.load_activity(30).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                vec![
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
                ]
            });

        let catalog_estamentos = load_catalog_or_default(&db, CatalogKind::Estamento);
        let catalog_categorias = load_catalog_or_default(&db, CatalogKind::Categoria);
        let catalog_vinculos = load_catalog_or_default(&db, CatalogKind::Vinculo);
        let catalog_cargos = load_catalog_or_default(&db, CatalogKind::Cargo);
        let data_origin_label = db
            .as_ref()
            .and_then(db::Database::get_last_import_meta)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Datos de demostración locales en tu equipo.".to_string());

        Self {
            db,
            users,
            current_user: None,
            active_page: NavPage::Dashboard,
            workers,
            closed_snapshots,
            comp_base_period: PREV_PERIOD.to_string(),
            comp_target_period: ACTIVE_PERIOD.to_string(),
            audit,
            audit_filter: 0,
            audit_severity_filter: 0,
            audit_type_filter: String::new(),
            scales,
            scale_search: String::new(),
            schema_cols,
            editing_schema_key: None,
            dashboard_widgets,
            editing_widget_id: None,
            collapsed_estamentos: HashSet::new(),
            selected_plazas: HashSet::new(),
            selected_audit_ids: HashSet::new(),
            selected_users: HashSet::new(),
            selected_scales: HashSet::new(),
            selected_schema_keys: HashSet::new(),
            pending_delete_kind: String::new(),
            pending_delete_key: String::new(),
            pending_delete_require_text: String::new(),
            filter: PlantillaFilter::default(),
            sort_col,
            sort_asc,
            inline_filter_kind: String::new(),
            inline_filter_x: 0,
            editing_plaza: None,
            editing_username: None,
            editing_scale_group: None,
            admin_tab: 0,
            activity,
            prefs,
            system_accent,
            last_dark_state: false,
            last_export_path: String::new(),
            last_template_path: String::new(),
            last_errors_export_path: String::new(),
            export_scope: 0,
            export_month_from: ACTIVE_PERIOD.to_string(),
            export_month_to: ACTIVE_PERIOD.to_string(),
            import_file: None,
            import_preview_open: false,
            import_errors_expanded: false,
            import_status_text: String::new(),
            import_year_input: "2026".to_string(),
            pending_resolve_id: None,
            pending_ignore_id: None,
            table_settings_target: 0,
            activity_seq: 10,
            catalog_estamentos,
            catalog_categorias,
            catalog_vinculos,
            catalog_cargos,
            active_catalog_kind: CatalogKind::Estamento,
            catalog_search: String::new(),
            editing_catalog_id: None,
            wm_picker_kind: String::new(),
            wm_picker_search: String::new(),
            pending_reimport: None,
            data_origin_label,
        }
    }

    fn catalog_slice(&self, kind: CatalogKind) -> &[CatalogEntry] {
        match kind {
            CatalogKind::Estamento => &self.catalog_estamentos,
            CatalogKind::Categoria => &self.catalog_categorias,
            CatalogKind::Vinculo => &self.catalog_vinculos,
            CatalogKind::Cargo => &self.catalog_cargos,
        }
    }

    fn reload_catalogs(&mut self) {
        self.catalog_estamentos = load_catalog_or_default(&self.db, CatalogKind::Estamento);
        self.catalog_categorias = load_catalog_or_default(&self.db, CatalogKind::Categoria);
        self.catalog_vinculos = load_catalog_or_default(&self.db, CatalogKind::Vinculo);
        self.catalog_cargos = load_catalog_or_default(&self.db, CatalogKind::Cargo);
    }

    fn resolve_catalog_id(&self, kind: CatalogKind, label: &str) -> Option<i64> {
        let needle = label.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        self.catalog_slice(kind)
            .iter()
            .find(|e| e.name.to_lowercase() == needle || e.code.to_lowercase() == needle)
            .map(|e| e.id)
    }

    fn current_user(&self) -> Option<&UserAccount> {
        self.current_user.and_then(|idx| self.users.get(idx))
    }

    fn is_admin(&self) -> bool {
        self.current_user().is_some_and(|u| u.role == Role::Admin)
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

    fn snapshot_for(&self, code: &str) -> (String, &[WorkerRecord]) {
        if code == ACTIVE_PERIOD {
            return (ACTIVE_MONTH.to_string(), &self.workers);
        }
        if let Some(snap) = self.closed_snapshots.iter().find(|s| s.code == code) {
            let label = if snap.closed {
                format!("{} (cerrado)", snap.label)
            } else {
                snap.label.to_string()
            };
            return (label, &snap.workers);
        }
        (ACTIVE_MONTH.to_string(), &self.workers)
    }

    fn log_activity(&mut self, action: impl Into<String>) {
        let mins = self.activity_seq % 60;
        let hours = 8 + (self.activity_seq / 60) % 12;
        self.activity_seq += 3;
        let actor = self.actor_name();
        let text = action.into();
        let ts = format!("{hours:02}:{mins:02}");
        if let Some(ref conn) = self.db {
            let _ = conn.append_activity(&ts, &actor, &text);
        }
        self.activity.insert(
            0,
            ActivityEntry {
                timestamp: ts,
                actor,
                action: text,
            },
        );
        if self.activity.len() > 24 {
            self.activity.truncate(24);
        }
    }

    fn persist_workers_and_audit(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_workers_for_period(ACTIVE_PERIOD, &self.workers);
            let _ = conn.save_audit(&self.audit);
        }
    }

    fn persist_schema(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_schema_columns(&self.schema_cols);
        }
    }

    fn persist_widgets(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_dashboard_widgets(&self.dashboard_widgets);
        }
    }

    fn persist_users(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_users(&self.users);
        }
    }

    fn persist_scales(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_scales(&self.scales);
        }
    }

    fn persist_prefs_kv(&self) {
        if let Some(ref conn) = self.db {
            let _ = conn.save_prefs_kv(&self.prefs);
        }
    }

    fn count_schema_col_data(&self, col_key: &str) -> usize {
        if let Some(ref conn) = self.db {
            let db_cnt = conn.count_extra_values_for_column(col_key).unwrap_or(0);
            if db_cnt > 0 {
                return db_cnt;
            }
        }
        self.workers
            .iter()
            .filter(|w| w.column_money_cents(col_key) != 0)
            .count()
    }
}

fn load_catalog_or_default(db: &Option<db::Database>, kind: CatalogKind) -> Vec<CatalogEntry> {
    db.as_ref()
        .and_then(|c| c.load_catalog(kind).ok())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            core::default_catalog_entries()
                .into_iter()
                .filter(|e| e.kind == kind)
                .collect()
        })
}

fn catalog_kind_from_idx(idx: i32) -> CatalogKind {
    match idx {
        1 => CatalogKind::Categoria,
        2 => CatalogKind::Vinculo,
        3 => CatalogKind::Cargo,
        _ => CatalogKind::Estamento,
    }
}

fn catalog_kind_from_code(code: &str) -> Option<CatalogKind> {
    match code {
        "estamento" => Some(CatalogKind::Estamento),
        "categoria" => Some(CatalogKind::Categoria),
        "vinculo" => Some(CatalogKind::Vinculo),
        "cargo" => Some(CatalogKind::Cargo),
        _ => None,
    }
}

fn extract_source_col_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if let (Some(open), Some(close)) = (trimmed.rfind('('), trimmed.rfind(')')) {
        if close > open + 1 && close + 1 == trimmed.len() {
            return trimmed[open + 1..close].trim().to_string();
        }
    }
    trimmed.to_string()
}

fn recalc_wm_total_preview(ui: &AppWindow) {
    let parts = [
        ui.get_wm_salary(),
        ui.get_wm_seniority(),
        ui.get_wm_night(),
        ui.get_wm_sium(),
        ui.get_wm_maestria(),
        ui.get_wm_doc(),
        ui.get_wm_as_doc(),
        ui.get_wm_pac_hosp(),
        ui.get_wm_c_espc(),
        ui.get_wm_g_elec(),
        ui.get_wm_ptes_hosp(),
        ui.get_wm_guayabo(),
    ];
    let sum: i64 = parts
        .iter()
        .map(|s| core::parse_cents(s).unwrap_or(0))
        .sum();
    ui.set_wm_total_preview(core::format_cents(sum).into());
}

fn sync_data_origin(ui: &AppWindow, state: &AppState) {
    ui.set_data_origin_label(state.data_origin_label.as_str().into());
}

fn sync_catalogs(ui: &AppWindow, state: &AppState) {
    let kind = state.active_catalog_kind;
    let q = state.catalog_search.trim().to_lowercase();
    let rows: Vec<CatalogRow> = state
        .catalog_slice(kind)
        .iter()
        .filter(|e| {
            q.is_empty()
                || e.name.to_lowercase().contains(&q)
                || e.code.to_lowercase().contains(&q)
                || e.match_aliases.to_lowercase().contains(&q)
        })
        .map(|e| CatalogRow {
            id: e.id as i32,
            code: e.code.as_str().into(),
            name: e.name.as_str().into(),
            plaza_prefix: e.plaza_prefix.as_str().into(),
            match_aliases: e.match_aliases.as_str().into(),
            sort_order: e.sort_order,
            active: e.active,
            note: e.note.as_str().into(),
            is_system: e.is_system,
        })
        .collect();
    ui.set_catalog_kind(kind as i32);
    ui.set_catalog_search(state.catalog_search.as_str().into());
    ui.set_catalog_rows(ModelRc::new(VecModel::from(rows)));
}

fn sync_wm_picker(ui: &AppWindow, state: &AppState) {
    let kind_code = state.wm_picker_kind.as_str();
    let q_raw = state.wm_picker_search.trim();
    let q = q_raw.to_lowercase();
    let opts: Vec<SharedString> = if kind_code == "grupo" {
        state
            .scales
            .iter()
            .map(|s| s.group.as_str())
            .filter(|g| q.is_empty() || g.to_lowercase().contains(&q))
            .map(SharedString::from)
            .collect()
    } else if let Some(kind) = catalog_kind_from_code(kind_code) {
        state
            .catalog_slice(kind)
            .iter()
            .filter(|e| e.active)
            .filter(|e| {
                q.is_empty()
                    || e.name.to_lowercase().contains(&q)
                    || e.code.to_lowercase().contains(&q)
            })
            .map(|e| SharedString::from(e.name.as_str()))
            .collect()
    } else {
        Vec::new()
    };
    let exact_exists = opts.iter().any(|o| o.as_str().eq_ignore_ascii_case(q_raw));
    let can_create = state.is_admin()
        && kind_code != "grupo"
        && !kind_code.is_empty()
        && !q_raw.is_empty()
        && !exact_exists;
    ui.set_wm_picker_kind(kind_code.into());
    ui.set_wm_picker_search(state.wm_picker_search.as_str().into());
    ui.set_wm_picker_options(ModelRc::new(VecModel::from(opts)));
    ui.set_wm_picker_can_create(can_create);
}

#[cfg(target_os = "windows")]
fn set_windows_app_id() {
    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }
    let wide: Vec<u16> = "RH.Salud.Desktop.App\0".encode_utf16().collect();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(wide.as_ptr());
    }
}

#[cfg(not(target_os = "windows"))]
fn set_windows_app_id() {}

fn copy_text_to_clipboard(text: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        if let Ok(mut child) = Command::new("clip").stdin(Stdio::piped()).spawn() {
            if let Some(ref mut stdin) = child.stdin {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().is_ok();
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
        false
    }
}

fn pie_palette_color(idx: usize) -> Color {
    match idx % 6 {
        0 => Color::from_rgb_u8(0x0f, 0x76, 0x54),
        1 => Color::from_rgb_u8(0x02, 0x84, 0xc7),
        2 => Color::from_rgb_u8(0x7c, 0x3a, 0xed),
        3 => Color::from_rgb_u8(0xc2, 0x72, 0x0c),
        4 => Color::from_rgb_u8(0x0d, 0x94, 0x88),
        _ => Color::from_rgb_u8(0x64, 0x74, 0x8b),
    }
}

fn build_pie_slices_svg(labels: &[String], values: &[f32]) -> Vec<PieSliceRow> {
    let total: f32 = values.iter().copied().filter(|&v| v > 0.0).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let cx = 100.0_f32;
    let cy = 100.0_f32;
    let r = 82.0_f32;
    let mut angle = -TAU / 4.0;
    let mut out = Vec::new();
    let non_zero: Vec<(usize, &String, f32)> = labels
        .iter()
        .zip(values.iter().copied())
        .enumerate()
        .filter(|(_, (_, v))| *v > 0.0)
        .map(|(i, (l, v))| (i, l, v))
        .collect();
    for (idx, (_, label, val)) in non_zero.iter().enumerate() {
        let frac = val / total;
        let sweep = frac * TAU;
        let end = angle + sweep;
        let path = if non_zero.len() == 1 || frac >= 0.999 {
            format!(
                "M {cx:.1} {top:.1} A {r:.1} {r:.1} 0 1 1 {cx:.1} {bot:.1} \
                 A {r:.1} {r:.1} 0 1 1 {cx:.1} {top:.1} Z",
                top = cy - r,
                bot = cy + r,
            )
        } else {
            let x1 = cx + r * angle.cos();
            let y1 = cy + r * angle.sin();
            let x2 = cx + r * end.cos();
            let y2 = cy + r * end.sin();
            let large = i32::from(sweep > TAU / 2.0);
            format!(
                "M {cx:.1} {cy:.1} L {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 {large} 1 \
                 {x2:.1} {y2:.1} Z"
            )
        };
        let pct = (frac * 100.0).round() as i32;
        out.push(PieSliceRow {
            label: label.as_str().into(),
            value_label: format!("{val:.0} ({pct}%)").into(),
            svg_path: path.into(),
            color: pie_palette_color(idx),
        });
        angle = end;
    }
    out
}

fn build_label() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match option_env!("RH_BUILD_LABEL") {
        Some(label) if !label.trim().is_empty() => {
            format!("RH Salud v{version} · {}", label.trim())
        }
        _ => format!("RH Salud v{version} · build 33 (local)"),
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
    let accent = Color::from_rgb_u8(r, g, b);
    theme.set_accent(accent);
    theme.set_accent_name(state.prefs.accent.label().into());
    theme.set_compact(state.prefs.density == DensityMode::Compact);
    theme.set_large_text(state.prefs.text_scale == TextScale::Large);
    theme.set_reduce_transparency(state.prefs.reduce_transparency);

    // Sincroniza la paleta de SlintPlot con el modo claro/oscuro y acento activo.
    let chart_colors = if is_dark {
        vec![
            accent,
            Color::from_rgb_u8(0x94, 0xa3, 0xb8),
            Color::from_rgb_u8(0xa7, 0x8b, 0xfa),
            Color::from_rgb_u8(0x38, 0xbd, 0xf8),
            Color::from_rgb_u8(0x34, 0xd3, 0x99),
        ]
    } else {
        vec![
            accent,
            Color::from_rgb_u8(0x47, 0x55, 0x69),
            Color::from_rgb_u8(0x7c, 0x3a, 0xed),
            Color::from_rgb_u8(0x02, 0x84, 0xc7),
            Color::from_rgb_u8(0x05, 0x96, 0x69),
        ]
    };
    ui.global::<ChartTheme>()
        .set_colors(ModelRc::new(VecModel::from(chart_colors)));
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
    let stats = core::compute_dashboard_stats_with_schema(
        &state.workers,
        &state.audit,
        &state.schema_cols,
    );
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
    ui.set_kpi_covered_detail(format!("Ver vacantes · {}", stats.coverage_pct_label()).into());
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

    // 1. SlintPlot: personal por estamento (cubiertas vs vacantes, apilado)
    let mut est_counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for w in &state.workers {
        let entry = est_counts.entry(w.estamento.as_str()).or_insert((0, 0));
        if w.vacant {
            entry.1 += 1;
        } else {
            entry.0 += 1;
        }
    }
    let mut est_labels: Vec<SharedString> = Vec::with_capacity(ESTAMENTOS.len());
    let mut est_covered: Vec<f32> = Vec::with_capacity(ESTAMENTOS.len());
    let mut est_vacant: Vec<f32> = Vec::with_capacity(ESTAMENTOS.len());
    for &name in &ESTAMENTOS {
        let (cov, vac) = est_counts.get(name).copied().unwrap_or((0, 0));
        est_labels.push(short_estamento_label(name).into());
        est_covered.push(cov as f32);
        est_vacant.push(vac as f32);
    }
    ui.set_est_labels(ModelRc::new(VecModel::from(est_labels)));
    ui.set_est_covered(ModelRc::new(VecModel::from(est_covered)));
    ui.set_est_vacant(ModelRc::new(VecModel::from(est_vacant)));

    // 2. SlintPlot: plazas por grupo salarial
    let buckets = ["IV–IX", "X–XIV", "XV–XIX", "XX–XXV"];
    let mut grp_counts: HashMap<&str, usize> = HashMap::new();
    for w in &state.workers {
        *grp_counts.entry(w.group_bucket()).or_insert(0) += 1;
    }
    let g_labels: Vec<SharedString> = buckets.iter().map(|&b| b.into()).collect();
    let g_vals: Vec<f32> = buckets
        .iter()
        .map(|&b| grp_counts.get(b).copied().unwrap_or(0) as f32)
        .collect();
    ui.set_group_labels(ModelRc::new(VecModel::from(g_labels)));
    ui.set_group_counts(ModelRc::new(VecModel::from(g_vals)));

    // 3. SlintPlot: desglose de nómina en CUP
    let pay_labels: Vec<SharedString> = ["Básico", "Antigüedad", "Nocturnidad", "Otros pagos"]
        .iter()
        .map(|&s| s.into())
        .collect();
    let pay_values: Vec<f32> = vec![
        stats.basic_total_cents as f32 / 100.0,
        stats.seniority_total_cents as f32 / 100.0,
        stats.night_total_cents as f32 / 100.0,
        stats.other_total_cents as f32 / 100.0,
    ];
    ui.set_pay_labels(ModelRc::new(VecModel::from(pay_labels)));
    ui.set_pay_values(ModelRc::new(VecModel::from(pay_values)));

    // 4. SlintPlot: distribución por edad y sexo
    let dist = core::age_sex_distribution(&state.workers);
    let age_labels: Vec<SharedString> = dist.iter().map(|(b, _, _)| (*b).into()).collect();
    let age_women: Vec<f32> = dist.iter().map(|&(_, f, _)| f as f32).collect();
    let age_men: Vec<f32> = dist.iter().map(|&(_, _, m)| m as f32).collect();
    ui.set_age_labels(ModelRc::new(VecModel::from(age_labels)));
    ui.set_age_women(ModelRc::new(VecModel::from(age_women)));
    ui.set_age_men(ModelRc::new(VecModel::from(age_men)));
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
    let total_sum: i64 = filtered
        .iter()
        .map(|w| w.total_cents_with_schema(&state.schema_cols))
        .sum();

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
            total_label: core::format_cents(w.total_cents_with_schema(&state.schema_cols)).into(),
            vacant: w.vacant,
            in_mission: w.in_mission,
            has_error: err_plazas.contains(w.plaza.as_str()),
        })
        .collect();

    let filtered_owned: Vec<WorkerRecord> = filtered.iter().map(|w| (*w).clone()).collect();
    let group_summaries = core::summarize_estamento_groups(&filtered_owned);
    let mut plantilla_items: Vec<PlantillaListRow> = Vec::new();
    for g in group_summaries {
        let collapsed = state.collapsed_estamentos.contains(&g.estamento);
        plantilla_items.push(PlantillaListRow {
            is_group: true,
            collapsed,
            selected: false,
            group_title: g.estamento.as_str().into(),
            group_counts: format!(
                "{} plazas · {} cub. · {} vac. · {} misión · {} plur.",
                g.plazas, g.covered, g.vacant, g.in_mission, g.pluriempleo
            )
            .into(),
            plaza: "".into(),
            full_name: "".into(),
            ci: "".into(),
            cargo: "".into(),
            estamento: g.estamento.as_str().into(),
            category: "".into(),
            salary_group: "".into(),
            vinculo: "".into(),
            basic_label: "".into(),
            seniority_label: "".into(),
            additionals_label: "".into(),
            total_label: "".into(),
            vacant: false,
            has_error: false,
        });
        if !collapsed {
            for w in filtered.iter().filter(|w| w.estamento == g.estamento) {
                let total_c = w.total_cents_with_schema(&state.schema_cols);
                plantilla_items.push(PlantillaListRow {
                    is_group: false,
                    collapsed: false,
                    selected: state.selected_plazas.contains(&w.plaza),
                    group_title: "".into(),
                    group_counts: "".into(),
                    plaza: w.plaza.as_str().into(),
                    full_name: w.full_name.as_str().into(),
                    ci: w.ci.as_str().into(),
                    cargo: w.cargo.as_str().into(),
                    estamento: w.estamento.as_str().into(),
                    category: w.category.as_str().into(),
                    salary_group: w.salary_group.as_str().into(),
                    vinculo: w.vinculo.as_str().into(),
                    basic_label: core::format_cents(w.basic_cents).into(),
                    seniority_label: core::format_cents(w.seniority_cents).into(),
                    additionals_label: core::format_cents(w.additionals_total_cents()).into(),
                    total_label: core::format_cents(total_c).into(),
                    vacant: w.vacant,
                    has_error: err_plazas.contains(w.plaza.as_str()),
                });
            }
        }
    }

    ui.set_filtered_workers_count(rows.len() as i32);
    ui.set_filtered_basic_sum(core::format_cents(basic_sum).into());
    ui.set_filtered_other_sum(core::format_cents(other_sum).into());
    ui.set_filtered_total_sum(core::format_cents(total_sum).into());
    ui.set_workers(ModelRc::new(VecModel::from(rows)));
    ui.set_plantilla_items(ModelRc::new(VecModel::from(plantilla_items)));
    ui.set_selected_plazas_count(state.selected_plazas.len() as i32);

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
        kind: core::audit_kind_label(&a.rule).into(),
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
    let mut filtered: Vec<&AuditItem> = state
        .audit
        .iter()
        .filter(|a| match state.audit_filter {
            1 => a.is_open(),
            2 => !a.is_open(),
            _ => true,
        })
        .filter(|a| match state.audit_severity_filter {
            1 => a.severity == Severity::Error,
            2 => a.severity == Severity::Warning,
            _ => true,
        })
        .filter(|a| {
            state.audit_type_filter.is_empty()
                || core::audit_kind_label(&a.rule) == state.audit_type_filter
        })
        .collect();
    core::sort_audit(
        &mut filtered,
        &state.workers,
        state.prefs.audit_sort_col,
        state.prefs.audit_sort_asc,
    );
    let rows: Vec<AuditRow> = filtered
        .into_iter()
        .map(|a| to_audit_row(a, &state.workers))
        .collect();
    ui.set_audit_items(ModelRc::new(VecModel::from(rows)));
    ui.set_audit_sort_col(state.prefs.audit_sort_col);
    ui.set_audit_sort_asc(state.prefs.audit_sort_asc);
    ui.set_audit_filter(state.audit_filter);
    ui.set_audit_severity_filter(state.audit_severity_filter);
    ui.set_audit_type_filter(state.audit_type_filter.as_str().into());
    ui.set_audit_open_auto_count(
        state
            .audit
            .iter()
            .filter(|a| a.is_open() && a.severity == Severity::Error)
            .count() as i32,
    );
}

fn sync_comparison(ui: &AppWindow, state: &AppState) {
    let (base_lbl, base_workers) = state.snapshot_for(&state.comp_base_period);
    let (target_lbl, target_workers) = state.snapshot_for(&state.comp_target_period);

    let (mut rows, movements, altas, bajas, base_cov, target_cov) =
        core::compare_snapshots(base_workers, target_workers);
    let total_base: i64 = rows.iter().map(|r| r.jan_payroll_cents).sum();
    let total_target: i64 = rows.iter().map(|r| r.feb_payroll_cents).sum();
    let delta = total_target - total_base;
    let delta_sign = if delta > 0 { "+" } else { "" };
    let net_cov = target_cov as isize - base_cov as isize;
    let net_sign = if net_cov > 0 { "+" } else { "" };

    core::sort_comparison(
        &mut rows,
        state.prefs.comp_sort_col,
        state.prefs.comp_sort_asc,
    );

    ui.set_comp_base_period(state.comp_base_period.as_str().into());
    ui.set_comp_base_label(base_lbl.as_str().into());
    ui.set_comp_target_period(state.comp_target_period.as_str().into());
    ui.set_comp_target_label(target_lbl.as_str().into());
    ui.set_comp_sort_col(state.prefs.comp_sort_col);
    ui.set_comp_sort_asc(state.prefs.comp_sort_asc);
    ui.set_comp_summary_delta(format!("{delta_sign}{}", core::format_cents(delta)).into());
    ui.set_comp_summary_altas(core::plural_es(altas, "alta", "altas").into());
    ui.set_comp_summary_bajas(core::plural_es(bajas, "baja", "bajas").into());
    ui.set_comp_summary_net(format!("{net_sign}{net_cov} cubierta(s)").into());
    ui.set_comp_coverage_detail(format!("{base_cov} cub. → {target_cov} cub.").into());
    ui.set_comp_jan_total(core::format_cents(total_base).into());
    ui.set_comp_feb_total(core::format_cents(total_target).into());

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

    let mov_items: Vec<MovementItem> = movements
        .into_iter()
        .map(|m| {
            let sign = if m.delta_cents > 0 { "+" } else { "" };
            MovementItem {
                kind: m.kind.into(),
                plaza: m.plaza.as_str().into(),
                person: m.person.as_str().into(),
                estamento: m.estamento.as_str().into(),
                detail: m.detail.as_str().into(),
                delta_label: format!("{sign}{}", core::format_cents(m.delta_cents)).into(),
                positive: m.delta_cents > 0,
                negative: m.delta_cents < 0,
            }
        })
        .collect();
    ui.set_movement_rows(ModelRc::new(VecModel::from(mov_items)));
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
    let mut users_ref: Vec<&UserAccount> = state.users.iter().collect();
    core::sort_users(
        &mut users_ref,
        state.prefs.users_sort_col,
        state.prefs.users_sort_asc,
    );
    ui.set_users_sort_col(state.prefs.users_sort_col);
    ui.set_users_sort_asc(state.prefs.users_sort_asc);
    let users: Vec<UserRow> = users_ref
        .into_iter()
        .map(|u| UserRow {
            username: u.username.as_str().into(),
            display_name: u.display_name.as_str().into(),
            role_label: u.role.label().into(),
            is_admin: u.role == Role::Admin,
            can_export: core::can_user_export(u),
            active: u.active,
            selected: state.selected_users.contains(&u.username),
        })
        .collect();
    ui.set_user_rows(ModelRc::new(VecModel::from(users)));
    ui.set_selected_users_count(state.selected_users.len() as i32);
    ui.set_admin_tab(state.admin_tab);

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

fn sync_schema_cols(ui: &AppWindow, state: &AppState) {
    let mut cols: Vec<&SchemaColumnDef> = state.schema_cols.iter().collect();
    let sc = state.prefs.schema_sort_col;
    let asc = state.prefs.schema_sort_asc;
    cols.sort_by(|a, b| {
        let ord = match sc {
            1 => a.display_name.cmp(&b.display_name),
            2 => a.data_type.label().cmp(b.data_type.label()),
            3 => a.excel_source.cmp(&b.excel_source),
            4 => a.visible.cmp(&b.visible),
            5 => a.sum_in_total.cmp(&b.sum_in_total),
            _ => a.sort_order.cmp(&b.sort_order),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
    let rows: Vec<SchemaColRow> = cols
        .iter()
        .map(|c| SchemaColRow {
            key: c.key.as_str().into(),
            display_name: c.display_name.as_str().into(),
            data_type_label: c.data_type.label().into(),
            data_type_code: c.data_type.code().into(),
            note: c.note.as_str().into(),
            sort_order: c.sort_order,
            visible: c.visible,
            sum_in_total: c.sum_in_total,
            excel_source: c.excel_source.as_str().into(),
            is_provisional: c.is_provisional,
            is_system: c.is_system,
            is_locked: c.is_locked,
            required: c.required,
            is_unique: c.is_unique,
            formula_expr: c.formula_expr.as_str().into(),
            catalog_key: c.catalog_key.as_str().into(),
            exportable: c.exportable,
            selected: state.selected_schema_keys.contains(&c.key),
        })
        .collect();
    ui.set_schema_col_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_schema_sort_col(sc);
    ui.set_schema_sort_asc(asc);
    ui.set_selected_schema_count(state.selected_schema_keys.len() as i32);
    let src_opts: Vec<SharedString> = state
        .schema_cols
        .iter()
        .map(|c| format!("{} ({})", c.display_name, c.key).into())
        .collect();
    ui.set_widget_source_options(ModelRc::new(VecModel::from(src_opts)));
}

fn sync_dashboard_widgets(ui: &AppWindow, state: &AppState) {
    let mut widgets: Vec<&DashboardWidget> = state.dashboard_widgets.iter().collect();
    widgets.sort_by_key(|w| (w.sort_order, w.id));
    let defs: Vec<DashboardWidgetDefRow> = widgets
        .iter()
        .map(|w| {
            let kind_lbl = match w.kind.as_str() {
                "bar" => "Barras",
                "pie" => "Pastel",
                "line" => "Línea",
                _ => "KPI",
            };
            let metric_lbl = match w.metric.as_str() {
                "sum" => "Suma",
                "avg" => "Promedio",
                _ => "Conteo",
            };
            DashboardWidgetDefRow {
                id: w.id as i32,
                kind: w.kind.as_str().into(),
                kind_label: kind_lbl.into(),
                title: w.title.as_str().into(),
                source_col: w.source_col.as_str().into(),
                group_by: w.group_by.as_str().into(),
                metric: w.metric.as_str().into(),
                metric_label: metric_lbl.into(),
                visible: w.visible,
            }
        })
        .collect();
    ui.set_dashboard_widget_defs(ModelRc::new(VecModel::from(defs)));

    let mut kpis = Vec::new();
    let mut charts = Vec::new();
    for w in widgets.into_iter().filter(|w| w.visible) {
        if w.kind == "kpi" {
            let val = core::compute_widget_kpi(w, &state.workers, &state.schema_cols);
            let m_lbl = core::human_metric_label(&w.metric);
            let col_lbl = core::human_col_label(&w.source_col, &state.schema_cols);
            let sub = format!("{m_lbl} · {col_lbl}");
            kpis.push(DashboardKpiRow {
                id: w.id as i32,
                title: w.title.as_str().into(),
                value: val.into(),
                subtitle: sub.into(),
            });
        } else {
            let (labels, values) =
                core::compute_widget_series(w, &state.workers, &state.schema_cols);
            let pie_slices = if w.kind == "pie" {
                build_pie_slices_svg(&labels, &values)
            } else {
                Vec::new()
            };
            let total_sum: f32 = values.iter().copied().sum();
            let metric_lbl = core::human_metric_label(&w.metric);
            let group_lbl = core::human_group_label(&w.group_by);
            charts.push(DashboardChartRow {
                id: w.id as i32,
                kind: w.kind.as_str().into(),
                title: w.title.as_str().into(),
                subtitle: format!("Agrupado por {group_lbl} · {metric_lbl}").into(),
                metric_label: metric_lbl.into(),
                total_label: format!("{total_sum:.0}").into(),
                labels: ModelRc::new(VecModel::from(
                    labels
                        .into_iter()
                        .map(SharedString::from)
                        .collect::<Vec<_>>(),
                )),
                values: ModelRc::new(VecModel::from(values)),
                pie_slices: ModelRc::new(VecModel::from(pie_slices)),
            });
        }
    }
    ui.set_custom_kpi_cards(ModelRc::new(VecModel::from(kpis)));
    ui.set_custom_chart_cards(ModelRc::new(VecModel::from(charts)));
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

    ui.set_audit_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .audit_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_users_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .users_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_mapping_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .mapping_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));

    ui.set_nomina_widths(ModelRc::new(VecModel::from(
        state.prefs.nomina_widths.to_vec(),
    )));
    ui.set_comp_widths(ModelRc::new(VecModel::from(
        state.prefs.comp_widths.to_vec(),
    )));
    ui.set_scale_widths(ModelRc::new(VecModel::from(
        state.prefs.scale_widths.to_vec(),
    )));
    ui.set_activity_widths(ModelRc::new(VecModel::from(
        state.prefs.activity_widths.to_vec(),
    )));
    ui.set_audit_widths(ModelRc::new(VecModel::from(
        state.prefs.audit_widths.to_vec(),
    )));
    ui.set_users_widths(ModelRc::new(VecModel::from(
        state.prefs.users_widths.to_vec(),
    )));
    ui.set_mapping_widths(ModelRc::new(VecModel::from(
        state.prefs.mapping_widths.to_vec(),
    )));
    ui.set_schema_align(ModelRc::new(VecModel::from(
        state
            .prefs
            .schema_align
            .iter()
            .map(|a| *a as i32)
            .collect::<Vec<_>>(),
    )));
    ui.set_schema_widths(ModelRc::new(VecModel::from(
        state.prefs.schema_widths.to_vec(),
    )));

    let target = state.table_settings_target;
    let title = match target {
        1 => "Ajustes de tabla — Comparativo",
        2 => "Ajustes de tabla — Escalas IV–XXV",
        3 => "Ajustes de tabla — Actividad",
        4 => "Ajustes de tabla — Auditoría",
        5 => "Ajustes de tabla — Usuarios",
        6 => "Ajustes de tabla — Mapeo de columnas",
        7 => "Ajustes de tabla — Esquema fijo",
        _ => "Ajustes de tabla — Plantilla / Nómina",
    };
    ui.set_table_settings_target(target);
    ui.set_table_settings_title(title.into());

    let rows: Vec<TableSettingRow> = match target {
        1 => {
            let names = [
                "Estamento",
                "Base cub.",
                "Comp. cub.",
                "Nómina base",
                "Nómina comp.",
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
        4 => {
            let names = ["Estado", "Plaza", "Trabajador", "Hallazgo", "Valor actual"];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.audit_align[i] as i32,
                    is_sorted: state.prefs.audit_sort_col == i as i32,
                    sort_asc: state.prefs.audit_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        5 => {
            let names = ["Usuario", "Rol", "Exportar", "Estado"];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.users_align[i] as i32,
                    is_sorted: state.prefs.users_sort_col == i as i32,
                    sort_asc: state.prefs.users_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        6 => {
            let names = [
                "Encabezado Excel",
                "Columna fija BD",
                "Tipo",
                "Col. detectada / función",
                "Estado",
            ];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.mapping_align[i] as i32,
                    is_sorted: state.prefs.mapping_sort_col == i as i32,
                    sort_asc: state.prefs.mapping_sort_asc,
                    can_toggle: false,
                    visible: true,
                    toggle_bit: -1,
                })
                .collect()
        }
        7 => {
            let names = [
                "Orden",
                "Nombre",
                "Tipo",
                "Origen Excel",
                "Visible",
                "Suma total",
            ];
            names
                .iter()
                .enumerate()
                .map(|(i, n)| TableSettingRow {
                    col_index: i as i32,
                    name: (*n).into(),
                    align: state.prefs.schema_align[i] as i32,
                    is_sorted: state.prefs.schema_sort_col == i as i32,
                    sort_asc: state.prefs.schema_sort_asc,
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
                ("Calculado", -1),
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

fn sync_inline_filter(ui: &AppWindow, state: &AppState) {
    let kind = state.inline_filter_kind.as_str();
    if kind.is_empty() {
        ui.set_filter_menu_open(false);
        ui.set_filter_menu_kind("".into());
        return;
    }
    let groups = ["IV–IX", "X–XIV", "XV–XIX", "XX–XXV"];
    let statuses = ["Cubiertas", "Vacantes"];
    let links = ["Plantilla", "Pluriempleo", "Contrato", "Adicionales"];
    let error_opts = ["Solo con errores"];
    let mission_opts = ["Solo en misión"];
    let sev_opts = ["Solo errores", "Solo avisos"];
    let type_opts = ["CI", "Totales", "Escala", "Vínculo"];
    let period_opts = [
        (OLDER_PERIOD, "Dic 2025 (cerrado)"),
        (PREV_PERIOD, "Ene 2026 (cerrado)"),
        (ACTIVE_PERIOD, "Feb 2026 (activo)"),
    ];

    let rows: Vec<FilterOption> = match kind {
        "comp_base" | "comp_target" | "export_from" | "export_to" => {
            let current = match kind {
                "comp_base" => state.comp_base_period.as_str(),
                "comp_target" => state.comp_target_period.as_str(),
                "export_from" => state.export_month_from.as_str(),
                _ => state.export_month_to.as_str(),
            };
            period_opts
                .iter()
                .map(|&(code, label)| FilterOption {
                    label: label.into(),
                    value: code.into(),
                    selected: current == code,
                })
                .collect()
        }
        "audit_severity" => {
            let mut list = vec![FilterOption {
                label: "Todas".into(),
                value: "0".into(),
                selected: state.audit_severity_filter == 0,
            }];
            for (i, &lbl) in sev_opts.iter().enumerate() {
                let code = (i + 1) as i32;
                list.push(FilterOption {
                    label: lbl.into(),
                    value: code.to_string().into(),
                    selected: state.audit_severity_filter == code,
                });
            }
            list
        }
        _ => {
            let (current, options, all_label): (&str, &[&str], &str) = match kind {
                "estamento" => (&state.filter.estamento, &ESTAMENTOS, "Todos"),
                "category" => (&state.filter.category, &CATEGORIES, "Todas"),
                "group" => (&state.filter.group_bucket, &groups, "Todos"),
                "status" => (&state.filter.status, &statuses, "Todas"),
                "errors" => (
                    if state.filter.only_errors {
                        "Solo con errores"
                    } else {
                        ""
                    },
                    &error_opts,
                    "Todas las plazas",
                ),
                "mission" => (
                    if state.filter.only_mission {
                        "Solo en misión"
                    } else {
                        ""
                    },
                    &mission_opts,
                    "Todas las plazas",
                ),
                "audit_type" => (&state.audit_type_filter, &type_opts, "Todos"),
                _ => (&state.filter.vinculo, &links, "Todos"),
            };
            let mut list = Vec::with_capacity(options.len() + 1);
            list.push(FilterOption {
                label: all_label.into(),
                value: "".into(),
                selected: current.is_empty(),
            });
            for &opt in options {
                list.push(FilterOption {
                    label: opt.into(),
                    value: opt.into(),
                    selected: current == opt,
                });
            }
            list
        }
    };

    let title = match kind {
        "estamento" => "Filtrar: Estamento",
        "category" => "Filtrar: Categoría",
        "group" => "Filtrar: Grupo salarial",
        "status" => "Filtrar: Estado",
        "errors" => "Filtrar: Plaza / alertas",
        "mission" => "Filtrar: Misión",
        "audit_severity" => "Gravedad",
        "audit_type" => "Tipo de hallazgo",
        "comp_base" => "Mes base",
        "comp_target" => "Comparar con",
        "export_from" => "Mes inicial",
        "export_to" => "Mes final",
        _ => "Filtrar: Vínculo",
    };

    ui.set_filter_menu_kind(kind.into());
    ui.set_filter_menu_title(title.into());
    ui.set_filter_menu_x(state.inline_filter_x);
    ui.set_filter_menu_options(ModelRc::new(VecModel::from(rows)));
    ui.set_filter_menu_open(true);
}

fn sync_import_export(ui: &AppWindow, state: &AppState) {
    let file_info = state.import_file.as_ref();
    let has_file = file_info.is_some();
    let mut mapping: Vec<SchemaFieldRow> = FIXED_EXCEL_COLUMNS
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let matched = file_info
                .and_then(|s| s.matched_fields.get(i).copied())
                .unwrap_or(false);
            let detected = file_info
                .and_then(|s| s.matched_header_names.get(i))
                .map(String::as_str)
                .unwrap_or("");
            SchemaFieldRow {
                excel_header: f.excel_header.into(),
                db_column: f.db_column.into(),
                data_type: f.data_type.into(),
                role: f.role.into(),
                detected_header: detected.into(),
                matched,
            }
        })
        .collect();
    let m_col = state.prefs.mapping_sort_col;
    let m_asc = state.prefs.mapping_sort_asc;
    mapping.sort_by(|a, b| {
        let ord = match m_col {
            1 => a.db_column.cmp(&b.db_column),
            2 => a.data_type.cmp(&b.data_type),
            3 => a.detected_header.cmp(&b.detected_header),
            4 => a.matched.cmp(&b.matched),
            _ => a.excel_header.cmp(&b.excel_header),
        };
        if m_asc {
            ord
        } else {
            ord.reverse()
        }
    });
    ui.set_mapping_sort_col(m_col);
    ui.set_mapping_sort_asc(m_asc);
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
        let sheet_lbl = if info.sheet_name.is_empty() {
            "Texto tabular".to_string()
        } else {
            format!("Hoja «{}»", info.sheet_name)
        };
        let summary = format!(
            "{sheet_lbl} · año {} · fila encabezados {} · {size_lbl} · {} col. detectadas · \
             {}/23 mapeadas · {} fila(s) estimada(s) · {} plaza(s) leída(s).",
            info.import_year,
            info.header_row,
            info.detected_columns,
            info.matched_columns,
            info.data_rows_estimate,
            info.parsed_workers.len()
        );
        ui.set_import_file_name(info.file_name.as_str().into());
        ui.set_import_file_summary(summary.into());
        ui.set_import_has_file(has_file);
        ui.set_import_matched_count(info.matched_columns as i32);
        ui.set_import_can_apply(!info.parsed_workers.is_empty());
        ui.set_import_preview_plazas(info.parsed_workers.len() as i32);
        ui.set_import_preview_covered(info.covered_count as i32);
        ui.set_import_preview_vacant(info.vacant_count as i32);
        ui.set_import_preview_payroll(core::format_cents(info.total_payroll_cents).into());
        ui.set_import_preview_detected(info.detected_columns as i32);
        ui.set_import_preview_header_row(info.header_row as i32);
        ui.set_import_preview_errors(info.preview_errors as i32);
        ui.set_import_preview_warnings(info.preview_warnings as i32);
        let sheet_rows: Vec<ImportSheetRow> = info
            .sheets
            .iter()
            .enumerate()
            .map(|(idx, sh)| ImportSheetRow {
                index: idx as i32,
                sheet_name: sh.sheet_name.as_str().into(),
                target_label: sh.target_label.as_str().into(),
                needs_year: sh.needs_year,
                selected: sh.selected,
                plazas_count: sh.plazas_count as i32,
                covered_count: sh.covered_count as i32,
                vacant_count: sh.vacant_count as i32,
                total_label: core::format_cents(sh.total_cents).into(),
                diff_count: sh.audit_diff_count as i32,
                separator_summary: sh.separator_summary.as_str().into(),
            })
            .collect();
        let sel_cnt = info.sheets.iter().filter(|s| s.selected).count();
        let diff_sum: usize = info.sheets.iter().map(|s| s.audit_diff_count).sum();
        let sep_note = if info.skipped_separators > 0 {
            format!(
                "Separadores de sección detectados y omitidos: {} (no crean plazas).",
                info.skipped_separators
            )
        } else {
            String::new()
        };
        ui.set_import_sheets(ModelRc::new(VecModel::from(sheet_rows)));
        ui.set_import_selected_count(sel_cnt as i32);
        ui.set_import_needs_year(info.needs_year);
        ui.set_import_year_input(state.import_year_input.as_str().into());
        ui.set_import_total_diff_z(diff_sum as i32);
        ui.set_import_separator_note(sep_note.into());
    } else {
        ui.set_import_file_name("".into());
        ui.set_import_file_summary("".into());
        ui.set_import_has_file(false);
        ui.set_import_matched_count(0);
        ui.set_import_can_apply(false);
        ui.set_import_preview_plazas(0);
        ui.set_import_preview_covered(0);
        ui.set_import_preview_vacant(0);
        ui.set_import_preview_payroll("0.00".into());
        ui.set_import_preview_detected(0);
        ui.set_import_preview_header_row(0);
        ui.set_import_preview_errors(0);
        ui.set_import_preview_warnings(0);
        ui.set_import_sheets(ModelRc::new(VecModel::from(Vec::<ImportSheetRow>::new())));
        ui.set_import_selected_count(0);
        ui.set_import_needs_year(false);
        ui.set_import_year_input(state.import_year_input.as_str().into());
        ui.set_import_total_diff_z(0);
        ui.set_import_separator_note("".into());
    }

    ui.set_import_preview_open(state.import_preview_open);
    ui.set_import_errors_expanded(state.import_errors_expanded);
    ui.set_import_errors_count(errors);
    ui.set_import_warnings_count(warnings);
    ui.set_import_error_rows(ModelRc::new(VecModel::from(err_rows)));
    ui.set_import_status_text(state.import_status_text.as_str().into());
    ui.set_last_export_path(state.last_export_path.as_str().into());
    ui.set_last_template_path(state.last_template_path.as_str().into());
    ui.set_last_errors_export_path(state.last_errors_export_path.as_str().into());
    ui.set_export_scope(state.export_scope);
    ui.set_export_month_from(state.export_month_from.as_str().into());
    ui.set_export_month_to(state.export_month_to.as_str().into());
    ui.set_export_month_from_label(period_label_for(&state.export_month_from).into());
    ui.set_export_month_to_label(period_label_for(&state.export_month_to).into());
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
    sync_dashboard_widgets(ui, state);
    sync_workers(ui, state);
    sync_audit(ui, state);
    sync_comparison(ui, state);
    sync_scales(ui, state);
    sync_schema_cols(ui, state);
    sync_catalogs(ui, state);
    sync_users_and_activity(ui, state);
    sync_table_settings(ui, state);
    sync_import_export(ui, state);
    sync_data_origin(ui, state);
}

fn persist_prefs(ui: &AppWindow, toast_timer: &Timer, state: &mut AppState, action: &str) {
    apply_preferences(ui, state);
    state.persist_prefs_kv();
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

fn period_label_for(code: &str) -> &'static str {
    match code {
        OLDER_PERIOD => OLDER_MONTH,
        PREV_PERIOD => PREV_MONTH,
        _ => ACTIVE_MONTH,
    }
}

fn period_order(code: &str) -> usize {
    match code {
        OLDER_PERIOD => 0,
        PREV_PERIOD => 1,
        _ => 2,
    }
}

fn route_page_target(st: &mut AppState, app: &AppWindow, page: NavPage) {
    match page {
        NavPage::Escalas => {
            st.active_page = NavPage::Usuarios;
            st.admin_tab = 0;
            app.set_admin_tab(0);
            app.set_active_page(NavPage::Usuarios as i32);
        }
        NavPage::ImportarExportar => {
            st.active_page = NavPage::Usuarios;
            st.admin_tab = 3;
            app.set_admin_tab(3);
            app.set_active_page(NavPage::Usuarios as i32);
        }
        other => {
            st.active_page = other;
            app.set_active_page(other as i32);
        }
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
                st.inline_filter_kind.clear();
                st.log_activity(format!("Inició sesión ({}).", role.label()));
                app.set_login_error("".into());
                app.set_login_password("".into());
                sync_all(&app, &mut st);
                app.invoke_focus_shortcuts();
                show_toast(&app, &timer, &format!("Bienvenido, {display}."), 4);
            } else {
                app.set_login_error(
                    "Credenciales no válidas o usuario inactivo. \
                     Usa admin / Admin123! o consulta / Lectura123!."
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
            let found = st
                .users
                .iter()
                .position(|u| u.username == target && u.active);
            let Some(idx) = found else {
                show_toast(&app, &timer, "La cuenta demo está desactivada.", 2);
                return;
            };
            st.current_user = Some(idx);
            st.active_page = NavPage::Dashboard;
            st.inline_filter_kind.clear();
            let role_lbl = st.users[idx].role.label().to_string();
            let name = st.users[idx].display_name.clone();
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
            st.inline_filter_kind.clear();
            st.editing_plaza = None;
            st.editing_username = None;
            st.editing_scale_group = None;
            st.import_preview_open = false;
            app.set_import_preview_open(false);
            app.set_command_open(false);
            app.set_worker_modal_open(false);
            app.set_user_modal_open(false);
            app.set_scale_modal_open(false);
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

    // Navegación con control estricto de permisos (Escalas e Importar/Exportar en Administración)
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
            st.inline_filter_kind.clear();
            app.set_filter_menu_open(false);
            route_page_target(&mut st, &app, page);
        });
    }

    // Filtros cruzados desde KPIs o gráficos SlintPlot
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_filter_plantilla_by(move |kind: SharedString, value: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.clear();
            st.inline_filter_kind.clear();
            app.set_filter_menu_open(false);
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
        ui.on_chart_estamento_clicked(move |idx| {
            if let Some(&name) = ESTAMENTOS.get(idx as usize) {
                let Some(app) = weak.upgrade() else { return };
                let mut st = state.borrow_mut();
                st.filter.clear();
                st.filter.estamento = name.to_string();
                st.active_page = NavPage::Plantilla;
                app.set_active_page(NavPage::Plantilla as i32);
                sync_workers(&app, &st);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_chart_group_clicked(move |idx| {
            let buckets = ["IV–IX", "X–XIV", "XV–XIX", "XX–XXV"];
            if let Some(&b) = buckets.get(idx as usize) {
                let Some(app) = weak.upgrade() else { return };
                let mut st = state.borrow_mut();
                st.filter.clear();
                st.filter.group_bucket = b.to_string();
                st.active_page = NavPage::Plantilla;
                app.set_active_page(NavPage::Plantilla as i32);
                sync_workers(&app, &st);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_chart_age_clicked(move |idx| {
            let brackets = ["< 30", "30–44", "45–59", "60+"];
            if let Some(&b) = brackets.get(idx as usize) {
                let Some(app) = weak.upgrade() else { return };
                let mut st = state.borrow_mut();
                st.filter.clear();
                st.filter.age_bracket = b.to_string();
                st.active_page = NavPage::Plantilla;
                app.set_active_page(NavPage::Plantilla as i32);
                sync_workers(&app, &st);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_clear_plantilla_filters(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.filter.clear();
            st.inline_filter_kind.clear();
            app.set_filter_menu_open(false);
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
        ui.on_open_filter_menu(move |kind: SharedString, x_px: i32| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if st.inline_filter_kind == kind.as_str() {
                st.inline_filter_kind.clear();
            } else {
                st.inline_filter_kind = kind.to_string();
                st.inline_filter_x = x_px.max(0);
            }
            sync_inline_filter(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_apply_filter_option(move |kind: SharedString, value: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let val = value.to_string();
            let ok_period = val == OLDER_PERIOD || val == PREV_PERIOD || val == ACTIVE_PERIOD;
            match kind.as_str() {
                "estamento" => st.filter.estamento = val,
                "category" => st.filter.category = val,
                "group" => st.filter.group_bucket = val,
                "status" => st.filter.status = val,
                "vinculo" => st.filter.vinculo = val,
                "errors" => st.filter.only_errors = !val.is_empty(),
                "mission" => st.filter.only_mission = !val.is_empty(),
                "audit_severity" => {
                    st.audit_severity_filter = val.parse().unwrap_or(0);
                    sync_audit(&app, &st);
                }
                "audit_type" => {
                    st.audit_type_filter = val;
                    sync_audit(&app, &st);
                }
                "comp_base" if ok_period => {
                    st.comp_base_period = val;
                    sync_comparison(&app, &st);
                }
                "comp_target" if ok_period => {
                    st.comp_target_period = val;
                    sync_comparison(&app, &st);
                }
                "export_from" if ok_period => {
                    st.export_month_from = val;
                    if period_order(&st.export_month_from) > period_order(&st.export_month_to) {
                        st.export_month_to = st.export_month_from.clone();
                    }
                    sync_import_export(&app, &st);
                }
                "export_to" if ok_period => {
                    st.export_month_to = val;
                    if period_order(&st.export_month_to) < period_order(&st.export_month_from) {
                        st.export_month_from = st.export_month_to.clone();
                    }
                    sync_import_export(&app, &st);
                }
                _ => {}
            }
            st.inline_filter_kind.clear();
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

    // Ordenación y redimensionado de columnas (persistente)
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

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_audit_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 4);
            if st.prefs.audit_sort_col == c {
                st.prefs.audit_sort_asc = !st.prefs.audit_sort_asc;
            } else {
                st.prefs.audit_sort_col = c;
                st.prefs.audit_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_audit(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_users_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 3);
            if st.prefs.users_sort_col == c {
                st.prefs.users_sort_asc = !st.prefs.users_sort_asc;
            } else {
                st.prefs.users_sort_col = c;
                st.prefs.users_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_users_and_activity(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_mapping_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 4);
            if st.prefs.mapping_sort_col == c {
                st.prefs.mapping_sort_asc = !st.prefs.mapping_sort_asc;
            } else {
                st.prefs.mapping_sort_col = c;
                st.prefs.mapping_sort_asc = true;
            }
            let _ = core::save_preferences(&st.prefs);
            sync_import_export(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_col_width(move |table_idx, col_idx, width_px| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let w = width_px.clamp(42, 640);
            let ci = col_idx.max(0) as usize;
            let widths = match table_idx {
                1 => &mut st.prefs.comp_widths[..],
                2 => &mut st.prefs.scale_widths[..],
                3 => &mut st.prefs.activity_widths[..],
                4 => &mut st.prefs.audit_widths[..],
                5 => &mut st.prefs.users_widths[..],
                6 => &mut st.prefs.mapping_widths[..],
                7 => &mut st.prefs.schema_widths[..],
                _ => &mut st.prefs.nomina_widths[..],
            };
            if let Some(slot) = widths.get_mut(ci) {
                *slot = w;
            }
            st.persist_prefs_kv();
            let _ = core::save_preferences(&st.prefs);
            sync_table_settings(&app, &st);
        });
    }

    // Selectores de mes base y mes a comparar (Comparativo)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_comp_base(move |code: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = code.to_string();
            if c == OLDER_PERIOD || c == PREV_PERIOD || c == ACTIVE_PERIOD {
                st.comp_base_period = c;
                sync_comparison(&app, &st);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_comp_target(move |code: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = code.to_string();
            if c == OLDER_PERIOD || c == PREV_PERIOD || c == ACTIVE_PERIOD {
                st.comp_target_period = c;
                sync_comparison(&app, &st);
            }
        });
    }

    // Ajustes de tabla (tuerca)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_table_settings(move |table_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.table_settings_target = table_idx.clamp(0, 7);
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
            let aligns = match table_idx {
                1 => &mut st.prefs.comp_align[..],
                2 => &mut st.prefs.scale_align[..],
                3 => &mut st.prefs.activity_align[..],
                4 => &mut st.prefs.audit_align[..],
                5 => &mut st.prefs.users_align[..],
                6 => &mut st.prefs.mapping_align[..],
                7 => &mut st.prefs.schema_align[..],
                _ => &mut st.prefs.nomina_align[..],
            };
            if let Some(slot) = aligns.get_mut(ci) {
                *slot = align;
            }
            st.persist_prefs_kv();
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
                st.persist_prefs_kv();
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
            st.persist_prefs_kv();
            let _ = core::save_preferences(&st.prefs);
            sync_workers(&app, &st);
            sync_audit(&app, &st);
            sync_comparison(&app, &st);
            sync_scales(&app, &st);
            sync_schema_cols(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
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
            if !st.current_user().is_some_and(core::can_user_edit_workers) {
                show_toast(
                    &app,
                    &timer,
                    "Solo un administrador puede añadir trabajadores.",
                    2,
                );
                return;
            }
            st.editing_plaza = None;
            st.wm_picker_kind.clear();
            st.wm_picker_search.clear();
            app.set_worker_modal_editing(false);
            app.set_worker_modal_readonly(false);
            app.set_wm_title("Nuevo trabajador".into());
            app.set_wm_plaza(core::suggest_next_plaza(&st.workers, "Médicos").into());
            app.set_wm_name("".into());
            app.set_wm_ci("".into());
            app.set_wm_cargo("".into());
            app.set_wm_estamento("".into());
            app.set_wm_category("".into());
            app.set_wm_group("".into());
            app.set_wm_vinculo("".into());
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
            app.set_wm_total_preview("0.00".into());
            app.set_wm_error("".into());
            sync_wm_picker(&app, &st);
            app.set_worker_modal_open(true);
        });
    }

    // Modal: Ver (solo lectura real) / Editar trabajador existente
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
            st.wm_picker_kind.clear();
            st.wm_picker_search.clear();
            app.set_worker_modal_editing(true);
            app.set_worker_modal_readonly(!can_edit);
            let title = if can_edit {
                format!("Editar plaza {}", w.plaza)
            } else {
                format!("Ficha de plaza {} (solo lectura)", w.plaza)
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
            let tot = w.total_cents_with_schema(&st.schema_cols);
            app.set_wm_total_preview(core::format_cents(tot).into());
            app.set_wm_error("".into());
            sync_wm_picker(&app, &st);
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
            {
                let mut st = state.borrow_mut();
                st.editing_plaza = None;
                st.wm_picker_kind.clear();
                st.wm_picker_search.clear();
                sync_wm_picker(&app, &st);
            }
            app.set_worker_modal_open(false);
            app.set_wm_error("".into());
            if !was_readonly {
                show_toast(&app, &timer, "Cambios descartados.", 1);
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
            if !st.current_user().is_some_and(core::can_user_edit_workers) {
                app.set_worker_modal_open(false);
                return;
            }
            let plaza = app.get_wm_plaza().trim().to_string();
            let full_name = app.get_wm_name().trim().to_string();
            let ci = app.get_wm_ci().trim().to_string();
            let cargo = app.get_wm_cargo().trim().to_string();
            let estamento = app.get_wm_estamento().trim().to_string();
            let category = app.get_wm_category().trim().to_string();
            let group = app.get_wm_group().trim().to_uppercase();
            let vinculo = app.get_wm_vinculo().trim().to_string();

            if full_name.is_empty() || cargo.is_empty() || plaza.is_empty() {
                app.set_wm_error("Completa plaza, nombre y cargo.".into());
                return;
            }
            if estamento.is_empty() {
                app.set_wm_error("Selecciona un estamento del catálogo.".into());
                return;
            }
            if group.is_empty() {
                app.set_wm_error("Selecciona un grupo salarial (IV–XXV).".into());
                return;
            }
            let is_vacant_edit =
                st.editing_plaza.is_some() && full_name.eq_ignore_ascii_case("vacante");
            if !is_vacant_edit && !ci.is_empty() && !core::ci_shape_ok(&ci) {
                app.set_wm_error("El CI debe tener exactamente 11 dígitos numéricos.".into());
                return;
            }
            if !is_vacant_edit && ci.is_empty() {
                app.set_wm_error("El CI (11 dígitos) es obligatorio en plazas cubiertas.".into());
                return;
            }
            let editing_key = st.editing_plaza.clone();
            let dup_plaza = st.workers.iter().any(|w| {
                w.plaza.eq_ignore_ascii_case(&plaza) && Some(&w.plaza) != editing_key.as_ref()
            });
            if dup_plaza {
                app.set_wm_error(format!("La plaza «{plaza}» ya existe en el mes activo.").into());
                return;
            }
            if !is_vacant_edit && !ci.is_empty() {
                let dup_ci = st
                    .workers
                    .iter()
                    .any(|w| !w.vacant && w.ci == ci && Some(&w.plaza) != editing_key.as_ref());
                if dup_ci {
                    app.set_wm_error(
                        format!("El CI {ci} ya está asignado a otra plaza activa.").into(),
                    );
                    return;
                }
            }
            let Some(basic_cents) = core::parse_cents(&app.get_wm_salary()) else {
                app.set_wm_error("Ingresa un salario escala válido (ej. 5200.00).".into());
                return;
            };
            if basic_cents <= 0 {
                app.set_wm_error("El salario escala debe ser mayor que 0.".into());
                return;
            }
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

            let cat_clean = if category.is_empty() {
                category_for_estamento(&estamento).to_string()
            } else {
                category
            };
            let link_clean = if vinculo.is_empty() {
                "Plantilla".to_string()
            } else {
                vinculo
            };
            let estamento_id = st.resolve_catalog_id(CatalogKind::Estamento, &estamento);
            let category_id = st.resolve_catalog_id(CatalogKind::Categoria, &cat_clean);
            let vinculo_id = st.resolve_catalog_id(CatalogKind::Vinculo, &link_clean);
            let cargo_id = st.resolve_catalog_id(CatalogKind::Cargo, &cargo);

            let toast_msg = if let Some(target_plaza) = st.editing_plaza.take() {
                if let Some(w) = st.workers.iter_mut().find(|w| w.plaza == target_plaza) {
                    w.plaza = plaza.clone();
                    w.full_name = full_name.clone();
                    w.ci = if is_vacant_edit { String::new() } else { ci };
                    w.cargo = cargo;
                    w.estamento = estamento;
                    w.category = cat_clean;
                    w.salary_group = group;
                    w.vinculo = link_clean;
                    w.estamento_id = estamento_id;
                    w.category_id = category_id;
                    w.vinculo_id = vinculo_id;
                    w.cargo_id = cargo_id;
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
                    w.reported_total_cents = None;
                    w.vacant = is_vacant_edit;
                }
                st.log_activity(format!("Plaza actualizada: {plaza} · {full_name}."));
                format!("Cambios guardados en {plaza}.")
            } else {
                st.workers.insert(
                    0,
                    WorkerRecord {
                        period: ACTIVE_PERIOD.to_string(),
                        plaza: plaza.clone(),
                        full_name: full_name.clone(),
                        ci,
                        cargo,
                        estamento,
                        category: cat_clean,
                        salary_group: group,
                        vinculo: link_clean,
                        estamento_id,
                        category_id,
                        vinculo_id,
                        cargo_id,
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
                        extra_cents: HashMap::new(),
                    },
                );
                st.log_activity(format!("Alta registrada: {plaza} · {full_name}."));
                st.active_page = NavPage::Plantilla;
                st.filter.clear();
                app.set_active_page(NavPage::Plantilla as i32);
                format!("Trabajador {full_name} guardado en {plaza}.")
            };

            st.wm_picker_kind.clear();
            st.wm_picker_search.clear();
            sync_wm_picker(&app, &st);
            let updated_audit = core::rebuild_audit_items(&st.workers, &st.audit);
            st.audit = updated_audit;
            st.persist_workers_and_audit();
            app.set_worker_modal_open(false);
            sync_dashboard(&app, &st);
            sync_dashboard_widgets(&app, &st);
            sync_workers(&app, &st);
            sync_audit(&app, &st);
            sync_comparison(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
            show_toast(&app, &timer, &toast_msg, 4);
        });
    }

    // Auditoría: filtros por estado, gravedad, tipo y acciones (admin)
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
        ui.on_audit_severity_changed(move |sev| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.audit_severity_filter = sev;
            sync_audit(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_audit_type_changed(move |kind: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.audit_type_filter = kind.to_string();
            sync_audit(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_recalc_audit(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let next = core::rebuild_audit_items(&st.workers, &st.audit);
            let open_cnt = next.iter().filter(|a| a.is_open()).count();
            st.audit = next;
            st.persist_workers_and_audit();
            st.log_activity(format!(
                "Auditoría recalculada: {open_cnt} alerta(s) activa(s)."
            ));
            sync_dashboard(&app, &st);
            sync_workers(&app, &st);
            sync_audit(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
            show_toast(
                &app,
                &timer,
                &format!("Auditoría actualizada: {open_cnt} alerta(s) activa(s)."),
                1,
            );
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_batch_resolve_audit(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let ids: Vec<usize> = st
                .audit
                .iter()
                .filter(|a| a.is_open() && a.severity == Severity::Error)
                .map(|a| a.id)
                .collect();
            let mut fixed = 0usize;
            for id in ids {
                if let Some(pos) = st.audit.iter().position(|a| a.id == id) {
                    let mut item = st.audit[pos].clone();
                    core::apply_audit_fix(&mut st.workers, &mut item);
                    st.audit[pos] = item;
                    fixed += 1;
                }
            }
            if fixed == 0 {
                show_toast(&app, &timer, "No hay errores automáticos pendientes.", 1);
                return;
            }
            st.persist_workers_and_audit();
            st.log_activity(format!("Corrección en lote aplicada: {fixed} error(es)."));
            sync_dashboard(&app, &st);
            sync_dashboard_widgets(&app, &st);
            sync_workers(&app, &st);
            sync_audit(&app, &st);
            sync_comparison(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
            show_toast(
                &app,
                &timer,
                &format!("{fixed} error(es) corregidos automáticamente."),
                4,
            );
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_request_resolve_audit(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let found = st.audit.iter().find(|a| a.id == id as usize).map(|item| {
                (
                    item.title.clone(),
                    item.plaza.clone(),
                    item.actual_value.clone(),
                    item.suggested_value.clone(),
                    item.fix_label.clone(),
                )
            });
            if let Some((title, plaza, actual, suggested, action)) = found {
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
            if !st.is_admin() {
                app.set_audit_confirm_open(false);
                return;
            }
            let target_id = st.pending_resolve_id.take();
            app.set_audit_confirm_open(false);
            if let Some(id) = target_id {
                let idx = st.audit.iter().position(|a| a.id == id);
                if let Some(i) = idx {
                    let mut item = st.audit[i].clone();
                    core::apply_audit_fix(&mut st.workers, &mut item);
                    let desc = format!("{} ({})", item.title, item.plaza);
                    st.audit[i] = item;
                    st.persist_workers_and_audit();
                    st.log_activity(format!("Corrección aplicada: {desc}."));
                    sync_dashboard(&app, &st);
                    sync_dashboard_widgets(&app, &st);
                    sync_workers(&app, &st);
                    sync_audit(&app, &st);
                    sync_comparison(&app, &st);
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
            if !st.is_admin() {
                return;
            }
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
            if !st.is_admin() {
                app.set_audit_ignore_open(false);
                return;
            }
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
                st.persist_workers_and_audit();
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
            if !st.is_admin() {
                return;
            }
            let idx = st.audit.iter().position(|a| a.id == id as usize);
            if let Some(i) = idx {
                let mut item = st.audit[i].clone();
                core::undo_audit_change(&mut st.workers, &mut item);
                let desc = format!("{} ({})", item.title, item.plaza);
                st.audit[i] = item;
                st.persist_workers_and_audit();
                st.log_activity(format!("Cambio revertido en alerta: {desc}."));
                sync_dashboard(&app, &st);
                sync_dashboard_widgets(&app, &st);
                sync_workers(&app, &st);
                sync_audit(&app, &st);
                sync_comparison(&app, &st);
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

    // Administración: pestañas (Usuarios, Escalas IV–XXV, Importar/Exportar, Esquema fijo)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_admin_tab(move |tab| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            st.inline_filter_kind.clear();
            app.set_filter_menu_open(false);
            st.admin_tab = tab.clamp(0, 5);
            app.set_admin_tab(st.admin_tab);
            if st.admin_tab == 5 {
                sync_catalogs(&app, &st);
            }
        });
    }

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

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_edit_scale(move |group: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let found = st
                .scales
                .iter()
                .find(|s| s.group == group.as_str())
                .cloned();
            if let Some(s) = found {
                st.editing_scale_group = Some(s.group.clone());
                app.set_sm_group(s.group.as_str().into());
                app.set_sm_base(core::format_cents(s.base_cents).into());
                app.set_sm_seniority(core::format_cents(s.seniority_cents).into());
                app.set_sm_night(core::format_cents(s.night_cents).into());
                app.set_sm_extra(core::format_cents(s.extra_cents).into());
                app.set_sm_error("".into());
                app.set_scale_modal_open(true);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_scale_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            state.borrow_mut().editing_scale_group = None;
            app.set_scale_modal_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_scale_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                app.set_scale_modal_open(false);
                return;
            }
            let Some(base) = core::parse_cents(&app.get_sm_base()) else {
                app.set_sm_error("Salario básico inválido.".into());
                return;
            };
            let sen = core::parse_cents(&app.get_sm_seniority()).unwrap_or(0);
            let night = core::parse_cents(&app.get_sm_night()).unwrap_or(0);
            let extra = core::parse_cents(&app.get_sm_extra()).unwrap_or(0);
            let Some(grp) = st.editing_scale_group.take() else {
                app.set_scale_modal_open(false);
                return;
            };
            if let Some(s) = st.scales.iter_mut().find(|s| s.group == grp) {
                s.base_cents = base;
                s.seniority_cents = sen;
                s.night_cents = night;
                s.extra_cents = extra;
            }
            let scales_copy = st.scales.clone();
            let touched = core::recalculate_workers_from_scales(&mut st.workers, &scales_copy);
            let next_audit = core::rebuild_audit_items(&st.workers, &st.audit);
            st.audit = next_audit;
            st.persist_scales();
            st.persist_workers_and_audit();
            st.log_activity(format!(
                "Escala {grp} actualizada ({touched} plaza(s) activas recalculadas; \
                 meses cerrados intactos)."
            ));
            app.set_scale_modal_open(false);
            sync_scales(&app, &st);
            sync_dashboard(&app, &st);
            sync_dashboard_widgets(&app, &st);
            sync_workers(&app, &st);
            sync_audit(&app, &st);
            sync_comparison(&app, &st);
            sync_users_and_activity(&app, &st);
            sync_import_export(&app, &st);
            show_toast(
                &app,
                &timer,
                &format!("Escala {grp} guardada ({touched} plazas recalculadas)."),
                4,
            );
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_new_user(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            st.editing_username = None;
            app.set_um_editing(false);
            app.set_um_title("Nuevo usuario".into());
            app.set_um_username("".into());
            app.set_um_display_name("".into());
            app.set_um_password("".into());
            app.set_um_is_admin(false);
            app.set_um_can_export(false);
            app.set_um_active(true);
            app.set_um_error("".into());
            app.set_user_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_edit_user(move |username: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let found = st
                .users
                .iter()
                .find(|u| u.username == username.as_str())
                .cloned();
            if let Some(u) = found {
                st.editing_username = Some(u.username.clone());
                app.set_um_editing(true);
                app.set_um_title(format!("Editar @{}", u.username).into());
                app.set_um_username(u.username.as_str().into());
                app.set_um_display_name(u.display_name.as_str().into());
                app.set_um_password("".into());
                app.set_um_is_admin(u.role == Role::Admin);
                app.set_um_can_export(u.can_export);
                app.set_um_active(u.active);
                app.set_um_error("".into());
                app.set_user_modal_open(true);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_user_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            state.borrow_mut().editing_username = None;
            app.set_user_modal_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_user_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                app.set_user_modal_open(false);
                return;
            }
            let uname = app.get_um_username().trim().to_lowercase();
            let dname = app.get_um_display_name().trim().to_string();
            let pass = app.get_um_password().to_string();
            let role = if app.get_um_is_admin() {
                Role::Admin
            } else {
                Role::Reader
            };
            let can_export = app.get_um_can_export() || role == Role::Admin;
            let active = app.get_um_active();

            if uname.is_empty() || dname.is_empty() {
                app.set_um_error("Completa el usuario y el nombre visible.".into());
                return;
            }
            let msg = if let Some(target) = st.editing_username.take() {
                if let Some(u) = st.users.iter_mut().find(|u| u.username == target) {
                    u.display_name = dname;
                    if !pass.trim().is_empty() {
                        u.password_demo = pass;
                    }
                    u.role = role;
                    u.can_export = can_export;
                    u.active = active;
                }
                st.log_activity(format!("Usuario @{target} actualizado."));
                format!("Usuario @{target} guardado.")
            } else {
                if st.users.iter().any(|u| u.username == uname) {
                    app.set_um_error("Ya existe un usuario con ese identificador.".into());
                    return;
                }
                if pass.trim().len() < 4 {
                    app.set_um_error("Ingresa una clave de al menos 4 caracteres.".into());
                    return;
                }
                st.users.push(UserAccount {
                    username: uname.clone(),
                    display_name: dname,
                    password_demo: pass,
                    role,
                    can_export,
                    active,
                });
                st.log_activity(format!("Usuario @{uname} creado ({}).", role.label()));
                format!("Usuario @{uname} creado.")
            };
            st.persist_users();
            app.set_user_modal_open(false);
            sync_users_and_activity(&app, &st);
            sync_session(&app, &st);
            show_toast(&app, &timer, &msg, 4);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_toggle_user_active(move |username: SharedString, active: bool| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let self_name = st.actor_name();
            if username.as_str() == self_name && !active {
                show_toast(&app, &timer, "No puedes desactivar tu propia cuenta.", 2);
                return;
            }
            if let Some(target) = st
                .users
                .iter_mut()
                .find(|u| u.username == username.as_str())
            {
                target.active = active;
                let msg = if active {
                    format!("Usuario @{} activado.", target.username)
                } else {
                    format!("Usuario @{} desactivado.", target.username)
                };
                st.persist_users();
                st.log_activity(msg.clone());
                sync_users_and_activity(&app, &st);
                show_toast(&app, &timer, &msg, 1);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_toggle_user_export(move |username: SharedString, allowed: bool| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            if let Some(target) = st
                .users
                .iter_mut()
                .find(|u| u.username == username.as_str() && u.role == Role::Reader)
            {
                target.can_export = allowed;
                let msg = if allowed {
                    format!("Exportación habilitada para @{}.", target.username)
                } else {
                    format!("Exportación deshabilitada para @{}.", target.username)
                };
                st.persist_users();
                st.log_activity(msg.clone());
                sync_users_and_activity(&app, &st);
                show_toast(&app, &timer, &msg, 1);
            }
        });
    }

    // Exportación real .xlsx con rust_xlsxwriter (mes concreto, rango o todo el año por pestañas)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_export_scope(move |scope| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.export_scope = scope.clamp(0, 2);
            st.inline_filter_kind.clear();
            app.set_filter_menu_open(false);
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_clear_export_banner(move |kind| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            match kind {
                0 => st.last_export_path.clear(),
                1 => st.last_template_path.clear(),
                2 => st.last_errors_export_path.clear(),
                _ => st.import_status_text.clear(),
            }
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_import_errors(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.import_errors_expanded = !st.import_errors_expanded;
            app.set_import_errors_expanded(st.import_errors_expanded);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_export_demo_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let (allowed, sheets, default_name) = {
                let st = state.borrow();
                let ok = st.current_user().is_some_and(core::can_user_export);
                let all_codes = [OLDER_PERIOD, PREV_PERIOD, ACTIVE_PERIOD];
                let chosen: Vec<&str> = match st.export_scope {
                    1 => {
                        let a = period_order(&st.export_month_from);
                        let b = period_order(&st.export_month_to);
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        all_codes[lo..=hi].to_vec()
                    }
                    2 => all_codes.to_vec(),
                    _ => vec![st.export_month_from.as_str()],
                };
                let mut collected: Vec<(String, Vec<WorkerRecord>)> = Vec::new();
                for code in &chosen {
                    let (lbl, ws) = st.snapshot_for(code);
                    collected.push((lbl, ws.to_vec()));
                }
                let fname = match st.export_scope {
                    1 => format!(
                        "RH-Salud-{}_a_{}.xlsx",
                        st.export_month_from, st.export_month_to
                    ),
                    2 => "RH-Salud-Historico-completo.xlsx".to_string(),
                    _ => format!("RH-Salud-{}.xlsx", st.export_month_from),
                };
                (ok, collected, fname)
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
            let Some(path) =
                core::save_export_file_dialog(&default_name, "Exportar nómina como Excel (.xlsx)")
            else {
                show_toast(&app, &timer, "Exportación cancelada.", 1);
                return;
            };
            let refs: Vec<(&str, &[WorkerRecord])> = sheets
                .iter()
                .map(|(name, ws)| (name.as_str(), ws.as_slice()))
                .collect();
            let tab_count = refs.len();
            match core::export_months_to_path(&path, &refs) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_export_path = path_str.clone();
                    st.log_activity(format!(
                        "Nómina exportada en Excel (.xlsx): {tab_count} pestaña(s)."
                    ));
                    app.set_last_export_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(
                        &app,
                        &timer,
                        &format!("Excel guardado ({tab_count} pestaña(s)): {path_str}"),
                        4,
                    );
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
                "RH-Salud-plantilla-limpia.xlsx",
                "Guardar plantilla limpia (.xlsx)",
            ) else {
                show_toast(&app, &timer, "Guardado de plantilla cancelado.", 1);
                return;
            };
            match core::export_template_to_path(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_template_path = path_str.clone();
                    st.log_activity("Plantilla limpia .xlsx del esquema fijo guardada.");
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
                "RH-Salud-errores-Febrero-2026.xlsx",
                "Exportar lista de errores (.xlsx)",
            ) else {
                show_toast(&app, &timer, "Exportación de errores cancelada.", 1);
                return;
            };
            match core::export_errors_to_path(&path, &audit_snapshot) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let mut st = state.borrow_mut();
                    st.last_errors_export_path = path_str.clone();
                    st.log_activity("Lista de errores de auditoría exportada en .xlsx.");
                    app.set_last_errors_export_path(path_str.as_str().into());
                    sync_users_and_activity(&app, &st);
                    show_toast(&app, &timer, &format!("Errores guardados: {path_str}"), 4);
                }
                Err(err) => show_toast(&app, &timer, &err, 2),
            }
        });
    }

    // Importación real con calamine (Excel .xlsx/.xls/.ods y CSV/TSV) + vista previa obligatoria
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_pick_import_file_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            if !state.borrow().is_admin() {
                show_toast(&app, &timer, "Solo un administrador puede importar.", 2);
                return;
            }
            let Some(path) = core::pick_import_file_dialog("Abrir Excel o CSV") else {
                show_toast(&app, &timer, "Selección de archivo cancelada.", 1);
                return;
            };
            match core::inspect_import_file(&path) {
                Ok(info) => {
                    let fname = info.file_name.clone();
                    let rows_cnt = info.parsed_workers.len();
                    let cov = info.covered_count;
                    let vac = info.vacant_count;
                    let payroll = core::format_cents(info.total_payroll_cents);
                    let mut st = state.borrow_mut();
                    st.import_status_text = format!(
                        "Vista previa: {fname} · {rows_cnt} plazas ({cov} cub., {vac} vac.) · \
                         Nómina {payroll} CUP."
                    );
                    st.import_errors_expanded =
                        info.preview_errors > 0 || info.preview_warnings > 0;
                    st.import_file = Some(info);
                    st.import_preview_open = true;
                    st.log_activity(format!("Excel leído para vista previa: {fname}."));
                    sync_import_export(&app, &st);
                    sync_users_and_activity(&app, &st);
                    show_toast(
                        &app,
                        &timer,
                        &format!("{fname}: {rows_cnt} plazas ({cov} cubiertas) listas."),
                        4,
                    );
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
            st.import_preview_open = false;
            st.import_status_text.clear();
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_apply_import_clicked(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let Some(info) = st.import_file.take() else {
                show_toast(&app, &timer, "Selecciona primero un archivo Excel.", 2);
                return;
            };
            if info.parsed_workers.is_empty() && !info.sheets.iter().any(|s| s.selected) {
                show_toast(&app, &timer, "Selecciona al menos una hoja con datos.", 2);
                st.import_file = Some(info);
                return;
            }
            let year_clean = st.import_year_input.trim().to_string();
            let valid_year = year_clean.len() == 4
                && year_clean.starts_with("20")
                && year_clean.chars().all(|c| c.is_ascii_digit());
            if info.needs_year && !valid_year {
                show_toast(
                    &app,
                    &timer,
                    "Indica un año válido de 4 dígitos (ej. 2026).",
                    2,
                );
                st.import_file = Some(info);
                return;
            }
            let fname = info.file_name.clone();
            let mut existing_summary = Vec::new();
            let mut new_total = 0usize;
            if let Some(ref conn) = st.db {
                for sh in &info.sheets {
                    if !sh.selected || sh.workers.is_empty() {
                        continue;
                    }
                    let target_p = if sh.needs_year && valid_year {
                        let mm = sh.target_period.split('-').nth(1).unwrap_or("02");
                        format!("{year_clean}-{mm}")
                    } else {
                        sh.target_period.clone()
                    };
                    let prev_cnt = conn.period_worker_count(&target_p).unwrap_or(0);
                    if prev_cnt > 0 {
                        existing_summary.push(format!(
                            "{}: {prev_cnt} → {}",
                            sh.target_label,
                            sh.workers.len()
                        ));
                    }
                    new_total += sh.workers.len();
                }
            }
            if !existing_summary.is_empty() {
                st.pending_reimport = Some(info);
                st.pending_delete_kind = "reimport".to_string();
                st.pending_delete_key = fname;
                st.pending_delete_require_text.clear();
                app.set_dc_title("Reemplazar mes existente".into());
                app.set_dc_message(
                    format!(
                        "Se creará respaldo automático de SQLite antes de reemplazar: {}. \
                         Total a importar: {new_total} plaza(s).",
                        existing_summary.join(" · ")
                    )
                    .into(),
                );
                app.set_dc_require_text("".into());
                app.set_dc_typed_text("".into());
                app.set_dc_error("".into());
                app.set_delete_confirm_open(true);
                return;
            }
            let year_opt = if valid_year {
                Some(year_clean)
            } else {
                None
            };
            execute_import_summary(&app, &mut st, &timer, info, year_opt);
        });
    }

    // Ajustes de apariencia (persistentes)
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
            route_page_target(&mut st, &app, page);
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
                st.inline_filter_kind.clear();
                st.editing_plaza = None;
                st.editing_username = None;
                st.editing_scale_group = None;
                st.editing_schema_key = None;
                st.editing_widget_id = None;
                st.pending_ignore_id = None;
                st.pending_delete_kind.clear();
                st.import_preview_open = false;
                app.set_import_preview_open(false);
                app.set_command_open(false);
                app.set_worker_modal_open(false);
                app.set_user_modal_open(false);
                app.set_scale_modal_open(false);
                app.set_schema_modal_open(false);
                app.set_widget_modal_open(false);
                app.set_delete_confirm_open(false);
                app.set_audit_confirm_open(false);
                app.set_audit_ignore_open(false);
                app.set_table_settings_open(false);
                app.set_filter_menu_open(false);
                app.set_shortcuts_open(false);
            }
        });
    }

    // Plantilla: grupos plegables de estamento (expandidos por defecto)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_estamento_group(move |est: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let key = est.to_string();
            if !st.collapsed_estamentos.remove(&key) {
                st.collapsed_estamentos.insert(key);
            }
            sync_workers(&app, &st);
        });
    }

    // Tabla unificada: selección de filas, barra contextual, copiar y confirmar borrado
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_row_select(move |table_idx, key: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let k = key.to_string();
            match table_idx {
                4 => {
                    if let Ok(id) = k.parse::<usize>() {
                        if !st.selected_audit_ids.remove(&id) {
                            st.selected_audit_ids.insert(id);
                        }
                    }
                    app.set_selected_audit_count(st.selected_audit_ids.len() as i32);
                }
                5 => {
                    if !st.selected_users.remove(&k) {
                        st.selected_users.insert(k);
                    }
                    sync_users_and_activity(&app, &st);
                }
                2 => {
                    if !st.selected_scales.remove(&k) {
                        st.selected_scales.insert(k);
                    }
                    app.set_selected_scales_count(st.selected_scales.len() as i32);
                }
                7 => {
                    if !st.selected_schema_keys.remove(&k) {
                        st.selected_schema_keys.insert(k);
                    }
                    sync_schema_cols(&app, &st);
                }
                _ => {
                    if !st.selected_plazas.remove(&k) {
                        st.selected_plazas.insert(k);
                    }
                    sync_workers(&app, &st);
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_clear_row_selection(move |table_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            match table_idx {
                4 => {
                    st.selected_audit_ids.clear();
                    app.set_selected_audit_count(0);
                }
                5 => {
                    st.selected_users.clear();
                    sync_users_and_activity(&app, &st);
                }
                2 => {
                    st.selected_scales.clear();
                    app.set_selected_scales_count(0);
                }
                7 => {
                    st.selected_schema_keys.clear();
                    sync_schema_cols(&app, &st);
                }
                _ => {
                    st.selected_plazas.clear();
                    sync_workers(&app, &st);
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_copy_row_action(move |table_idx, key: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            let k = key.as_str();
            let text = match table_idx {
                5 => st
                    .users
                    .iter()
                    .find(|u| u.username == k)
                    .map(|u| format!("{}\t{}\t{}", u.username, u.display_name, u.role.label())),
                2 => st.scales.iter().find(|s| s.group == k).map(|s| {
                    format!(
                        "{}\t{}\t{}",
                        s.group,
                        core::format_cents(s.base_cents),
                        core::format_cents(s.total_cents())
                    )
                }),
                7 => st
                    .schema_cols
                    .iter()
                    .find(|c| c.key == k)
                    .map(|c| format!("{}\t{}\t{}", c.display_name, c.key, c.excel_source)),
                _ => st.workers.iter().find(|w| w.plaza == k).map(|w| {
                    format!(
                        "{}\t{}\t{}\t{}\t{}",
                        w.plaza,
                        w.full_name,
                        w.ci,
                        w.estamento,
                        core::format_cents(w.total_cents_with_schema(&st.schema_cols))
                    )
                }),
            };
            if let Some(payload) = text {
                let ok = copy_text_to_clipboard(&payload);
                let msg = if ok {
                    format!("Copiado al portapapeles: {k}")
                } else {
                    format!("Registro listo para copiar: {k}")
                };
                show_toast(&app, &timer, &msg, 1);
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_request_delete_row(move |table_idx, key: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                show_toast(&app, &timer, "Solo un administrador puede eliminar.", 2);
                return;
            }
            let k = key.to_string();
            st.pending_delete_require_text.clear();
            match table_idx {
                5 => {
                    st.pending_delete_kind = "user".to_string();
                    st.pending_delete_key = k.clone();
                    app.set_dc_title("Eliminar usuario".into());
                    app.set_dc_message(format!("Se eliminará la cuenta @{k}.").into());
                }
                7 => {
                    let Some(col) = st.schema_cols.iter().find(|c| c.key == k).cloned() else {
                        return;
                    };
                    if col.is_locked || col.is_system {
                        show_toast(
                            &app,
                            &timer,
                            "Columna crítica protegida con candado: puedes ocultarla o editar \
                             su etiqueta, no eliminarla.",
                            2,
                        );
                        return;
                    }
                    let cnt = st.count_schema_col_data(&col.key);
                    let dep_widgets = st
                        .dashboard_widgets
                        .iter()
                        .filter(|w| w.source_col == col.key)
                        .count();
                    let dep_formulas = st
                        .schema_cols
                        .iter()
                        .filter(|c| c.key != col.key && c.formula_expr.contains(&col.key))
                        .count();
                    let deps = format!(
                        "Dependencias: {dep_widgets} widget(s), {dep_formulas} fórmula(s)."
                    );
                    st.pending_delete_kind = "schema".to_string();
                    st.pending_delete_key = col.key.clone();
                    app.set_dc_title(format!("Eliminar columna «{}»", col.display_name).into());
                    if cnt > 0 || dep_widgets > 0 || dep_formulas > 0 {
                        st.pending_delete_require_text = col.display_name.clone();
                        app.set_dc_message(
                            format!(
                                "Contiene {cnt} valor(es) guardado(s). {deps} \
                                 Escribe «{}» para confirmar el borrado definitivo.",
                                col.display_name
                            )
                            .into(),
                        );
                    } else {
                        app.set_dc_message(
                            format!(
                                "Se eliminará la columna «{}» del esquema editable. {deps}",
                                col.display_name
                            )
                            .into(),
                        );
                    }
                }
                _ => {
                    st.pending_delete_kind = "worker".to_string();
                    st.pending_delete_key = k.clone();
                    app.set_dc_title("Eliminar plaza".into());
                    app.set_dc_message(format!("Se eliminará la plaza {k} del mes activo.").into());
                }
            }
            app.set_dc_require_text(st.pending_delete_require_text.as_str().into());
            app.set_dc_typed_text("".into());
            app.set_dc_error("".into());
            app.set_delete_confirm_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_bulk_delete_selected(move |table_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                show_toast(&app, &timer, "Solo un administrador puede eliminar.", 2);
                return;
            }
            st.pending_delete_require_text.clear();
            let (kind, count, label) = match table_idx {
                5 => ("bulk_users", st.selected_users.len(), "usuario(s)"),
                _ => ("bulk_workers", st.selected_plazas.len(), "plaza(s)"),
            };
            if count == 0 {
                return;
            }
            st.pending_delete_kind = kind.to_string();
            st.pending_delete_key.clear();
            app.set_dc_title(format!("Eliminar {count} {label}").into());
            app.set_dc_message(
                format!("Confirma para eliminar los {count} registros seleccionados.").into(),
            );
            app.set_dc_require_text("".into());
            app.set_dc_typed_text("".into());
            app.set_dc_error("".into());
            app.set_delete_confirm_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_delete_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.pending_delete_kind.clear();
            st.pending_delete_key.clear();
            st.pending_delete_require_text.clear();
            st.pending_reimport = None;
            app.set_delete_confirm_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_confirm_delete_modal(move |typed: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.pending_delete_require_text.is_empty()
                && typed.trim() != st.pending_delete_require_text
            {
                app.set_dc_error("El texto no coincide con el nombre exacto.".into());
                return;
            }
            let kind = std::mem::take(&mut st.pending_delete_kind);
            let key = std::mem::take(&mut st.pending_delete_key);
            st.pending_delete_require_text.clear();
            match kind.as_str() {
                "worker" => {
                    st.workers.retain(|w| w.plaza != key);
                    st.selected_plazas.remove(&key);
                    let next_audit = core::rebuild_audit_items(&st.workers, &st.audit);
                    st.audit = next_audit;
                    st.persist_workers_and_audit();
                    st.log_activity(format!("Plaza eliminada: {key}."));
                    show_toast(&app, &timer, &format!("Plaza {key} eliminada."), 4);
                }
                "bulk_workers" => {
                    let sel = std::mem::take(&mut st.selected_plazas);
                    let n = sel.len();
                    st.workers.retain(|w| !sel.contains(&w.plaza));
                    let next_audit = core::rebuild_audit_items(&st.workers, &st.audit);
                    st.audit = next_audit;
                    st.persist_workers_and_audit();
                    st.log_activity(format!("Eliminadas {n} plaza(s) seleccionadas."));
                    show_toast(&app, &timer, &format!("{n} plaza(s) eliminadas."), 4);
                }
                "user" => {
                    if key == "admin" {
                        show_toast(&app, &timer, "No puedes eliminar la cuenta admin.", 2);
                    } else {
                        st.users.retain(|u| u.username != key);
                        st.selected_users.remove(&key);
                        st.persist_users();
                        st.log_activity(format!("Usuario eliminado: @{key}."));
                        show_toast(&app, &timer, &format!("Usuario @{key} eliminado."), 4);
                    }
                }
                "bulk_users" => {
                    let sel = std::mem::take(&mut st.selected_users);
                    st.users
                        .retain(|u| u.username == "admin" || !sel.contains(&u.username));
                    st.persist_users();
                    st.log_activity("Usuarios seleccionados eliminados.");
                    show_toast(&app, &timer, "Usuarios actualizados.", 4);
                }
                "schema" => {
                    if let Some(ref conn) = st.db {
                        let _ = conn.delete_extra_values_for_column(&key);
                    }
                    st.schema_cols.retain(|c| c.key != key);
                    for w in &mut st.workers {
                        w.extra_cents.remove(&key);
                    }
                    st.selected_schema_keys.remove(&key);
                    st.persist_schema();
                    st.persist_workers_and_audit();
                    st.log_activity(format!("Columna de esquema eliminada: {key}."));
                    show_toast(&app, &timer, "Columna eliminada del esquema.", 4);
                }
                "reimport" => {
                    if let Some(info) = st.pending_reimport.take() {
                        let year_clean = st.import_year_input.trim().to_string();
                        let valid_year = year_clean.len() == 4
                            && year_clean.starts_with("20")
                            && year_clean.chars().all(|c| c.is_ascii_digit());
                        let year_opt = if valid_year { Some(year_clean) } else { None };
                        execute_import_summary(&app, &mut st, &timer, info, year_opt);
                        app.set_delete_confirm_open(false);
                        return;
                    }
                }
                _ => {}
            }
            app.set_delete_confirm_open(false);
            sync_all(&app, &mut st);
        });
    }

    // Esquema fijo editable (CRUD + orden + visibilidad + suma en total)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_sort_schema_by(move |col_idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let c = col_idx.clamp(0, 5);
            if st.prefs.schema_sort_col == c {
                st.prefs.schema_sort_asc = !st.prefs.schema_sort_asc;
            } else {
                st.prefs.schema_sort_col = c;
                st.prefs.schema_sort_asc = true;
            }
            st.persist_prefs_kv();
            let _ = core::save_preferences(&st.prefs);
            sync_schema_cols(&app, &st);
            sync_table_settings(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_new_schema_col(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            st.editing_schema_key = None;
            app.set_sc_is_new(true);
            app.set_sc_key("".into());
            app.set_sc_name("".into());
            app.set_sc_type_code("money".into());
            app.set_sc_note("".into());
            app.set_sc_excel_source("".into());
            app.set_sc_visible(true);
            app.set_sc_sum_in_total(true);
            app.set_sc_required(false);
            app.set_sc_unique(false);
            app.set_sc_default_value("".into());
            app.set_sc_catalog_key("".into());
            app.set_sc_formula("".into());
            app.set_sc_format_hint("".into());
            app.set_sc_width("120".into());
            app.set_sc_editable_role("admin".into());
            app.set_sc_exportable(true);
            app.set_sc_is_locked(false);
            app.set_sc_error("".into());
            app.set_schema_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_edit_schema_col(move |key: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let Some(col) = st
                .schema_cols
                .iter()
                .find(|c| c.key == key.as_str())
                .cloned()
            else {
                return;
            };
            st.editing_schema_key = Some(col.key.clone());
            app.set_sc_is_new(false);
            app.set_sc_key(col.key.as_str().into());
            app.set_sc_name(col.display_name.as_str().into());
            app.set_sc_type_code(col.data_type.code().into());
            app.set_sc_note(col.note.as_str().into());
            app.set_sc_excel_source(col.excel_source.as_str().into());
            app.set_sc_visible(col.visible);
            app.set_sc_sum_in_total(col.sum_in_total);
            app.set_sc_required(col.required);
            app.set_sc_unique(col.is_unique);
            app.set_sc_default_value(col.default_value.as_str().into());
            app.set_sc_catalog_key(col.catalog_key.as_str().into());
            app.set_sc_formula(col.formula_expr.as_str().into());
            app.set_sc_format_hint(col.format_hint.as_str().into());
            app.set_sc_width(col.suggested_width.to_string().into());
            app.set_sc_editable_role(col.editable_role.as_str().into());
            app.set_sc_exportable(col.exportable);
            app.set_sc_is_locked(col.is_locked);
            app.set_sc_error("".into());
            app.set_schema_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_schema_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            state.borrow_mut().editing_schema_key = None;
            app.set_schema_modal_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_schema_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let name = app.get_sc_name().trim().to_string();
            if name.is_empty() {
                app.set_sc_error("El nombre visible es obligatorio.".into());
                return;
            }
            let dt = SchemaDataType::from_code(&app.get_sc_type_code());
            let note = app.get_sc_note().trim().to_string();
            let excel = app.get_sc_excel_source().trim().to_string();
            let vis = app.get_sc_visible();
            let sum_tot = app.get_sc_sum_in_total();
            let required = app.get_sc_required();
            let is_unique = app.get_sc_unique();
            let default_value = app.get_sc_default_value().trim().to_string();
            let catalog_key = app.get_sc_catalog_key().trim().to_string();
            let formula_expr = app.get_sc_formula().trim().to_string();
            let format_hint = app.get_sc_format_hint().trim().to_string();
            let suggested_width = app
                .get_sc_width()
                .trim()
                .parse::<i32>()
                .unwrap_or(120)
                .clamp(48, 420);
            let editable_role = if app.get_sc_editable_role().trim() == "all" {
                "all".to_string()
            } else {
                "admin".to_string()
            };
            let exportable = app.get_sc_exportable();
            if let Some(target_key) = st.editing_schema_key.clone() {
                if dt == SchemaDataType::Calculated {
                    if formula_expr.is_empty() {
                        app.set_sc_error("Indica una fórmula para la columna calculada.".into());
                        return;
                    }
                    if let Err(err) = core::validate_formula_no_cycles(
                        &target_key,
                        &formula_expr,
                        &st.schema_cols,
                    ) {
                        app.set_sc_error(err.into());
                        return;
                    }
                }
                st.editing_schema_key = None;
                if let Some(col) = st.schema_cols.iter_mut().find(|c| c.key == target_key) {
                    col.display_name = name.clone();
                    col.data_type = dt;
                    col.note = note;
                    col.excel_source = excel;
                    col.visible = vis;
                    col.sum_in_total = sum_tot;
                    col.required = required;
                    col.is_unique = is_unique;
                    col.default_value = default_value;
                    col.catalog_key = catalog_key;
                    col.formula_expr = formula_expr;
                    col.format_hint = format_hint;
                    col.suggested_width = suggested_width;
                    col.editable_role = editable_role;
                    col.exportable = exportable;
                    col.is_provisional = false;
                }
                st.log_activity(format!("Columna de esquema editada: {name}."));
            } else {
                let raw_key = app.get_sc_key().trim().to_ascii_lowercase();
                let clean_key = if raw_key.is_empty() {
                    name.to_ascii_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect::<String>()
                } else {
                    raw_key
                };
                if st.schema_cols.iter().any(|c| c.key == clean_key) {
                    app.set_sc_error("Ya existe una columna con esa clave.".into());
                    return;
                }
                if dt == SchemaDataType::Calculated {
                    if formula_expr.is_empty() {
                        app.set_sc_error("Indica una fórmula para la columna calculada.".into());
                        return;
                    }
                    if let Err(err) = core::validate_formula_no_cycles(
                        &clean_key,
                        &formula_expr,
                        &st.schema_cols,
                    ) {
                        app.set_sc_error(err.into());
                        return;
                    }
                }
                let next_ord = st
                    .schema_cols
                    .iter()
                    .map(|c| c.sort_order)
                    .max()
                    .unwrap_or(0)
                    + 1;
                st.schema_cols.push(SchemaColumnDef {
                    key: clean_key,
                    display_name: name.clone(),
                    data_type: dt,
                    note,
                    sort_order: next_ord,
                    visible: vis,
                    sum_in_total: sum_tot,
                    excel_source: excel,
                    is_provisional: false,
                    is_system: false,
                    required,
                    is_unique,
                    default_value,
                    catalog_key,
                    formula_expr,
                    format_hint,
                    suggested_width,
                    editable_role,
                    exportable,
                    is_locked: false,
                });
                st.log_activity(format!("Columna añadida al esquema: {name}."));
            }
            st.persist_schema();
            app.set_schema_modal_open(false);
            sync_schema_cols(&app, &st);
            sync_workers(&app, &st);
            sync_dashboard(&app, &st);
            sync_dashboard_widgets(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(&app, &timer, "Esquema guardado en SQLite.", 4);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_schema_visible(move |key: SharedString, v| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(col) = st.schema_cols.iter_mut().find(|c| c.key == key.as_str()) {
                col.visible = v;
            }
            st.persist_schema();
            sync_schema_cols(&app, &st);
            sync_workers(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_schema_sum(move |key: SharedString, v| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(col) = st.schema_cols.iter_mut().find(|c| c.key == key.as_str()) {
                col.sum_in_total = v;
            }
            st.persist_schema();
            sync_schema_cols(&app, &st);
            sync_workers(&app, &st);
            sync_dashboard_widgets(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_move_schema_col(move |key: SharedString, dir| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.schema_cols.sort_by_key(|c| c.sort_order);
            if let Some(idx) = st.schema_cols.iter().position(|c| c.key == key.as_str()) {
                let target = if dir < 0 {
                    idx.saturating_sub(1)
                } else {
                    (idx + 1).min(st.schema_cols.len().saturating_sub(1))
                };
                if target != idx {
                    st.schema_cols.swap(idx, target);
                    for (i, col) in st.schema_cols.iter_mut().enumerate() {
                        col.sort_order = (i + 1) as i32;
                    }
                    st.persist_schema();
                    sync_schema_cols(&app, &st);
                }
            }
        });
    }

    // Editar dashboard (KPIs y gráficos SlintPlot configurables)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_new_widget(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            st.editing_widget_id = None;
            app.set_wm_title_text("".into());
            app.set_wm_kind("bar".into());
            app.set_wm_source_col("total_a_cobrar_cents".into());
            app.set_wm_group_by("estamento".into());
            app.set_wm_metric("sum".into());
            app.set_wmod_error("".into());
            app.set_widget_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_edit_widget(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let Some(w) = st
                .dashboard_widgets
                .iter()
                .find(|w| w.id as i32 == id)
                .cloned()
            else {
                return;
            };
            st.editing_widget_id = Some(w.id);
            app.set_wm_title_text(w.title.as_str().into());
            app.set_wm_kind(w.kind.as_str().into());
            app.set_wm_source_col(w.source_col.as_str().into());
            app.set_wm_group_by(w.group_by.as_str().into());
            app.set_wm_metric(w.metric.as_str().into());
            app.set_wmod_error("".into());
            app.set_widget_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_widget_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            state.borrow_mut().editing_widget_id = None;
            app.set_widget_modal_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_widget_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let title = app.get_wm_title_text().trim().to_string();
            if title.is_empty() {
                app.set_wmod_error("Escribe un título para el bloque.".into());
                return;
            }
            let kind = app.get_wm_kind().trim().to_string();
            let source_col = extract_source_col_key(&app.get_wm_source_col());
            let group_by = app.get_wm_group_by().trim().to_string();
            let metric = app.get_wm_metric().trim().to_string();
            if let Some(eid) = st.editing_widget_id.take() {
                if let Some(w) = st.dashboard_widgets.iter_mut().find(|w| w.id == eid) {
                    w.title = title;
                    w.kind = kind;
                    w.source_col = source_col;
                    w.group_by = group_by;
                    w.metric = metric;
                }
            } else {
                let next_id = st.dashboard_widgets.iter().map(|w| w.id).max().unwrap_or(0) + 1;
                let next_ord = st
                    .dashboard_widgets
                    .iter()
                    .map(|w| w.sort_order)
                    .max()
                    .unwrap_or(0)
                    + 1;
                st.dashboard_widgets.push(DashboardWidget {
                    id: next_id,
                    kind,
                    title,
                    source_col,
                    group_by,
                    metric,
                    sort_order: next_ord,
                    visible: true,
                });
            }
            st.persist_widgets();
            app.set_widget_modal_open(false);
            sync_dashboard_widgets(&app, &st);
            show_toast(&app, &timer, "Dashboard actualizado y guardado.", 4);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_widget_visible(move |id, v| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(w) = st.dashboard_widgets.iter_mut().find(|w| w.id as i32 == id) {
                w.visible = v;
            }
            st.persist_widgets();
            sync_dashboard_widgets(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_move_widget(move |id, dir| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.dashboard_widgets.sort_by_key(|w| (w.sort_order, w.id));
            if let Some(idx) = st.dashboard_widgets.iter().position(|w| w.id as i32 == id) {
                let target = if dir < 0 {
                    idx.saturating_sub(1)
                } else {
                    (idx + 1).min(st.dashboard_widgets.len().saturating_sub(1))
                };
                if target != idx {
                    st.dashboard_widgets.swap(idx, target);
                    for (i, w) in st.dashboard_widgets.iter_mut().enumerate() {
                        w.sort_order = (i + 1) as i32;
                    }
                    st.persist_widgets();
                    sync_dashboard_widgets(&app, &st);
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_delete_widget(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.dashboard_widgets.retain(|w| w.id as i32 != id);
            st.persist_widgets();
            sync_dashboard_widgets(&app, &st);
            show_toast(&app, &timer, "Bloque quitado del Dashboard.", 1);
        });
    }

    // Importación multi-hoja: seleccionar hojas y año si falta
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_import_sheet(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(ref mut info) = st.import_file {
                if let Some(sh) = info.sheets.get_mut(idx.max(0) as usize) {
                    sh.selected = !sh.selected;
                }
            }
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_all_import_sheets(move |selected| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(ref mut info) = st.import_file {
                for sh in &mut info.sheets {
                    sh.selected = selected;
                }
            }
            sync_import_export(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_import_year(move |year: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.import_year_input = year.to_string();
            sync_import_export(&app, &st);
        });
    }

    // Catálogos maestros (Administración -> Datos -> Catálogos)
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_set_catalog_kind(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.active_catalog_kind = catalog_kind_from_idx(idx);
            st.catalog_search.clear();
            sync_catalogs(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_catalog_search_changed(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.catalog_search = val.to_string();
            sync_catalogs(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_new_catalog_entry(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            st.editing_catalog_id = None;
            app.set_cm_is_new(true);
            app.set_cm_id(0);
            app.set_cm_code("".into());
            app.set_cm_name("".into());
            app.set_cm_prefix("".into());
            app.set_cm_aliases("".into());
            app.set_cm_note("".into());
            app.set_cm_active(true);
            app.set_cm_error("".into());
            app.set_catalog_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_edit_catalog_entry(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let kind = st.active_catalog_kind;
            let Some(entry) = st
                .catalog_slice(kind)
                .iter()
                .find(|e| e.id as i32 == id)
                .cloned()
            else {
                return;
            };
            st.editing_catalog_id = Some(entry.id);
            app.set_cm_is_new(false);
            app.set_cm_id(entry.id as i32);
            app.set_cm_code(entry.code.as_str().into());
            app.set_cm_name(entry.name.as_str().into());
            app.set_cm_prefix(entry.plaza_prefix.as_str().into());
            app.set_cm_aliases(entry.match_aliases.as_str().into());
            app.set_cm_note(entry.note.as_str().into());
            app.set_cm_active(entry.active);
            app.set_cm_error("".into());
            app.set_catalog_modal_open(true);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_cancel_catalog_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            state.borrow_mut().editing_catalog_id = None;
            app.set_catalog_modal_open(false);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_save_catalog_modal(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let name = app.get_cm_name().trim().to_string();
            let raw_code = app.get_cm_code().trim().to_uppercase();
            if name.is_empty() {
                app.set_cm_error("El nombre de la opción es obligatorio.".into());
                return;
            }
            let code = if raw_code.is_empty() {
                name.chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(8)
                    .collect::<String>()
                    .to_uppercase()
            } else {
                raw_code
            };
            let kind = st.active_catalog_kind;
            let edit_id = st.editing_catalog_id.unwrap_or(0);
            let existing = st
                .catalog_slice(kind)
                .iter()
                .find(|e| e.id == edit_id)
                .cloned();
            let entry = CatalogEntry {
                id: edit_id,
                kind,
                code,
                name: name.clone(),
                plaza_prefix: app.get_cm_prefix().trim().to_uppercase(),
                match_aliases: app.get_cm_aliases().trim().to_string(),
                default_estamento_id: existing.as_ref().and_then(|e| e.default_estamento_id),
                sort_order: existing
                    .as_ref()
                    .map_or(st.catalog_slice(kind).len() as i32 + 1, |e| e.sort_order),
                active: app.get_cm_active(),
                note: app.get_cm_note().trim().to_string(),
                is_system: existing.as_ref().is_some_and(|e| e.is_system),
            };
            if let Some(ref conn) = st.db {
                if let Err(err) = conn.upsert_catalog_entry(&entry) {
                    app.set_cm_error(err.into());
                    return;
                }
            }
            st.editing_catalog_id = None;
            st.reload_catalogs();
            st.log_activity(format!("Catálogo {} actualizado: {name}.", kind.label()));
            app.set_catalog_modal_open(false);
            sync_catalogs(&app, &st);
            sync_wm_picker(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(&app, &timer, "Catálogo guardado en SQLite.", 4);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_toggle_catalog_active(move |id, active| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let kind = st.active_catalog_kind;
            if let Some(ref conn) = st.db {
                let _ = conn.set_catalog_active(kind, i64::from(id), active);
            }
            st.reload_catalogs();
            sync_catalogs(&app, &st);
            sync_wm_picker(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_delete_catalog_entry(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let kind = st.active_catalog_kind;
            let Some(entry) = st
                .catalog_slice(kind)
                .iter()
                .find(|e| e.id as i32 == id)
                .cloned()
            else {
                return;
            };
            if entry.is_system {
                show_toast(
                    &app,
                    &timer,
                    "Opción base protegida; puedes desactivarla.",
                    2,
                );
                return;
            }
            let refs = st
                .db
                .as_ref()
                .and_then(|c| c.count_catalog_refs(kind, entry.id, &entry.name).ok())
                .unwrap_or(0);
            if refs > 0 {
                if let Some(ref conn) = st.db {
                    let _ = conn.set_catalog_active(kind, entry.id, false);
                }
                st.reload_catalogs();
                sync_catalogs(&app, &st);
                show_toast(
                    &app,
                    &timer,
                    &format!(
                        "«{}» tiene {refs} uso(s): se desactivó para conservar historial.",
                        entry.name
                    ),
                    2,
                );
                return;
            }
            if let Some(ref conn) = st.db {
                let _ = conn.delete_catalog_entry(kind, entry.id);
            }
            st.reload_catalogs();
            st.log_activity(format!(
                "Opción eliminada de {}: {}.",
                kind.label(),
                entry.name
            ));
            sync_catalogs(&app, &st);
            sync_users_and_activity(&app, &st);
            show_toast(&app, &timer, "Opción eliminada del catálogo.", 4);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_copy_catalog_entry(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let st = state.borrow();
            let kind = st.active_catalog_kind;
            if let Some(entry) = st.catalog_slice(kind).iter().find(|e| e.id as i32 == id) {
                let txt = format!("{}\t{}\t{}", entry.code, entry.name, entry.note);
                let _ = copy_text_to_clipboard(&txt);
                show_toast(&app, &timer, "Opción copiada.", 1);
            }
        });
    }

    // Selector buscable inline en modal de trabajador
    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_open_wm_picker(move |kind: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let k = kind.to_string();
            if st.wm_picker_kind == k {
                st.wm_picker_kind.clear();
            } else {
                st.wm_picker_kind = k;
            }
            st.wm_picker_search.clear();
            sync_wm_picker(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_wm_picker_search_changed(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.wm_picker_search = val.to_string();
            sync_wm_picker(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        ui.on_select_wm_picker_option(move |val: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let v = val.to_string();
            match st.wm_picker_kind.as_str() {
                "estamento" => {
                    app.set_wm_estamento(v.as_str().into());
                    if app.get_wm_category().trim().is_empty() {
                        app.set_wm_category(category_for_estamento(&v).into());
                    }
                    if !app.get_worker_modal_editing() {
                        app.set_wm_plaza(core::suggest_next_plaza(&st.workers, &v).into());
                    }
                }
                "categoria" => app.set_wm_category(v.as_str().into()),
                "grupo" => app.set_wm_group(v.as_str().into()),
                "vinculo" => app.set_wm_vinculo(v.as_str().into()),
                "cargo" => app.set_wm_cargo(v.as_str().into()),
                _ => {}
            }
            st.wm_picker_kind.clear();
            st.wm_picker_search.clear();
            sync_wm_picker(&app, &st);
        });
    }

    {
        let weak = ui.as_weak();
        let state = Rc::clone(state);
        let timer = Rc::clone(toast_timer);
        ui.on_create_wm_picker_option(move |raw: SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if !st.is_admin() {
                return;
            }
            let name = raw.trim().to_string();
            if name.is_empty() {
                return;
            }
            let Some(kind) = catalog_kind_from_code(&st.wm_picker_kind) else {
                return;
            };
            let code = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
                .to_uppercase();
            let entry = CatalogEntry {
                id: 0,
                kind,
                code,
                name: name.clone(),
                plaza_prefix: String::new(),
                match_aliases: String::new(),
                default_estamento_id: None,
                sort_order: st.catalog_slice(kind).len() as i32 + 1,
                active: true,
                note: "Creada desde formulario de plaza".to_string(),
                is_system: false,
            };
            if let Some(ref conn) = st.db {
                if let Err(err) = conn.upsert_catalog_entry(&entry) {
                    show_toast(&app, &timer, &err, 2);
                    return;
                }
            }
            st.reload_catalogs();
            match kind {
                CatalogKind::Estamento => app.set_wm_estamento(name.as_str().into()),
                CatalogKind::Categoria => app.set_wm_category(name.as_str().into()),
                CatalogKind::Vinculo => app.set_wm_vinculo(name.as_str().into()),
                CatalogKind::Cargo => app.set_wm_cargo(name.as_str().into()),
            }
            st.wm_picker_kind.clear();
            st.wm_picker_search.clear();
            sync_catalogs(&app, &st);
            sync_wm_picker(&app, &st);
            show_toast(&app, &timer, &format!("Opción «{name}» añadida."), 4);
        });
    }

    {
        let weak = ui.as_weak();
        ui.on_wm_money_edited(move || {
            if let Some(app) = weak.upgrade() {
                recalc_wm_total_preview(&app);
            }
        });
    }
}

fn execute_import_summary(
    app: &AppWindow,
    st: &mut AppState,
    timer: &Timer,
    info: core::ImportFileSummary,
    valid_year: Option<String>,
) {
    let fname = info.file_name;
    let skipped = info.skipped_separators;
    if let Some(ref conn) = st.db {
        let _ = conn.backup_database("pre_import");
    }
    let mut imported_sheets = 0usize;
    let mut total_plazas = 0usize;
    let mut latest_workers: Option<Vec<WorkerRecord>> = None;
    let mut last_cov = 0usize;
    let mut last_vac = 0usize;
    let mut last_payroll = 0i64;
    for (idx, mut sh) in info.sheets.into_iter().enumerate() {
        if !sh.selected || sh.workers.is_empty() {
            continue;
        }
        if sh.needs_year {
            if let Some(ref year_clean) = valid_year {
                let mm = sh
                    .target_period
                    .split('-')
                    .nth(1)
                    .unwrap_or("02")
                    .to_string();
                sh.target_period = format!("{year_clean}-{mm}");
                for w in &mut sh.workers {
                    w.period = sh.target_period.clone();
                }
            }
        }
        if let Some(ref conn) = st.db {
            let _ = conn.upsert_month(&sh.target_period, &sh.target_label, false, 20 + idx as i32);
            let _ = conn.save_workers_for_period(&sh.target_period, &sh.workers);
        }
        imported_sheets += 1;
        total_plazas += sh.workers.len();
        last_cov = sh.covered_count;
        last_vac = sh.vacant_count;
        last_payroll = sh.total_cents;
        latest_workers = Some(sh.workers);
    }
    let chosen = latest_workers.unwrap_or(info.parsed_workers);
    if imported_sheets == 0 {
        total_plazas = chosen.len();
        last_cov = info.covered_count;
        last_vac = info.vacant_count;
        last_payroll = info.total_payroll_cents;
        imported_sheets = 1;
    }
    let payroll = core::format_cents(last_payroll);
    st.workers = chosen;
    st.import_preview_open = false;
    let next_audit = core::rebuild_audit_items(&st.workers, &[]);
    let open_alerts = next_audit.iter().filter(|a| a.is_open()).count();
    st.import_errors_expanded = open_alerts > 0;
    st.audit = next_audit;
    st.persist_workers_and_audit();
    let origin = format!("Importado localmente desde {fname} ({total_plazas} plazas).");
    if let Some(ref conn) = st.db {
        let _ = conn.set_last_import_meta(&origin);
    }
    st.data_origin_label = origin;
    let msg = format!(
        "Importado {fname}: {imported_sheets} hoja(s), {total_plazas} plaza(s) \
         ({last_cov} cub., {last_vac} vac., {skipped} separadores omitidos) · \
         {payroll} CUP · {open_alerts} alerta(s)."
    );
    st.import_status_text = msg.clone();
    st.log_activity(format!(
        "Importación SQLite: {fname} ({imported_sheets} hoja(s), {total_plazas} plazas)."
    ));
    sync_dashboard(app, st);
    sync_dashboard_widgets(app, st);
    sync_workers(app, st);
    sync_audit(app, st);
    sync_comparison(app, st);
    sync_users_and_activity(app, st);
    sync_import_export(app, st);
    sync_data_origin(app, st);
    show_toast(app, timer, &msg, 4);
}

fn main() -> Result<(), slint::PlatformError> {
    set_windows_app_id();
    let ui = AppWindow::new()?;
    slintplot::register!(ui);

    let state = Rc::new(RefCell::new(AppState::new()));
    let toast_timer = Rc::new(Timer::default());

    ui.set_build_label(build_label().into());
    ui.set_active_month(ACTIVE_MONTH.into());
    ui.set_active_period_code(ACTIVE_PERIOD.into());
    ui.set_prev_month(PREV_MONTH.into());
    ui.set_comp_base_label(period_label_for(PREV_PERIOD).into());
    ui.set_comp_target_label(period_label_for(ACTIVE_PERIOD).into());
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
