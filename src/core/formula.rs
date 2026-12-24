use std::collections::HashSet;

use crate::core::schema::{SchemaColumnDef, SchemaDataType};

struct FormulaParser<'a> {
    src: &'a [u8],
    pos: usize,
    lookup: &'a dyn Fn(&str) -> f64,
    refs: Vec<String>,
}

impl<'a> FormulaParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut val = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.src.get(self.pos) {
                Some(b'+') => {
                    self.pos += 1;
                    val += self.parse_term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    val -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut val = self.parse_factor()?;
        loop {
            self.skip_ws();
            match self.src.get(self.pos) {
                Some(b'*') => {
                    self.pos += 1;
                    val *= self.parse_factor()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let denom = self.parse_factor()?;
                    val = if denom.abs() < f64::EPSILON {
                        0.0
                    } else {
                        val / denom
                    };
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_factor(&mut self) -> Result<f64, String> {
        self.skip_ws();
        match self.src.get(self.pos) {
            Some(b'+') => {
                self.pos += 1;
                self.parse_factor()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_factor()?)
            }
            Some(b'(') => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                self.skip_ws();
                if self.src.get(self.pos) == Some(&b')') {
                    self.pos += 1;
                    Ok(inner)
                } else {
                    Err("Falta paréntesis de cierre ')' en la fórmula.".to_string())
                }
            }
            Some(b'0'..=b'9' | b'.') => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.')
                {
                    self.pos += 1;
                }
                let tok = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| "Número inválido en la fórmula.".to_string())?;
                tok.parse::<f64>()
                    .map_err(|_| format!("Número inválido en la fórmula: {tok}"))
            }
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_alphanumeric() || self.src[self.pos] == b'_')
                {
                    self.pos += 1;
                }
                let ident = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| "Identificador inválido en la fórmula.".to_string())?;
                self.refs.push(ident.to_string());
                Ok((self.lookup)(ident))
            }
            Some(&ch) => Err(format!(
                "Carácter no permitido en la fórmula: '{}'",
                ch as char
            )),
            None => Err("La fórmula está incompleta.".to_string()),
        }
    }
}

pub fn eval_safe_formula(expr: &str, lookup: &dyn Fn(&str) -> f64) -> Result<f64, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok(0.0);
    }
    let mut parser = FormulaParser {
        src: trimmed.as_bytes(),
        pos: 0,
        lookup,
        refs: Vec::new(),
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos < parser.src.len() {
        return Err("La fórmula contiene texto inesperado al final.".to_string());
    }
    if val.is_finite() {
        Ok(val)
    } else {
        Ok(0.0)
    }
}

pub fn extract_formula_refs(expr: &str) -> Result<Vec<String>, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let noop = |_k: &str| 0.0;
    let mut parser = FormulaParser {
        src: trimmed.as_bytes(),
        pos: 0,
        lookup: &noop,
        refs: Vec::new(),
    };
    let _ = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos < parser.src.len() {
        return Err("La fórmula contiene texto inesperado al final.".to_string());
    }
    Ok(parser.refs)
}

pub fn validate_formula_no_cycles(
    target_key: &str,
    expr: &str,
    schema: &[SchemaColumnDef],
) -> Result<(), String> {
    let refs = extract_formula_refs(expr)?;
    let mut stack: Vec<String> = refs.clone();
    let mut visited: HashSet<String> = HashSet::new();
    while let Some(r) = stack.pop() {
        if r == target_key {
            return Err("Referencia circular detectada en la fórmula.".to_string());
        }
        if !visited.insert(r.clone()) {
            continue;
        }
        if let Some(col) = schema.iter().find(|c| c.key == r) {
            if col.data_type == SchemaDataType::Calculated && !col.formula_expr.trim().is_empty() {
                if let Ok(sub_refs) = extract_formula_refs(&col.formula_expr) {
                    stack.extend(sub_refs);
                }
            }
        }
    }
    Ok(())
}
