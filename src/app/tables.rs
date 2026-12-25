use std::collections::{BTreeMap, HashSet};

use slint::{ModelRc, SharedString, VecModel};

use crate::app::state::AppState;
use crate::core::{
    format_cents, format_clock_hm, ComparisonRow, GroupByField, FIXED_EXCEL_COLUMNS,
};

pub fn make_column(
    token: i32,
    label: &str,
    basis_px: f32,
    align: crate::DataAlignment,
    sortable: bool,
    sort_dir: crate::DataSortDirection,
) -> crate::TableColumn {
    crate::TableColumn {
        token,
        label: SharedString::from(label),
        sortable,
        sort: sort_dir,
        alignment: align,
        width: crate::ColumnWidth {
            sizing: crate::ColumnSizing::Flex,
            basis: basis_px,
            minimum: 45.0,
            ceiling: crate::ColumnCeiling::Unbounded,
            maximum: 1200.0,
            resizable: true,
        },
        source: crate::TableColumnSource {
            mode: crate::ColumnSourceMode::Position,
            index: token,
        },
        visibility: crate::ColumnVisibility::Visible,
    }
}

pub fn make_row(token: i32, cells: Vec<String>, selected: bool) -> crate::TableRow {
    let slint_cells: Vec<SharedString> = cells.into_iter().map(SharedString::from).collect();
    crate::TableRow {
        token,
        cells: ModelRc::new(VecModel::from(slint_cells)),
        content: ModelRc::new(VecModel::default()),
        selected,
        disabled: false,
    }
}

// ----------------------------------------------------------------------------
// 0. Plantilla / Nómina (Filas agrupadas o planas)
// ----------------------------------------------------------------------------
pub fn build_plantilla_items(state: &AppState) -> Vec<crate::PlantillaListRow> {
    let error_plazas: HashSet<&str> = state
        .audit
        .iter()
        .filter(|a| a.severity == crate::core::audit::Severity::Error && !a.resolved && !a.ignored)
        .map(|a| a.plaza.as_str())
        .collect();

    let mut filtered: Vec<&crate::core::WorkerRecord> = state
        .workers
        .iter()
        .filter(|w| state.filter.matches(w, &error_plazas))
        .collect();

    // Ordenamiento
    filtered.sort_by(|a, b| {
        let ord = match state.sort_col {
            crate::core::SortColumn::Plaza => a.plaza.cmp(&b.plaza),
            crate::core::SortColumn::Name => a.full_name.cmp(&b.full_name),
            crate::core::SortColumn::Ci => a.ci.cmp(&b.ci),
            crate::core::SortColumn::Cargo => a.cargo.cmp(&b.cargo),
            crate::core::SortColumn::Estamento => a.estamento.cmp(&b.estamento),
            crate::core::SortColumn::Category => a.category.cmp(&b.category),
            crate::core::SortColumn::Group => a.salary_group.cmp(&b.salary_group),
            crate::core::SortColumn::Vinculo => a.vinculo.cmp(&b.vinculo),
            crate::core::SortColumn::Basic => a.basic_cents.cmp(&b.basic_cents),
            crate::core::SortColumn::Seniority => a.seniority_cents.cmp(&b.seniority_cents),
            crate::core::SortColumn::Additionals => a
                .additionals_total_cents()
                .cmp(&b.additionals_total_cents()),
            crate::core::SortColumn::Total => a
                .total_cents_with_schema(&state.schema_cols)
                .cmp(&b.total_cents_with_schema(&state.schema_cols)),
        };
        if state.sort_asc {
            ord
        } else {
            ord.reverse()
        }
    });

    let group_by = state.preferences.nomina_group_by;
    if group_by == GroupByField::None {
        // Sin agrupar
        return filtered
            .into_iter()
            .map(|w| {
                let selected = state.selected_plazas.contains(&w.plaza);
                let has_error = state.audit.iter().any(|a| {
                    a.plaza == w.plaza
                        && a.severity == crate::core::audit::Severity::Error
                        && !a.resolved
                        && !a.ignored
                });
                let total_c = w.total_cents_with_schema(&state.schema_cols);
                let add_c = total_c - w.basic_cents - w.seniority_cents;
                crate::PlantillaListRow {
                    is_group: false,
                    collapsed: false,
                    selected,
                    group_title: SharedString::default(),
                    group_counts: SharedString::default(),
                    plaza: SharedString::from(&w.plaza),
                    full_name: SharedString::from(&w.full_name),
                    ci: SharedString::from(&w.ci),
                    cargo: SharedString::from(&w.cargo),
                    estamento: SharedString::from(&w.estamento),
                    category: SharedString::from(&w.category),
                    salary_group: SharedString::from(&w.salary_group),
                    vinculo: SharedString::from(&w.vinculo),
                    basic_label: SharedString::from(format_cents(w.basic_cents)),
                    seniority_label: SharedString::from(format_cents(w.seniority_cents)),
                    additionals_label: SharedString::from(format_cents(add_c)),
                    total_label: SharedString::from(format_cents(total_c)),
                    vacant: w.vacant,
                    has_error,
                }
            })
            .collect();
    }

    // Agrupación por campo
    let mut groups: BTreeMap<String, Vec<&crate::core::WorkerRecord>> = BTreeMap::new();
    for w in filtered {
        let key_clean = w.group_key(group_by);
        groups.entry(key_clean).or_default().push(w);
    }

    let mut out = Vec::new();
    for (group_title, workers) in groups {
        let collapsed = state.collapsed_groups.contains(&group_title);
        let count = workers.len();
        let total_cents: i64 = workers
            .iter()
            .map(|w| w.total_cents_with_schema(&state.schema_cols))
            .sum();
        let group_counts = format!("{count} plazas · {} CUP", format_cents(total_cents));

        out.push(crate::PlantillaListRow {
            is_group: true,
            collapsed,
            selected: false,
            group_title: SharedString::from(&group_title),
            group_counts: SharedString::from(group_counts),
            plaza: SharedString::default(),
            full_name: SharedString::default(),
            ci: SharedString::default(),
            cargo: SharedString::default(),
            estamento: SharedString::default(),
            category: SharedString::default(),
            salary_group: SharedString::default(),
            vinculo: SharedString::default(),
            basic_label: SharedString::default(),
            seniority_label: SharedString::default(),
            additionals_label: SharedString::default(),
            total_label: SharedString::default(),
            vacant: false,
            has_error: false,
        });

        if !collapsed {
            for w in workers {
                let selected = state.selected_plazas.contains(&w.plaza);
                let has_error = state.audit.iter().any(|a| {
                    a.plaza == w.plaza
                        && a.severity == crate::core::audit::Severity::Error
                        && !a.resolved
                        && !a.ignored
                });
                let total_c = w.total_cents_with_schema(&state.schema_cols);
                let add_c = total_c - w.basic_cents - w.seniority_cents;
                out.push(crate::PlantillaListRow {
                    is_group: false,
                    collapsed: false,
                    selected,
                    group_title: SharedString::default(),
                    group_counts: SharedString::default(),
                    plaza: SharedString::from(&w.plaza),
                    full_name: SharedString::from(&w.full_name),
                    ci: SharedString::from(&w.ci),
                    cargo: SharedString::from(&w.cargo),
                    estamento: SharedString::from(&w.estamento),
                    category: SharedString::from(&w.category),
                    salary_group: SharedString::from(&w.salary_group),
                    vinculo: SharedString::from(&w.vinculo),
                    basic_label: SharedString::from(format_cents(w.basic_cents)),
                    seniority_label: SharedString::from(format_cents(w.seniority_cents)),
                    additionals_label: SharedString::from(format_cents(add_c)),
                    total_label: SharedString::from(format_cents(total_c)),
                    vacant: w.vacant,
                    has_error,
                });
            }
        }
    }
    out
}

// ----------------------------------------------------------------------------
// 1. Comparativo mensual (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_comparison_table(
    state: &AppState,
    comp_rows: &[ComparisonRow],
) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Estamento",
            180.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            &format!("Plazas {}", state.comp_base_period),
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            &format!("Plazas {}", state.comp_target_period),
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Dif. Plazas",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            &format!("Nómina {}", state.comp_base_period),
            130.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            5,
            &format!("Nómina {}", state.comp_target_period),
            130.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            6,
            "Variación Nómina",
            130.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = comp_rows
        .iter()
        .enumerate()
        .map(|(idx, r)| {
            let selected = state.selected_comp.contains(&(idx as i32));
            let delta_plazas = r.feb_covered as i64 - r.jan_covered as i64;
            let delta_sign = if delta_plazas > 0 { "+" } else { "" };
            let delta_str = format!("{delta_sign}{delta_plazas}");
            let delta_cents = r.feb_payroll_cents - r.jan_payroll_cents;
            let delta_pay_str = format!("{} CUP", format_cents(delta_cents));

            make_row(
                idx as i32,
                vec![
                    r.estamento.clone(),
                    r.jan_covered.to_string(),
                    r.feb_covered.to_string(),
                    delta_str,
                    format!("{} CUP", format_cents(r.jan_payroll_cents)),
                    format!("{} CUP", format_cents(r.feb_payroll_cents)),
                    delta_pay_str,
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 2. Escalas salariales (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_scales_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Grupo Salarial",
            120.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Salario Básico",
            140.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Antigüedad Base",
            140.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Nocturnidad",
            140.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Adicionales",
            140.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            5,
            "Total Estimado",
            150.0,
            crate::DataAlignment::Right,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .scales
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            state.scale_search.is_empty()
                || s.group
                    .to_lowercase()
                    .contains(&state.scale_search.to_lowercase())
        })
        .map(|(idx, s)| {
            let selected = state.selected_scales.contains(&s.group);
            make_row(
                idx as i32,
                vec![
                    s.group.clone(),
                    format!("{} CUP", format_cents(s.base_cents)),
                    format!("{} CUP", format_cents(s.seniority_cents)),
                    format!("{} CUP", format_cents(s.night_cents)),
                    format!("{} CUP", format_cents(s.extra_cents)),
                    format!("{} CUP", format_cents(s.total_cents())),
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 3. Actividad / Auditoría de cambios (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_activity_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Fecha / Hora",
            150.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Usuario",
            140.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Acción Realizada",
            380.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .activity
        .iter()
        .enumerate()
        .map(|(idx, a)| {
            let selected = state.selected_activity.contains(&(idx as i32));
            make_row(
                idx as i32,
                vec![a.timestamp.clone(), a.actor.clone(), a.action.clone()],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 4. Auditoría de calidad (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_audit_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Plaza",
            80.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Severidad",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Trabajador",
            180.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Mensaje de Validación",
            320.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Estado / Solución",
            160.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .audit
        .iter()
        .filter(|a| match state.audit_filter {
            1 => a.severity == crate::core::audit::Severity::Error && !a.resolved && !a.ignored,
            2 => a.severity == crate::core::audit::Severity::Warning && !a.resolved && !a.ignored,
            3 => a.resolved,
            4 => a.ignored,
            _ => true,
        })
        .map(|a| {
            let selected = state.selected_audit.contains(&a.id);
            let is_err = a.severity == crate::core::audit::Severity::Error;
            let sev_label = if is_err { "Error" } else { "Aviso" };
            let status_label = if a.resolved {
                "Resuelta".to_string()
            } else if a.ignored {
                "Ignorada".to_string()
            } else {
                format!("Auto: {}", a.fix_label)
            };

            make_row(
                a.id as i32,
                vec![
                    a.plaza.clone(),
                    sev_label.to_string(),
                    a.worker_name.clone(),
                    a.message.clone(),
                    status_label,
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 5. Usuarios (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_users_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Usuario",
            140.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Nombre Completo",
            220.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Rol",
            120.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Exportar",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Estado",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .users
        .iter()
        .enumerate()
        .map(|(idx, u)| {
            let selected = state.selected_users.contains(&u.username);
            let role_str = match u.role {
                crate::core::Role::Admin => "Administrador",
                crate::core::Role::Reader => "Consulta",
            };
            make_row(
                idx as i32,
                vec![
                    u.username.clone(),
                    u.display_name.clone(),
                    role_str.to_string(),
                    if u.can_export { "Sí" } else { "No" }.to_string(),
                    if u.active { "Activo" } else { "Inactivo" }.to_string(),
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 6. Mapeo de columnas Excel (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_mapping_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Columna en BD",
            180.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Encabezado Esperado",
            220.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Tipo de Dato",
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Rol",
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Estado Mapeo",
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = FIXED_EXCEL_COLUMNS
        .iter()
        .enumerate()
        .map(|(idx, f)| {
            let selected = state.selected_mapping.contains(&(idx as i32));
            make_row(
                idx as i32,
                vec![
                    f.db_column.to_string(),
                    f.excel_header.to_string(),
                    format!("{:?}", f.data_type),
                    f.role.to_string(),
                    "Mapeado".to_string(),
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 7. Esquema dinámico (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_schema_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Clave",
            140.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Nombre Visible",
            180.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Tipo",
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Suma Nómina",
            100.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Visible",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            5,
            "Fórmula",
            160.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .schema_cols
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            let selected = state.selected_schema.contains(&c.key);
            make_row(
                idx as i32,
                vec![
                    c.key.clone(),
                    c.display_name.clone(),
                    format!("{:?}", c.data_type),
                    if c.sum_in_total { "Sí" } else { "No" }.to_string(),
                    if c.visible { "Sí" } else { "No" }.to_string(),
                    c.formula_expr.clone(),
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}

// ----------------------------------------------------------------------------
// 8. Catálogos maestros (KitDataTable)
// ----------------------------------------------------------------------------
pub fn build_catalogs_table(state: &AppState) -> (Vec<crate::TableColumn>, Vec<crate::TableRow>) {
    let cols = vec![
        make_column(
            0,
            "Código",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            1,
            "Denominación",
            240.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            2,
            "Prefijo Plaza",
            110.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            3,
            "Alias Mapeo",
            200.0,
            crate::DataAlignment::Left,
            true,
            crate::DataSortDirection::None,
        ),
        make_column(
            4,
            "Estado",
            90.0,
            crate::DataAlignment::Center,
            true,
            crate::DataSortDirection::None,
        ),
    ];

    let rows = state
        .catalogs
        .iter()
        .filter(|c| {
            state.catalog_search.is_empty()
                || c.name
                    .to_lowercase()
                    .contains(&state.catalog_search.to_lowercase())
                || c.code
                    .to_lowercase()
                    .contains(&state.catalog_search.to_lowercase())
        })
        .map(|c| {
            let selected = state.selected_catalogs.contains(&c.id);
            make_row(
                c.id as i32,
                vec![
                    c.code.clone(),
                    c.name.clone(),
                    c.plaza_prefix.clone(),
                    c.match_aliases.clone(),
                    if c.active { "Activo" } else { "Inactivo" }.to_string(),
                ],
                selected,
            )
        })
        .collect();

    (cols, rows)
}
