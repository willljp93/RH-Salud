use std::collections::{HashMap, HashSet};

use crate::core::locale::format_cents;
use crate::core::model::WorkerRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "ERROR",
            Severity::Warning => "AVISO",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MoneyCellError {
    pub plaza: String,
    pub worker_name: String,
    pub col_label: String,
    pub raw_value: String,
}

/// Detecta CI repetidos entre trabajadores activos.
pub fn duplicate_ci_findings(cis: &[&str]) -> Vec<AuditFinding> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for ci in cis {
        let ci = ci.trim();
        if !ci.is_empty() {
            *counts.entry(ci).or_insert(0) += 1;
        }
    }
    let mut findings: Vec<AuditFinding> = counts
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(ci, n)| AuditFinding {
            rule: "ci-duplicado",
            severity: Severity::Error,
            message: format!("El CI {ci} aparece {n} veces en la plantilla activa."),
        })
        .collect();
    findings.sort_by(|a, b| a.message.cmp(&b.message));
    findings
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditFixKind {
    FillTotal,
    PrependZero,
    FixGroupXi,
    RecalculateSum,
    VerifyLink,
    ConfirmNote,
    FixInvalidMoney,
}

#[derive(Debug, Clone)]
pub struct AuditItem {
    pub id: usize,
    pub rule: String,
    pub title: String,
    pub severity: Severity,
    pub plaza: String,
    pub worker_name: String,
    pub message: String,
    pub actual_value: String,
    pub suggested_value: String,
    pub fix_label: String,
    pub fix_kind: AuditFixKind,
    pub resolved: bool,
    pub ignored: bool,
    pub ignore_reason: String,
}

impl AuditItem {
    pub fn is_open(&self) -> bool {
        !self.resolved && !self.ignored
    }
}

pub fn apply_audit_fix(workers: &mut [WorkerRecord], item: &mut AuditItem) {
    if let Some(w) = workers.iter_mut().find(|w| w.plaza == item.plaza) {
        match item.fix_kind {
            AuditFixKind::FillTotal | AuditFixKind::RecalculateSum => {
                w.reported_total_cents = None;
            }
            AuditFixKind::PrependZero => {
                let trimmed = w.ci.trim();
                if trimmed.len() == 10 && trimmed.chars().all(|c| c.is_ascii_digit()) {
                    w.ci = format!("0{trimmed}");
                }
            }
            AuditFixKind::FixGroupXi => {
                if w.salary_group == "X1" {
                    w.salary_group = "XI".to_string();
                } else if w.salary_group.trim().is_empty() {
                    w.salary_group = "REVISAR".to_string();
                }
            }
            AuditFixKind::VerifyLink
            | AuditFixKind::ConfirmNote
            | AuditFixKind::FixInvalidMoney => {}
        }
    }
    item.resolved = true;
    item.ignored = false;
    item.ignore_reason.clear();
}

pub fn undo_audit_change(workers: &mut [WorkerRecord], item: &mut AuditItem) {
    if !item.resolved {
        item.ignored = false;
        item.ignore_reason.clear();
        return;
    }
    if let Some(w) = workers.iter_mut().find(|w| w.plaza == item.plaza) {
        match item.fix_kind {
            AuditFixKind::FillTotal => w.reported_total_cents = Some(0),
            AuditFixKind::RecalculateSum => {
                w.reported_total_cents = crate::core::locale::parse_cents(&item.actual_value)
                    .or(Some(w.computed_total_cents()));
            }
            AuditFixKind::PrependZero => {
                if let Some(stripped) = w.ci.strip_prefix('0').filter(|s| s.len() == 10) {
                    w.ci = stripped.to_string();
                }
            }
            AuditFixKind::FixGroupXi => {
                if item.actual_value == "X1" {
                    w.salary_group = "X1".to_string();
                } else if item.actual_value == "Vacío" {
                    w.salary_group.clear();
                }
            }
            AuditFixKind::VerifyLink
            | AuditFixKind::ConfirmNote
            | AuditFixKind::FixInvalidMoney => {}
        }
    }
    item.resolved = false;
    item.ignored = false;
    item.ignore_reason.clear();
}

pub fn audit_kind_label(rule: &str) -> &'static str {
    match rule {
        "ci-sin-cero" | "ci-duplicado" => "CI",
        "total-vacio" | "suma-no-cuadra" => "Totales",
        "grupo-invalido" => "Escala",
        "importe-invalido" => "Importe",
        _ => "Vínculo",
    }
}

pub fn audit_error_mapping(rule: &str) -> (&'static str, &'static str) {
    match rule {
        "total-vacio" | "suma-no-cuadra" => ("Total a cobrar", "total_a_cobrar_cents"),
        "ci-sin-cero" | "ci-duplicado" => ("CI", "ci"),
        "grupo-invalido" => ("Grupo salarial", "grupo_salarial"),
        "importe-invalido" => ("Columna monetaria", "importe_cents"),
        _ => ("Vínculo / Misión", "vinculo"),
    }
}

pub fn rebuild_audit_items(workers: &[WorkerRecord], prev: &[AuditItem]) -> Vec<AuditItem> {
    rebuild_audit_items_with_errors(workers, prev, &[])
}

/// Reconstruye alertas de auditoría reales sobre la plantilla activa, incluyendo importes inválidos.
pub fn rebuild_audit_items_with_errors(
    workers: &[WorkerRecord],
    prev: &[AuditItem],
    money_errors: &[MoneyCellError],
) -> Vec<AuditItem> {
    let ignored_map: HashMap<(String, String), String> = prev
        .iter()
        .filter(|a| a.ignored)
        .map(|a| ((a.rule.clone(), a.plaza.clone()), a.ignore_reason.clone()))
        .collect();

    let mut items = Vec::new();
    let mut next_id = 1usize;
    let valid_groups: HashSet<&str> = [
        "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII",
        "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV", "XXV",
    ]
    .into_iter()
    .collect();

    for me in money_errors {
        let key = ("importe-invalido".to_string(), me.plaza.clone());
        let ignored = ignored_map.contains_key(&key);
        let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
        items.push(AuditItem {
            id: next_id,
            rule: "importe-invalido".to_string(),
            title: format!("Importe inválido en {}", me.col_label),
            severity: Severity::Error,
            plaza: me.plaza.clone(),
            worker_name: me.worker_name.clone(),
            message: format!(
                "La celda '{}' en {} no es un importe válido según la configuración regional.",
                me.raw_value, me.col_label
            ),
            actual_value: me.raw_value.clone(),
            suggested_value: "Revisar en plantilla".to_string(),
            fix_label: "Marcar revisado".to_string(),
            fix_kind: AuditFixKind::FixInvalidMoney,
            resolved: false,
            ignored,
            ignore_reason,
        });
        next_id += 1;
    }

    let mut ci_map: HashMap<&str, Vec<&WorkerRecord>> = HashMap::new();
    for w in workers.iter().filter(|w| !w.vacant) {
        let ci = w.ci.trim();
        if !ci.is_empty() {
            ci_map.entry(ci).or_default().push(w);
        }
        if w.reported_total_cents == Some(0) {
            let calc = format_cents(w.total_cents());
            let key = ("total-vacio".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "total-vacio".to_string(),
                title: "Total a cobrar vacío en Excel".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: format!("La fila no trae total en Excel; los conceptos suman {calc}."),
                actual_value: "Vacío".to_string(),
                suggested_value: calc,
                fix_label: "Completar total".to_string(),
                fix_kind: AuditFixKind::FillTotal,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        } else if let Some(rep) = w.reported_total_cents {
            let calc = w.total_cents();
            if rep != calc {
                let diff = format_cents(rep - calc);
                let key = ("suma-no-cuadra".to_string(), w.plaza.clone());
                let ignored = ignored_map.contains_key(&key);
                let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
                items.push(AuditItem {
                    id: next_id,
                    rule: "suma-no-cuadra".to_string(),
                    title: "Total del Excel no cuadra con la suma".to_string(),
                    severity: Severity::Error,
                    plaza: w.plaza.clone(),
                    worker_name: w.full_name.clone(),
                    message: format!(
                        "El Excel indica {}, pero la suma real da {} (dif. {diff}).",
                        format_cents(rep),
                        format_cents(calc)
                    ),
                    actual_value: format_cents(rep),
                    suggested_value: format_cents(calc),
                    fix_label: "Recalcular suma".to_string(),
                    fix_kind: AuditFixKind::RecalculateSum,
                    resolved: false,
                    ignored,
                    ignore_reason,
                });
                next_id += 1;
            }
        }
        if !ci.is_empty() && ci.len() == 10 && ci.chars().all(|c| c.is_ascii_digit()) {
            let key = ("ci-sin-cero".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "ci-sin-cero".to_string(),
                title: "CI sin cero inicial (10 dígitos)".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: "Al importar desde Excel se perdió el cero inicial del CI.".to_string(),
                actual_value: ci.to_string(),
                suggested_value: format!("0{ci}"),
                fix_label: "Anteponer cero inicial".to_string(),
                fix_kind: AuditFixKind::PrependZero,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        }
        if !valid_groups.contains(w.salary_group.as_str()) {
            let actual = if w.salary_group.trim().is_empty() {
                "Vacío".to_string()
            } else {
                w.salary_group.clone()
            };
            let suggestion = if w.salary_group == "X1" {
                "XI"
            } else {
                "Revisar"
            };
            let key = ("grupo-invalido".to_string(), w.plaza.clone());
            let ignored = ignored_map.contains_key(&key);
            let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
            items.push(AuditItem {
                id: next_id,
                rule: "grupo-invalido".to_string(),
                title: "Grupo salarial no válido o vacío".to_string(),
                severity: Severity::Error,
                plaza: w.plaza.clone(),
                worker_name: w.full_name.clone(),
                message: if w.salary_group.trim().is_empty() {
                    "La fila no indica grupo salarial (IV–XXV).".to_string()
                } else {
                    format!(
                        "El grupo '{}' no pertenece a la escala oficial IV–XXV.",
                        w.salary_group
                    )
                },
                actual_value: actual,
                suggested_value: suggestion.to_string(),
                fix_label: "Corregir grupo".to_string(),
                fix_kind: AuditFixKind::FixGroupXi,
                resolved: false,
                ignored,
                ignore_reason,
            });
            next_id += 1;
        }
    }

    let mut dup_cis: Vec<&str> = ci_map
        .iter()
        .filter(|(_, list)| list.len() > 1)
        .map(|(&ci, _)| ci)
        .collect();
    dup_cis.sort_unstable();
    for ci in dup_cis {
        let list = &ci_map[ci];
        let all_pluri = list
            .iter()
            .all(|w| w.vinculo == "Pluriempleo" || w.plaza == "M-001");
        let w = list[0];
        let rule = if all_pluri {
            "pluriempleo-dup"
        } else {
            "ci-duplicado"
        };
        let key = (rule.to_string(), w.plaza.clone());
        let ignored = ignored_map.contains_key(&key);
        let ignore_reason = ignored_map.get(&key).cloned().unwrap_or_default();
        items.push(AuditItem {
            id: next_id,
            rule: rule.to_string(),
            title: format!("CI repetido en {} plazas", list.len()),
            severity: if all_pluri {
                Severity::Warning
            } else {
                Severity::Error
            },
            plaza: w.plaza.clone(),
            worker_name: w.full_name.clone(),
            message: format!("El CI {ci} aparece en {} registros activos.", list.len()),
            actual_value: ci.to_string(),
            suggested_value: "Verificar vínculo".to_string(),
            fix_label: "Confirmar vínculo".to_string(),
            fix_kind: AuditFixKind::VerifyLink,
            resolved: false,
            ignored,
            ignore_reason,
        });
        next_id += 1;
    }

    items
}

pub fn build_errors_export_tsv(audit: &[AuditItem]) -> String {
    let mut out = String::from(
        "Plaza\tTrabajador\tSeveridad\tRegla\tColumna Excel\tColumna fija BD\t\
         Valor actual\tSugerencia\tDetalle\n",
    );
    for a in audit.iter().filter(|item| item.is_open()) {
        let (col_name, db_col) = audit_error_mapping(&a.rule);
        let row = [
            a.plaza.as_str(),
            a.worker_name.as_str(),
            a.severity.label(),
            a.rule.as_str(),
            col_name,
            db_col,
            a.actual_value.as_str(),
            a.suggested_value.as_str(),
            a.message.as_str(),
        ];
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

pub fn build_errors_export_csv(audit: &[AuditItem]) -> String {
    let mut wtr = csv::WriterBuilder::new().from_writer(Vec::new());
    let _ = wtr.write_record([
        "Plaza",
        "Trabajador",
        "Severidad",
        "Regla",
        "Columna Excel",
        "Columna fija BD",
        "Valor actual",
        "Sugerencia",
        "Detalle",
    ]);
    for a in audit.iter().filter(|item| item.is_open()) {
        let (col_name, db_col) = audit_error_mapping(&a.rule);
        let _ = wtr.write_record([
            a.plaza.as_str(),
            a.worker_name.as_str(),
            a.severity.label(),
            a.rule.as_str(),
            col_name,
            db_col,
            a.actual_value.as_str(),
            a.suggested_value.as_str(),
            a.message.as_str(),
        ]);
    }
    let bytes = wtr.into_inner().unwrap_or_default();
    let body = String::from_utf8(bytes).unwrap_or_default();
    format!("\u{feff}{body}")
}
