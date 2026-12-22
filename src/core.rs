//! Núcleo puro de RH Salud: sin interfaz, sin red y sin datos reales.
//!
//! Reglas que este módulo protege desde el primer día:
//! - El dinero se maneja en centavos enteros, nunca en flotantes.
//! - El carnet de identidad (CI) se guarda como texto, nunca como número.
//! - Las reglas de auditoría devuelven hallazgos explicables, no solo conteos.

use std::collections::HashMap;

/// Formatea centavos enteros como importe con dos decimales y separador de miles.
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    let whole_str = whole.to_string();
    let mut grouped = String::new();
    for (i, ch) in whole_str.chars().enumerate() {
        if i > 0 && (whole_str.len() - i).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(ch);
    }
    format!("{sign}{grouped}.{frac:02}")
}

/// Un hallazgo de auditoría listo para mostrarse en lenguaje llano.
// Todavía sin conectar a la interfaz; lo cubren los tests del núcleo.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Detecta CI repetidos entre trabajadores activos.
/// Un CI vacío no cuenta como duplicado: eso es otro hallazgo.
#[allow(dead_code)]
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

/// Valida la forma básica de un CI cubano: 11 dígitos.
#[allow(dead_code)]
pub fn ci_shape_ok(ci: &str) -> bool {
    let ci = ci.trim();
    ci.len() == 11 && ci.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_cents_groups_thousands() {
        assert_eq!(format_cents(24_929_000), "249 290.00");
        assert_eq!(format_cents(0), "0.00");
        assert_eq!(format_cents(-12_345), "-123.45");
        assert_eq!(format_cents(5), "0.05");
    }

    #[test]
    fn duplicate_ci_detected_once_per_ci() {
        let findings = duplicate_ci_findings(&["85010112345", "90020254321", "85010112345", ""]);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Error);
    }

    #[test]
    fn ci_shape_requires_eleven_digits() {
        assert!(ci_shape_ok("85010112345"));
        assert!(!ci_shape_ok("8501011234"));
        assert!(!ci_shape_ok("8501011234a"));
        assert!(!ci_shape_ok(""));
    }
}
