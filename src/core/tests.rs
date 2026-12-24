use std::collections::{HashMap, HashSet};
use std::fs;

use crate::core::test_fixtures::{
    build_closed_snapshots, demo_audit_items, demo_users, demo_workers, TEST_ACTIVE_PERIOD,
};
use crate::core::*;

fn hsl_lightness(rgb: (u8, u8, u8)) -> f64 {
    let r = f64::from(rgb.0) / 255.0;
    let g = f64::from(rgb.1) / 255.0;
    let b = f64::from(rgb.2) / 255.0;
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0
}

#[test]
fn format_cents_groups_thousands() {
    assert_eq!(format_cents(24_929_000), "249 290.00");
    assert_eq!(format_cents(0), "0.00");
    assert_eq!(format_cents(-12_345), "-123.45");
    assert_eq!(format_cents(5), "0.05");
}

#[test]
fn parse_cents_accepts_integers_and_decimals_and_locale() {
    assert_eq!(parse_cents("5200"), Some(520_000));
    assert_eq!(parse_cents("4 500.50"), Some(450_050));
    assert_eq!(parse_cents("120,5"), Some(12_050));
    assert_eq!(parse_cents("-100"), None);
    assert_eq!(parse_cents("abc"), None);

    // En configuración regional con coma decimal (punto como millar), "4.500" vale 4500.00.
    let comma_locale = LocaleNumberFormat {
        decimal_sep: ',',
        thousand_sep: '.',
        short_date_pattern: "dd/MM/yyyy".to_string(),
        source_label: "Test ES".to_string(),
    };
    assert_eq!(
        parse_cents_with_locale("4.500", &comma_locale),
        Some(450_000)
    );
    assert_eq!(
        parse_cents_with_locale("1.234,56", &comma_locale),
        Some(123_456)
    );

    // En configuración regional con punto decimal, "4.500" vale 4.50.
    let dot_locale = LocaleNumberFormat {
        decimal_sep: '.',
        thousand_sep: ',',
        short_date_pattern: "MM/dd/yyyy".to_string(),
        source_label: "Test EN".to_string(),
    };
    assert_eq!(parse_cents_with_locale("4.500", &dot_locale), Some(450));
    assert_eq!(
        parse_cents_with_locale("4,500", &dot_locale),
        Some(450_000)
    );

    // Importe inválido no vacío debe rechazarse para ir a auditoría, nunca a cero.
    assert!(parse_money_cell_strict("4X50", &comma_locale).is_err());
    assert_eq!(parse_money_cell_strict("   ", &comma_locale), Ok(0));
}

#[test]
fn plural_es_handles_singular_and_plural() {
    assert_eq!(plural_es(1, "aviso", "avisos"), "1 aviso");
    assert_eq!(plural_es(7, "error", "errores"), "7 errores");
    assert_eq!(plural_es(0, "aviso", "avisos"), "0 avisos");
}

#[test]
fn duplicate_ci_detected_once_per_ci() {
    let findings = duplicate_ci_findings(&["85010112345", "90020254321", "85010112345", ""]);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].severity, Severity::Error);
}

#[test]
fn ci_shape_and_period_year_demographics() {
    assert!(ci_shape_ok("85010112345"));
    assert!(!ci_shape_ok("3041234517"));
    assert!(!ci_shape_ok("8501011234a"));
    assert!(!ci_shape_ok(""));

    assert_eq!(period_year("2028-05"), 2028);
    let (sex_f, age_2028) = derive_ci_demographics("01010112335", false, 2028);
    assert_eq!(sex_f, "F");
    assert_eq!(age_2028, "<30");
}

#[test]
fn demo_dataset_matches_all_eight_kpis() {
    let workers = demo_workers();
    let audit = demo_audit_items(&workers);
    let stats = compute_dashboard_stats_with_schema(&workers, &audit, &[]);

    assert_eq!(stats.total_plazas, 47);
    assert_eq!(stats.covered_plazas, 44);
    assert_eq!(stats.vacant_plazas, 3);
    assert_eq!(stats.unique_persons, 41);
    assert_eq!(stats.in_mission_count, 3);
    assert_eq!(stats.pluriempleo_count, 2);
    assert_eq!(stats.contrato_count, 3);
    assert_eq!(stats.total_payroll_cents, 24_929_000);
    assert_eq!(format_cents(stats.total_payroll_cents), "249 290.00");
    assert_eq!(stats.active_errors, 7);
    assert_eq!(stats.active_warnings, 1);
    assert_eq!(stats.active_alerts(), 8);

    let min_sal = workers
        .iter()
        .filter(|w| !w.vacant)
        .map(WorkerRecord::total_cents)
        .min()
        .unwrap_or(0);
    let max_sal = workers
        .iter()
        .filter(|w| !w.vacant)
        .map(WorkerRecord::total_cents)
        .max()
        .unwrap_or(0);
    assert_eq!(min_sal, 291_000);
    assert_eq!(max_sal, 956_000);
}

#[test]
fn comparison_matches_ten_estamentos_and_payroll() {
    let workers = demo_workers();
    let closed = build_closed_snapshots(&workers);
    let (comp, _, _, _, _, _) = compare_snapshots(&closed[1].workers, &workers, &[]);
    assert_eq!(comp.len(), 10);
    let feb_cov: usize = comp.iter().map(|r| r.feb_covered).sum();
    let feb_pay: i64 = comp.iter().map(|r| r.feb_payroll_cents).sum();
    assert_eq!(feb_cov, 44);
    assert_eq!(feb_pay, 24_929_000);
    for row in comp {
        let actual: i64 = workers
            .iter()
            .filter(|w| w.estamento == row.estamento)
            .map(WorkerRecord::total_cents)
            .sum();
        assert_eq!(actual, row.feb_payroll_cents, "{}", row.estamento);
    }
}

#[test]
fn audit_fix_and_undo_mutate_worker_cleanly() {
    let mut workers = demo_workers();
    let mut audit = demo_audit_items(&workers);

    let idx_ci = audit
        .iter()
        .position(|a| a.rule == "ci-sin-cero")
        .unwrap_or(0);
    apply_audit_fix(&mut workers, &mut audit[idx_ci]);
    let et2 = workers.iter().find(|w| w.plaza == "ET-003");
    assert!(et2.is_some_and(|w| w.ci == "03041234517" && ci_shape_ok(&w.ci)));
    undo_audit_change(&mut workers, &mut audit[idx_ci]);
    let et2 = workers.iter().find(|w| w.plaza == "ET-003");
    assert!(et2.is_some_and(|w| w.ci == "3041234517"));

    let idx_grp = audit
        .iter()
        .position(|a| a.rule == "grupo-invalido")
        .unwrap_or(0);
    apply_audit_fix(&mut workers, &mut audit[idx_grp]);
    assert!(workers
        .iter()
        .find(|w| w.plaza == "TC-001")
        .is_some_and(|w| w.salary_group == "XI"));
    undo_audit_change(&mut workers, &mut audit[idx_grp]);
    assert!(workers
        .iter()
        .find(|w| w.plaza == "TC-001")
        .is_some_and(|w| w.salary_group == "X1"));
}

#[test]
fn age_sex_distribution_sums_unique_persons() {
    let workers = demo_workers();
    let dist = age_sex_distribution(&workers);
    let total_f: usize = dist.iter().map(|(_, f, _)| *f).sum();
    let total_m: usize = dist.iter().map(|(_, _, m)| *m).sum();
    assert_eq!(total_f + total_m, 41);
}

#[test]
fn scales_cover_groups_iv_through_xxv() {
    let scales = demo_scales();
    assert_eq!(scales.len(), 22);
    assert_eq!(scales[0].group, "IV");
    assert_eq!(scales[21].group, "XXV");
    assert!(scales.iter().all(|s| s.total_cents() > s.base_cents));
}

#[test]
fn auth_argon2_recovery_and_permissions() {
    let mut users = demo_users();
    assert!(is_argon2_hash(&users[0].password_hash));
    assert!(authenticate(&users, "admin", "Admin123!").is_some());
    assert!(authenticate(&users, "admin", "wrong").is_none());
    assert!(authenticate(&users, "consulta", "Lectura123!").is_some());

    // Código de recuperación normalizado sin guiones e insensible a mayúsculas.
    assert!(verify_recovery_for_user(&users[0], "test-reco-very-1234"));
    assert!(!verify_recovery_for_user(&users[0], "WRONG-CODE"));

    let generated = generate_recovery_code();
    assert_eq!(normalize_recovery_code(&generated).len(), 16);

    assert!(can_access_page(Role::Admin, NavPage::ImportarExportar));
    assert!(can_access_page(Role::Admin, NavPage::Usuarios));
    assert!(can_user_export(&users[0]));
    assert!(can_user_edit_workers(&users[0]));

    assert!(!can_access_page(Role::Reader, NavPage::ImportarExportar));
    assert!(!can_access_page(Role::Reader, NavPage::Usuarios));
    assert!(!can_user_edit_workers(&users[1]));
    assert!(!can_user_export(&users[1]));
    users[1].can_export = true;
    assert!(can_user_export(&users[1]));

    users[1].active = false;
    assert!(authenticate(&users, "consulta", "Lectura123!").is_none());
}

#[test]
fn plantilla_filters_grouping_sorting_and_plaza_suggestion() {
    let workers = demo_workers();
    let audit = demo_audit_items(&workers);
    let schema = default_schema_columns();
    let err_plazas: HashSet<&str> = audit
        .iter()
        .filter(|a| a.is_open())
        .map(|a| a.plaza.as_str())
        .collect();

    assert_eq!(suggest_next_plaza(&workers, "Médicos"), "M-011");
    assert_eq!(suggest_next_plaza(&workers, "Administrativos"), "AD-005");

    let mission = PlantillaFilter {
        only_mission: true,
        ..PlantillaFilter::default()
    };
    assert_eq!(
        workers
            .iter()
            .filter(|w| mission.matches(w, &err_plazas))
            .count(),
        3
    );

    let errors_only = PlantillaFilter {
        only_errors: true,
        ..PlantillaFilter::default()
    };
    assert_eq!(
        workers
            .iter()
            .filter(|w| errors_only.matches(w, &err_plazas))
            .count(),
        8
    );

    let mut refs: Vec<&WorkerRecord> = workers.iter().filter(|w| !w.vacant).collect();
    sort_workers(&mut refs, SortColumn::Total, false);
    assert_eq!(refs[0].plaza, "C-001");
    sort_workers(&mut refs, SortColumn::Total, true);
    assert_eq!(refs[0].plaza, "AD-004");

    let by_cat = summarize_worker_groups(&refs, GroupByField::Categoria, &schema);
    assert!(!by_cat.is_empty());
    let total_rows: usize = by_cat.iter().map(|g| g.plazas).sum();
    assert_eq!(total_rows, refs.len());
}

#[test]
fn harmonize_accent_keeps_accessible_contrast() {
    let brown_win = (184, 108, 59);
    let dark_tone = harmonize_accent_rgb(brown_win, true);
    let light_tone = harmonize_accent_rgb(brown_win, false);
    assert!(dark_tone.0 > light_tone.0);
    let l_dark = hsl_lightness(dark_tone);
    let l_light = hsl_lightness(light_tone);
    assert!((0.52..=0.72).contains(&l_dark));
    assert!((0.28..=0.48).contains(&l_light));
}

#[test]
fn preferences_round_trip_and_reg_parser() {
    let mut prefs = Preferences {
        theme: ThemeMode::Dark,
        accent: AccentPreset::Violet,
        density: DensityMode::Compact,
        text_scale: TextScale::Large,
        reduce_transparency: true,
        nomina_sort_col: 4,
        nomina_sort_asc: false,
        nomina_group_by: GroupByField::Categoria,
        cargo_display_mode: CargoDisplayMode::UnderName,
        comp_sort_col: 5,
        comp_sort_asc: false,
        scale_sort_col: 1,
        scale_sort_asc: false,
        activity_sort_col: 1,
        activity_sort_asc: true,
        ..Preferences::default()
    };
    prefs.nomina_hidden_cols.insert("ci".to_string());
    prefs.nomina_align[2] = ColAlign::Left;
    prefs.comp_align[0] = ColAlign::Center;
    let parsed = Preferences::from_conf(&prefs.to_conf());
    assert_eq!(parsed.theme, prefs.theme);
    assert_eq!(parsed.nomina_group_by, GroupByField::Categoria);
    assert_eq!(parsed.cargo_display_mode, CargoDisplayMode::UnderName);
    assert!(parsed.nomina_hidden_cols.contains("ci"));

    let sample = concat!(
        "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\DWM\n",
        "    AccentColor    REG_DWORD    0xffd47800\n",
    );
    assert_eq!(parse_reg_accent_color(sample), Some((0x00, 0x78, 0xd4)));
}

#[test]
fn fixed_schema_and_all_column_sorting() {
    let workers = demo_workers();
    assert_eq!(FIXED_EXCEL_COLUMNS.len(), 23);
    let tpl = build_clean_template_tsv();
    assert_eq!(tpl.trim_end().split('\t').count(), 23);
    let mut refs: Vec<&WorkerRecord> = workers.iter().filter(|w| !w.vacant).collect();
    sort_workers(&mut refs, SortColumn::Group, true);
    assert!(roman_group_rank(&refs[0].salary_group) <= roman_group_rank(&refs[1].salary_group));
    sort_workers(&mut refs, SortColumn::Ci, true);
    assert!(refs[0].ci <= refs[1].ci);
    sort_workers(&mut refs, SortColumn::Category, true);
    assert!(refs[0].category <= refs[1].category);
    sort_workers(&mut refs, SortColumn::Cargo, true);
    assert!(refs[0].cargo.to_lowercase() <= refs[1].cargo.to_lowercase());
}

#[test]
fn csv_export_with_custom_schema_and_header_mapping() {
    let mut workers = demo_workers();
    workers[0].extra_cents.insert("bono_extra".to_string(), 15_000);
    let mut schema = default_schema_columns();
    schema.push(make_col(
        "bono_extra",
        "Bono Demo",
        SchemaDataType::Money,
        "",
        50,
        true,
        true,
        "",
        false,
        false,
    ));
    let audit = demo_audit_items(&workers);
    let csv = build_export_csv_with_schema(&workers, &schema);
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.lines().next().unwrap_or("").contains("Bono Demo"));
    assert_eq!(csv.lines().count(), 48);

    let err_csv = build_errors_export_csv(&audit);
    assert_eq!(err_csv.lines().count(), 9);
    let err_tsv = build_errors_export_tsv(&audit);
    assert_eq!(err_tsv.lines().count(), 9);

    let sample_headers = vec![
        "Nombre y apellidos".to_string(),
        "Cat".to_string(),
        "CI".to_string(),
        "Grupo salarial".to_string(),
        "Total a cobrar".to_string(),
    ];
    let matched = match_headers_to_fixed_schema(&sample_headers);
    assert_eq!(matched.len(), FIXED_EXCEL_COLUMNS.len());
    assert_eq!(matched.iter().filter(|&&m| m).count(), 5);
    assert_eq!(format_file_size(2048), "2 KB");
}

#[test]
fn xlsx_round_trip_and_multimonth_compare() {
    let workers = demo_workers();
    let schema = default_schema_columns();
    let tmp = std::env::temp_dir().join("rh_salud_roundtrip_test.xlsx");
    export_months_xlsx_with_schema(&tmp, &[("Plantilla y Nómina", &workers)], &schema)
        .expect("export xlsx");
    let preview = inspect_import_file(&tmp).expect("read xlsx with calamine");
    let _ = fs::remove_file(&tmp);
    assert_eq!(preview.matched_columns, 23);
    assert_eq!(preview.parsed_workers.len(), 47);

    let closed = build_closed_snapshots(&workers);
    assert_eq!(closed.len(), 2);
    assert!(closed.iter().all(|s| s.closed));
    let (_, movs, altas, bajas, jan_c, feb_c) =
        compare_snapshots(&closed[1].workers, &workers, &schema);
    assert_eq!(jan_c, 43);
    assert_eq!(feb_c, 44);
    assert_eq!(altas, 2);
    assert_eq!(bajas, 1);
    assert!(!movs.is_empty());

    let mut copy = workers.clone();
    let mut scales = demo_scales();
    scales[0].base_cents += 10_000;
    let _ = recalculate_workers_from_scales(&mut copy, &scales, TEST_ACTIVE_PERIOD);
    assert_eq!(closed[1].workers.len(), 47);
}

#[test]
fn import_fixes_firmat_empty_group_quoted_csv_and_invalid_money() {
    // 1. Trabajador apellidado "Firmat" no debe desaparecer y grupo vacío no inventa "XV".
    // 2. Importe inválido ("ABC") no debe silenciarse a 0; va a auditoría.
    // 3. Campos CSV con comillas y comas internas se leen con crate csv.
    let csv_body = concat!(
        "Nombre y apellidos,Cat,Grupo salarial,CI,Cargo,Salario escala,Total a cobrar\n",
        "\"Firmat Pérez, Ana\",T,,85010112345,Médico,\"4.500,00\",4.500\n",
        "\"López, Bruno\",A,X,90020212345,Auxiliar,INVALIDO,200\n",
    );
    let tmp = std::env::temp_dir().join("rh_salud_import_edge_test.csv");
    fs::write(&tmp, csv_body).expect("write test csv");

    let comma_locale = LocaleNumberFormat {
        decimal_sep: ',',
        thousand_sep: '.',
        short_date_pattern: "dd/MM/yyyy".to_string(),
        source_label: "Test ES".to_string(),
    };
    let summary =
        inspect_import_file_with_options(&tmp, &comma_locale, None).expect("inspect csv");
    let _ = fs::remove_file(&tmp);

    let workers = &summary.parsed_workers;
    assert_eq!(workers.len(), 2);
    assert!(workers[0].full_name.contains("Firmat"));
    assert_eq!(workers[0].salary_group, "");
    assert_eq!(workers[0].basic_cents, 450_000);
    assert_eq!(workers[0].reported_total_cents, Some(450_000));
    assert!(summary.sheets[0]
        .money_errors
        .iter()
        .any(|e| e.plaza == workers[1].plaza && e.raw_value == "INVALIDO"));

    let audit = rebuild_audit_items_with_errors(
        workers,
        &[],
        &summary.sheets[0].money_errors,
    );
    assert!(audit.iter().any(|a| a.rule == "importe-invalido"));
    assert!(audit.iter().any(|a| a.rule == "grupo-invalido"));
}

#[test]
fn real_layout_skips_counted_separators_and_resets_vinculo_and_keeps_firmat() {
    let make_row = |cols: &[&str]| -> Vec<String> {
        let mut r = vec![String::new(); 26];
        for (i, v) in cols.iter().enumerate() {
            r[i] = (*v).to_string();
        }
        r
    };
    let rows = vec![
        make_row(&["Nombre", "Cat", "Grupo", "CI", "Cargo", "Salario"]),
        make_row(&["", "Cat", "Grupo", "CI", "Cargo", "Escala"]),
        make_row(&["1 Cuadros"]),
        make_row(&[
            "Persona Demo A",
            "C",
            "XXII",
            "80010112345",
            "Director",
            "5600",
        ]),
        make_row(&["2 - Médicos"]),
        make_row(&[
            "Firmat Demo B",
            "T",
            "XXI",
            "81020223456",
            "Especialista",
            "5200",
        ]),
        make_row(&["1 Pluriempleo"]),
        make_row(&[
            "Persona Demo C",
            "T",
            "XX",
            "82030334567",
            "Médico",
            "4900",
        ]),
        make_row(&["1) Estomatólogos"]),
        make_row(&[
            "Persona Demo D",
            "T",
            "",
            "83040445678",
            "Estomatólogo",
            "4800",
        ]),
    ];
    let locale = LocaleNumberFormat {
        decimal_sep: '.',
        thousand_sep: ',',
        short_date_pattern: "MM/dd/yyyy".to_string(),
        source_label: "Test".to_string(),
    };
    let tmp = std::env::temp_dir().join("rh_salud_real_layout_test.csv");
    let mut csv_data = String::new();
    for r in &rows {
        csv_data.push_str(&r.join("\t"));
        csv_data.push('\n');
    }
    fs::write(&tmp, csv_data).expect("write tsv");
    let summary = inspect_import_file_with_options(&tmp, &locale, None).expect("inspect tsv");
    let _ = fs::remove_file(&tmp);

    let workers = &summary.sheets[0].workers;
    assert_eq!(workers.len(), 4);
    assert_eq!(workers[0].estamento, "Cuadros");
    assert_eq!(workers[0].vinculo, "Plantilla");
    assert_eq!(workers[1].full_name, "Firmat Demo B");
    assert_eq!(workers[1].estamento, "Médicos");
    assert_eq!(workers[2].vinculo, "Pluriempleo");
    assert_eq!(workers[3].estamento, "Estomatólogos");
    assert_eq!(workers[3].vinculo, "Plantilla");
    assert_eq!(workers[3].salary_group, "");
}

#[test]
fn canonical_payroll_matches_across_views() {
    let workers = demo_workers();
    let schema = default_schema_columns();
    let audit = demo_audit_items(&workers);
    let stats = compute_dashboard_stats_with_schema(&workers, &audit, &schema);
    let plantilla_sum: i64 = workers
        .iter()
        .map(|w| w.total_cents_with_schema(&schema))
        .sum();
    let kpi_widget = &default_dashboard_widgets()[0];
    let kpi_txt = compute_widget_kpi(kpi_widget, &workers, &schema);
    assert_eq!(stats.total_payroll_cents, plantilla_sum);
    assert_eq!(kpi_txt, format_cents(plantilla_sum));
}

#[test]
fn safe_formula_evaluates_and_blocks_cycles() {
    let val = eval_safe_formula("(salario_escala_cents + 100) * 2 / 4", &|k| {
        if k == "salario_escala_cents" {
            500.0
        } else {
            0.0
        }
    })
    .unwrap();
    assert!((val - 300.0).abs() < 0.001);
    let zero = eval_safe_formula("100 / 0", &|_| 0.0).unwrap();
    assert!((zero - 0.0).abs() < 0.001);
    let mut schema = default_schema_columns();
    let mut a = make_col(
        "calc_a",
        "A",
        SchemaDataType::Calculated,
        "",
        30,
        true,
        false,
        "",
        false,
        false,
    );
    a.formula_expr = "calc_b + 1".to_string();
    let mut b = make_col(
        "calc_b",
        "B",
        SchemaDataType::Calculated,
        "",
        31,
        true,
        false,
        "",
        false,
        false,
    );
    b.formula_expr = "calc_a + 1".to_string();
    schema.push(a);
    schema.push(b);
    assert!(validate_formula_no_cycles("calc_a", "calc_b + 1", &schema).is_err());
}

#[test]
fn app_data_dir_points_to_localappdata_never_roaming_appdata() {
    let dir = app_data_dir();
    let s = dir.to_string_lossy();
    assert!(s.ends_with("RH-Salud"));
    assert!(!s.contains("Roaming"));
}

#[test]
fn mapping_overrides_can_be_passed_during_import() {
    let mut overrides = HashMap::new();
    overrides.insert("nombre_apellidos".to_string(), "Colaborador".to_string());
    overrides.insert("ci".to_string(), "Documento".to_string());
    overrides.insert("salario_escala_cents".to_string(), "Base".to_string());

    let csv_body = "Colaborador,Documento,Base\n\"Pérez, Juan\",85010112345,3500\n";
    let tmp = std::env::temp_dir().join("rh_salud_override_test.csv");
    fs::write(&tmp, csv_body).expect("write csv");
    let locale = LocaleNumberFormat::default();
    let summary =
        inspect_import_file_with_options(&tmp, &locale, Some(&overrides)).expect("inspect");
    let _ = fs::remove_file(&tmp);
    assert_eq!(summary.parsed_workers.len(), 1);
    assert_eq!(summary.parsed_workers[0].full_name, "Pérez, Juan");
    assert_eq!(summary.parsed_workers[0].basic_cents, 350_000);
}
