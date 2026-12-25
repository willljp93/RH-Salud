use std::cell::RefCell;
use std::rc::Rc;

use slint::SharedString;

use crate::app::state::AppState;
use crate::app::sync::sync_all;
use crate::core::*;
use crate::db::Database;
use crate::AppWindow;

pub fn wire_all_callbacks(app: &AppWindow, state_rc: Rc<RefCell<AppState>>) {
    // ------------------------------------------------------------------------
    // 1. Navegación y Sesión
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_navigate(move |page_idx| {
            let mut s = st.borrow_mut();
            s.active_page = match page_idx {
                0 => NavPage::Dashboard,
                1 => NavPage::Plantilla,
                2 => NavPage::Auditoria,
                3 => NavPage::Comparativo,
                4 => NavPage::Escalas,
                5 => NavPage::ImportarExportar,
                6 => NavPage::Usuarios,
                7 => NavPage::Ajustes,
                _ => NavPage::Dashboard,
            };
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_login_submitted(move |username, password| {
            let mut s = st.borrow_mut();
            let u_str = username.as_str().trim();
            let p_str = password.as_str().trim();

            if let Some(user) = authenticate(&s.users, u_str, p_str) {
                let idx = s
                    .users
                    .iter()
                    .position(|u| u.username == user.username)
                    .unwrap_or(0);
                s.current_user = Some(idx);
                if user.must_change_password {
                    s.change_default_pass_modal_open = true;
                }
                if let Some(ref db) = s.db {
                    let _ = db.append_activity(
                        &format_current_timestamp(),
                        u_str,
                        "Inicio de sesión exitoso",
                    );
                }
                if let Some(ui) = handle.upgrade() {
                    ui.set_login_error(SharedString::default());
                    sync_all(&ui, &s);
                }
            } else if let Some(ui) = handle.upgrade() {
                ui.set_login_error(SharedString::from(
                    "Usuario o contraseña incorrectos. Revisa las mayúsculas y minúsculas.",
                ));
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_logout_clicked(move || {
            let mut s = st.borrow_mut();
            if let Some(u) = s.current_user_account().cloned() {
                if let Some(ref db) = s.db {
                    let _ = db.append_activity(
                        &format_current_timestamp(),
                        &u.username,
                        "Cierre de sesión",
                    );
                }
            }
            s.current_user = None;
            if let Some(ui) = handle.upgrade() {
                ui.set_login_username(SharedString::default());
                ui.set_login_password(SharedString::default());
                ui.set_login_error(SharedString::default());
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 2. Primer Arranque y Seguridad
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_submit_first_boot(move || {
            let mut s = st.borrow_mut();
            let ui = match handle.upgrade() {
                Some(u) => u,
                None => return,
            };

            let u_val = ui.get_first_boot_username().as_str().trim().to_string();
            let d_val = ui.get_first_boot_display_name().as_str().trim().to_string();
            let p_val = ui.get_first_boot_password().as_str().trim().to_string();
            let c_val = ui.get_first_boot_confirm().as_str().trim().to_string();

            if u_val.len() < 3 {
                ui.set_first_boot_error(SharedString::from(
                    "El nombre de usuario debe tener al menos 3 caracteres.",
                ));
                return;
            }
            if p_val.len() < 8 {
                ui.set_first_boot_error(SharedString::from(
                    "La contraseña debe tener al menos 8 caracteres.",
                ));
                return;
            }
            if p_val != c_val {
                ui.set_first_boot_error(SharedString::from("Las contraseñas no coinciden."));
                return;
            }

            let hash = match hash_secret(&p_val) {
                Ok(h) => h,
                Err(e) => {
                    ui.set_first_boot_error(SharedString::from(format!(
                        "Error cifrando clave: {e}"
                    )));
                    return;
                }
            };

            let recovery_code = generate_recovery_code();
            let recovery_hash = match hash_secret(&recovery_code) {
                Ok(h) => h,
                Err(e) => {
                    ui.set_first_boot_error(SharedString::from(format!("Error código aux: {e}")));
                    return;
                }
            };

            let new_user = UserAccount {
                username: u_val.clone(),
                display_name: if d_val.is_empty() {
                    "Administrador".to_string()
                } else {
                    d_val
                },
                password_hash: hash,
                recovery_hash,
                must_change_password: false,
                role: Role::Admin,
                can_export: true,
                active: true,
            };

            s.users = vec![new_user];
            if let Some(ref db) = s.db {
                if let Err(e) = db.save_users(&s.users) {
                    ui.set_first_boot_error(SharedString::from(format!(
                        "Error guardando en BD: {e}"
                    )));
                    return;
                }
                let _ = db.append_activity(
                    &format_current_timestamp(),
                    &u_val,
                    "Creación de administrador inicial",
                );
            }

            s.current_user = Some(0);
            s.is_first_boot = false;
            s.recovery_code_display = recovery_code;
            s.recovery_modal_open = true;

            ui.set_first_boot_error(SharedString::default());
            sync_all(&ui, &s);
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_dismiss_recovery_code(move || {
            let mut s = st.borrow_mut();
            s.recovery_modal_open = false;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        app.on_copy_recovery_code(move || {
            let s = st.borrow();
            println!("Código de recuperación: {}", s.recovery_code_display);
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_open_reset_password_modal(move || {
            let mut s = st.borrow_mut();
            s.reset_password_modal_open = true;
            if let Some(ui) = handle.upgrade() {
                ui.set_reset_error(SharedString::default());
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_cancel_reset_password_modal(move || {
            let mut s = st.borrow_mut();
            s.reset_password_modal_open = false;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_submit_reset_password_modal(move || {
            let mut s = st.borrow_mut();
            let ui = match handle.upgrade() {
                Some(u) => u,
                None => return,
            };

            let u_val = ui.get_reset_username().as_str().trim().to_string();
            let code_val = ui.get_reset_code().as_str().trim().to_string();
            let p_val = ui.get_reset_new_password().as_str().trim().to_string();

            if p_val.len() < 8 {
                ui.set_reset_error(SharedString::from(
                    "La nueva contraseña debe tener al menos 8 caracteres.",
                ));
                return;
            }

            let user_idx = match s.users.iter().position(|u| u.username == u_val) {
                Some(i) => i,
                None => {
                    ui.set_reset_error(SharedString::from("Usuario no encontrado."));
                    return;
                }
            };

            if !verify_recovery_for_user(&s.users[user_idx], &code_val) {
                ui.set_reset_error(SharedString::from("Código de recuperación no válido."));
                return;
            }

            let new_hash = match hash_secret(&p_val) {
                Ok(h) => h,
                Err(e) => {
                    ui.set_reset_error(SharedString::from(format!("Error: {e}")));
                    return;
                }
            };

            s.users[user_idx].password_hash = new_hash;
            s.users[user_idx].must_change_password = false;
            s.users[user_idx].recovery_hash = String::new(); // Código de un solo uso

            if let Some(ref db) = s.db {
                if let Err(e) = db.save_users(&s.users) {
                    ui.set_reset_error(SharedString::from(format!("Error guardando: {e}")));
                    return;
                }
                let _ = db.append_activity(
                    &format_current_timestamp(),
                    &u_val,
                    "Restablecimiento de contraseña con código de recuperación",
                );
            }

            s.reset_password_modal_open = false;
            ui.set_reset_error(SharedString::default());
            sync_all(&ui, &s);
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_submit_change_default_password(move || {
            let mut s = st.borrow_mut();
            let ui = match handle.upgrade() {
                Some(u) => u,
                None => return,
            };

            let cur = ui.get_chg_cur_password().as_str().trim().to_string();
            let new_p = ui.get_chg_new_password().as_str().trim().to_string();
            let c_new = ui.get_chg_confirm_password().as_str().trim().to_string();

            let u_idx = match s.current_user {
                Some(i) => i,
                None => return,
            };

            if !verify_secret(&cur, &s.users[u_idx].password_hash) {
                ui.set_chg_error(SharedString::from("La contraseña actual no es correcta."));
                return;
            }
            if new_p.len() < 8 {
                ui.set_chg_error(SharedString::from(
                    "La nueva contraseña debe tener al menos 8 caracteres.",
                ));
                return;
            }
            if new_p != c_new {
                ui.set_chg_error(SharedString::from("Las contraseñas nuevas no coinciden."));
                return;
            }

            let new_hash = match hash_secret(&new_p) {
                Ok(h) => h,
                Err(e) => {
                    ui.set_chg_error(SharedString::from(format!("Error: {e}")));
                    return;
                }
            };

            s.users[u_idx].password_hash = new_hash;
            s.users[u_idx].must_change_password = false;

            if let Some(ref db) = s.db {
                if let Err(e) = db.save_users(&s.users) {
                    ui.set_chg_error(SharedString::from(format!("Error guardando: {e}")));
                    return;
                }
                let _ = db.append_activity(
                    &format_current_timestamp(),
                    &s.users[u_idx].username,
                    "Actualización de contraseña inicial",
                );
            }

            s.change_default_pass_modal_open = false;
            ui.set_chg_error(SharedString::default());
            sync_all(&ui, &s);
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_retry_db_connection(move || {
            let mut s = st.borrow_mut();
            match Database::open_default() {
                Ok(database) => {
                    let _ = database.seed_structure_only();
                    s.db = Some(database);
                    s.db_error = None;
                }
                Err(e) => {
                    s.db_error = Some(e);
                }
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 3. Gestor de Meses
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_switch_active_month(move |period| {
            let mut s = st.borrow_mut();
            let p_str = period.as_str();
            if let Some(ref db) = s.db {
                if let Err(e) = db.set_active_month(p_str) {
                    eprintln!("Error activando mes {p_str}: {e}");
                }
                s.active_period = p_str.to_string();
                if let Ok(months) = db.list_months() {
                    if let Some(m) = months.iter().find(|m| m.period == p_str) {
                        s.active_month_label = m.label.clone();
                        s.active_month_closed = m.closed;
                    }
                    s.months = months;
                }
                s.workers = db.load_workers_for_period(p_str).unwrap_or_default();
                s.audit = db.load_audit_for_period(p_str).unwrap_or_default();
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_switch_dashboard_month(move |period| {
            let mut s = st.borrow_mut();
            s.dashboard_period = period.as_str().to_string();
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_open_create_month(move || {
            let mut s = st.borrow_mut();
            s.month_modal_clone = false;
            s.month_modal_src = String::new();
            s.month_modal_open = true;
            if let Some(ui) = handle.upgrade() {
                ui.set_month_modal_target(SharedString::default());
                ui.set_month_modal_label(SharedString::default());
                ui.set_month_modal_error(SharedString::default());
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_open_clone_month(move || {
            let mut s = st.borrow_mut();
            s.month_modal_clone = true;
            s.month_modal_src = s.active_period.clone();
            s.month_modal_open = true;
            if let Some(ui) = handle.upgrade() {
                ui.set_month_modal_target(SharedString::default());
                ui.set_month_modal_label(SharedString::default());
                ui.set_month_modal_error(SharedString::default());
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_cancel_month_modal(move || {
            let mut s = st.borrow_mut();
            s.month_modal_open = false;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_submit_month_modal(move || {
            let mut s = st.borrow_mut();
            let ui = match handle.upgrade() {
                Some(u) => u,
                None => return,
            };

            let p_target = ui.get_month_modal_target().as_str().trim().to_string();
            let l_target = ui.get_month_modal_label().as_str().trim().to_string();
            let keep_salaries = ui.get_month_modal_salaries();
            let activate = ui.get_month_modal_activate();

            if p_target.len() < 7 || !p_target.contains('-') {
                ui.set_month_modal_error(SharedString::from("Formato inválido. Debe ser YYYY-MM."));
                return;
            }

            if let Some(ref db) = s.db {
                let res = if s.month_modal_clone {
                    db.clone_month(
                        &s.month_modal_src,
                        &p_target,
                        &l_target,
                        keep_salaries,
                        activate,
                    )
                } else {
                    db.create_empty_month(&p_target, &l_target, activate)
                };

                match res {
                    Ok(_id) => {
                        s.months = db.list_months().unwrap_or_default();
                        if activate {
                            s.active_period = p_target.clone();
                            if let Some(m_meta) = s.months.iter().find(|m| m.period == p_target) {
                                s.active_month_label = m_meta.label.clone();
                                s.active_month_closed = m_meta.closed;
                            } else {
                                s.active_month_label = l_target;
                                s.active_month_closed = false;
                            }
                            s.workers = db.load_workers_for_period(&p_target).unwrap_or_default();
                            s.audit = db.load_audit_for_period(&p_target).unwrap_or_default();
                        }
                        s.month_modal_open = false;
                    }
                    Err(e) => {
                        ui.set_month_modal_error(SharedString::from(e));
                        return;
                    }
                }
            }

            sync_all(&ui, &s);
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_toggle_close_active_month(move || {
            let mut s = st.borrow_mut();
            if let Some(ref db) = s.db {
                let new_state = !s.active_month_closed;
                if let Err(e) = db.set_month_closed(&s.active_period, new_state) {
                    eprintln!("Error alternando estado cerrado: {e}");
                } else {
                    s.active_month_closed = new_state;
                    s.months = db.list_months().unwrap_or_default();
                }
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 4. Zona Peligrosa (Admin-Only con respaldo verificado)
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_create_verified_backup_now(move || {
            let mut s = st.borrow_mut();
            if let Some(ref db) = s.db {
                match db.backup_database_verified("manual_admin") {
                    Ok(b) => {
                        s.last_verified_backup_path = b.path.to_string_lossy().to_string();
                        s.last_verified_backup_time = format_current_timestamp();
                        if let Some(u) = s.current_user_account() {
                            let _ = db.append_activity(
                                &format_current_timestamp(),
                                &u.username,
                                "Creación de respaldo íntegro verificado",
                            );
                        }
                    }
                    Err(e) => eprintln!("Error generando respaldo: {e}"),
                }
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_open_danger_zone(move |kind| {
            let mut s = st.borrow_mut();
            if !s.is_admin() {
                return;
            }
            let k_str = kind.as_str().to_string();
            s.danger_action_kind = k_str.clone();

            if let Some(ref db) = s.db {
                if let Ok(b) = db.backup_database_verified(&k_str) {
                    s.danger_backup_path = b.path.to_string_lossy().to_string();
                    s.last_verified_backup_path = s.danger_backup_path.clone();
                    s.last_verified_backup_time = format_current_timestamp();
                }
            }

            s.danger_modal_open = true;
            if let Some(ui) = handle.upgrade() {
                ui.set_danger_typed_phrase(SharedString::default());
                ui.set_danger_error(SharedString::default());
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_cancel_danger_zone(move || {
            let mut s = st.borrow_mut();
            s.danger_modal_open = false;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_confirm_danger_zone(move |typed| {
            let mut s = st.borrow_mut();
            let ui = match handle.upgrade() {
                Some(u) => u,
                None => return,
            };

            let typed_str = typed.as_str().trim();
            let db = match s.db.as_ref() {
                Some(d) => d,
                None => return,
            };

            let target_phrase = match s.danger_action_kind.as_str() {
                "empty_month" => format!("VACIAR MES {}", s.active_period),
                "delete_month" => format!("BORRAR MES {}", s.active_period),
                "reset_db" => "RESTABLECER BASE DE DATOS".to_string(),
                _ => String::new(),
            };

            if typed_str != target_phrase {
                ui.set_danger_error(SharedString::from(
                    "La frase escrita no coincide exactamente.",
                ));
                return;
            }

            match s.danger_action_kind.as_str() {
                "empty_month" => {
                    if let Err(e) = db.empty_month_verified(&s.active_period) {
                        ui.set_danger_error(SharedString::from(e));
                        return;
                    }
                    s.workers.clear();
                    s.audit.clear();
                }
                "delete_month" => {
                    if let Err(e) = db.delete_month_verified(&s.active_period) {
                        ui.set_danger_error(SharedString::from(e));
                        return;
                    }
                    s.months = db.list_months().unwrap_or_default();
                    if let Some(first) = s.months.first().cloned() {
                        s.active_period = first.period.clone();
                        s.active_month_label = first.label;
                        s.active_month_closed = first.closed;
                        s.workers = db
                            .load_workers_for_period(&first.period)
                            .unwrap_or_default();
                        s.audit = db.load_audit_for_period(&first.period).unwrap_or_default();
                    } else {
                        s.workers.clear();
                        s.audit.clear();
                    }
                }
                "reset_db" => {
                    if let Err(e) = db.reset_entire_database_verified() {
                        ui.set_danger_error(SharedString::from(e));
                        return;
                    }
                    s.months.clear();
                    s.workers.clear();
                    s.audit.clear();
                    s.users.clear();
                    s.current_user = None;
                    s.is_first_boot = true;
                }
                _ => {}
            }

            s.danger_modal_open = false;
            sync_all(&ui, &s);
        });
    }

    // ------------------------------------------------------------------------
    // 5. Slint Kit KitDataTable callbacks (Tablas 1 a 8)
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_kit_clear_selection(move |target| {
            let mut s = st.borrow_mut();
            match target {
                0 => s.selected_plazas.clear(),
                1 => s.selected_comp.clear(),
                2 => s.selected_scales.clear(),
                3 => s.selected_activity.clear(),
                4 => s.selected_audit.clear(),
                5 => s.selected_users.clear(),
                6 => s.selected_mapping.clear(),
                7 => s.selected_schema.clear(),
                8 => s.selected_catalogs.clear(),
                _ => {}
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_kit_select_all_requested(move |target| {
            let mut s = st.borrow_mut();
            match target {
                2 => {
                    if s.selected_scales.len() == s.scales.len() {
                        s.selected_scales.clear();
                    } else {
                        s.selected_scales = s.scales.iter().map(|sc| sc.group.clone()).collect();
                    }
                }
                4 => {
                    if s.selected_audit.len() == s.audit.len() {
                        s.selected_audit.clear();
                    } else {
                        s.selected_audit = s.audit.iter().map(|a| a.id).collect();
                    }
                }
                5 => {
                    if s.selected_users.len() == s.users.len() {
                        s.selected_users.clear();
                    } else {
                        s.selected_users = s.users.iter().map(|u| u.username.clone()).collect();
                    }
                }
                7 => {
                    if s.selected_schema.len() == s.schema_cols.len() {
                        s.selected_schema.clear();
                    } else {
                        s.selected_schema = s.schema_cols.iter().map(|c| c.key.clone()).collect();
                    }
                }
                8 => {
                    if s.selected_catalogs.len() == s.catalogs.len() {
                        s.selected_catalogs.clear();
                    } else {
                        s.selected_catalogs = s.catalogs.iter().map(|c| c.id).collect();
                    }
                }
                _ => {}
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_kit_gesture(move |target, row_token, _gen, _gesture| {
            let mut s = st.borrow_mut();
            match target {
                1 => {
                    if s.selected_comp.contains(&row_token) {
                        s.selected_comp.remove(&row_token);
                    } else {
                        s.selected_comp.insert(row_token);
                    }
                }
                2 => {
                    if let Some(sc) = s.scales.get(row_token as usize) {
                        let g = sc.group.clone();
                        if s.selected_scales.contains(&g) {
                            s.selected_scales.remove(&g);
                        } else {
                            s.selected_scales.insert(g);
                        }
                    }
                }
                3 => {
                    if s.selected_activity.contains(&row_token) {
                        s.selected_activity.remove(&row_token);
                    } else {
                        s.selected_activity.insert(row_token);
                    }
                }
                4 => {
                    let id = row_token as usize;
                    if s.selected_audit.contains(&id) {
                        s.selected_audit.remove(&id);
                    } else {
                        s.selected_audit.insert(id);
                    }
                }
                5 => {
                    if let Some(u) = s.users.get(row_token as usize) {
                        let name = u.username.clone();
                        if s.selected_users.contains(&name) {
                            s.selected_users.remove(&name);
                        } else {
                            s.selected_users.insert(name);
                        }
                    }
                }
                7 => {
                    if let Some(col) = s.schema_cols.get(row_token as usize) {
                        let k = col.key.clone();
                        if s.selected_schema.contains(&k) {
                            s.selected_schema.remove(&k);
                        } else {
                            s.selected_schema.insert(k);
                        }
                    }
                }
                8 => {
                    let cid = row_token as i64;
                    if s.selected_catalogs.contains(&cid) {
                        s.selected_catalogs.remove(&cid);
                    } else {
                        s.selected_catalogs.insert(cid);
                    }
                }
                _ => {}
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 6. Plantilla / Nómina (Tabla propia potente)
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_toggle_row_select(move |_target, plaza| {
            let mut s = st.borrow_mut();
            let p_str = plaza.as_str().to_string();
            if s.selected_plazas.contains(&p_str) {
                s.selected_plazas.remove(&p_str);
            } else {
                s.selected_plazas.insert(p_str);
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_toggle_group_collapse(move |group_title| {
            let mut s = st.borrow_mut();
            let title = group_title.as_str().to_string();
            if s.collapsed_groups.contains(&title) {
                s.collapsed_groups.remove(&title);
            } else {
                s.collapsed_groups.insert(title);
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_worker_search_changed(move |q| {
            let mut s = st.borrow_mut();
            s.filter.query = q.as_str().to_string();
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_toggle_mission_filter(move |active| {
            let mut s = st.borrow_mut();
            s.filter.only_mission = active;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_toggle_errors_filter(move |active| {
            let mut s = st.borrow_mut();
            s.filter.only_errors = active;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_clear_plantilla_filters(move || {
            let mut s = st.borrow_mut();
            s.filter = PlantillaFilter::default();
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 7. Ajustes de Tabla (Tuerquita en todas las tablas)
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_open_table_settings(move |target| {
            let mut s = st.borrow_mut();
            s.table_settings_target = target;
            s.table_settings_open = true;
            if let Some(ui) = handle.upgrade() {
                ui.set_table_settings_group_by(s.preferences.nomina_group_by.as_index());
                ui.set_table_settings_cargo_display(s.preferences.cargo_display_mode.as_index());
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_table_settings_set_group_by(move |g| {
            let mut s = st.borrow_mut();
            s.preferences.nomina_group_by = GroupByField::from_index(g);
            if let Err(e) = save_preferences(&s.preferences) {
                eprintln!("Error guardando preferencias de agrupación: {e}");
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_table_settings_set_cargo_display(move |c| {
            let mut s = st.borrow_mut();
            s.preferences.cargo_display_mode = CargoDisplayMode::from_index(c);
            if let Err(e) = save_preferences(&s.preferences) {
                eprintln!("Error guardando preferencias de cargo: {e}");
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_table_settings_close(move || {
            let mut s = st.borrow_mut();
            s.table_settings_open = false;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 8. Temas y Apariencia
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        app.on_set_theme_mode(move |mode| {
            let mut s = st.borrow_mut();
            s.preferences.theme = match mode {
                1 => ThemeMode::Dark,
                2 => ThemeMode::Auto,
                _ => ThemeMode::Light,
            };
            let _ = save_preferences(&s.preferences);
        });
    }

    // ------------------------------------------------------------------------
    // 9. Auditoría y Comparativo
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_audit_filter_changed(move |f| {
            let mut s = st.borrow_mut();
            s.audit_filter = f;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_recalc_audit(move || {
            let mut s = st.borrow_mut();
            s.audit = rebuild_audit_items_with_errors(&s.workers, &s.audit, &[]);
            if let Some(ref db) = s.db {
                let _ = db.save_audit_for_period(&s.active_period, &s.audit);
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_set_comp_base(move |p| {
            let mut s = st.borrow_mut();
            s.comp_base_period = p.as_str().to_string();
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_set_comp_target(move |p| {
            let mut s = st.borrow_mut();
            s.comp_target_period = p.as_str().to_string();
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    // ------------------------------------------------------------------------
    // 10. Administración: Subpestañas y Catálogos
    // ------------------------------------------------------------------------
    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_set_admin_tab(move |tab| {
            let mut s = st.borrow_mut();
            s.admin_tab = tab;
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }

    {
        let st = state_rc.clone();
        let handle = app.as_weak();
        app.on_set_catalog_kind(move |k| {
            let mut s = st.borrow_mut();
            s.catalog_kind = k;
            let kind = match k {
                1 => CatalogKind::Categoria,
                2 => CatalogKind::Cargo,
                3 => CatalogKind::Vinculo,
                _ => CatalogKind::Estamento,
            };
            if let Some(ref db) = s.db {
                s.catalogs = db.load_catalog(kind).unwrap_or_default();
            }
            if let Some(ui) = handle.upgrade() {
                sync_all(&ui, &s);
            }
        });
    }
}
