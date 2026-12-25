#[derive(Debug, Clone, Copy)]
pub struct FixedSchemaField {
    pub excel_header: &'static str,
    pub db_column: &'static str,
    pub data_type: &'static str,
    pub role: &'static str,
}

pub const FIXED_EXCEL_COLUMNS: &[FixedSchemaField] = &[
    FixedSchemaField {
        excel_header: "Mes / Snapshot",
        db_column: "period",
        data_type: "TEXT (YYYY-MM)",
        role: "Snapshot mensual",
    },
    FixedSchemaField {
        excel_header: "Plaza",
        db_column: "plaza",
        data_type: "TEXT",
        role: "Organización",
    },
    FixedSchemaField {
        excel_header: "Estamento",
        db_column: "estamento",
        data_type: "TEXT",
        role: "Agrupación fija",
    },
    FixedSchemaField {
        excel_header: "Vínculo / Misión",
        db_column: "vinculo / in_mission",
        data_type: "TEXT / BOOL",
        role: "Relación laboral",
    },
    FixedSchemaField {
        excel_header: "Nombre y apellidos",
        db_column: "nombre_apellidos",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cat",
        db_column: "categoria",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Grupo salarial",
        db_column: "grupo_salarial",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "CI",
        db_column: "ci",
        data_type: "TEXT (11 dígitos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cargo actual",
        db_column: "cargo_actual",
        data_type: "TEXT",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Salario escala",
        db_column: "salario_escala_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Antigüedad (años)",
        db_column: "antiguedad_anios",
        data_type: "INTEGER",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Antigüedad (importe)",
        db_column: "antiguedad_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Cond. lab. especiales",
        db_column: "cond_laborales_especiales_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "SIUM",
        db_column: "sium_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Maestría",
        db_column: "maestria_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Categoría docente",
        db_column: "categoria_docente_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "A.S. DOC",
        db_column: "as_doc_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Pacientes hosp.",
        db_column: "pacientes_hosp_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "C. ESPC",
        db_column: "c_espc_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "G. ELEC",
        db_column: "g_elec_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Ptes. Hosp.",
        db_column: "ptes_hosp_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Guayabo",
        db_column: "guayabo_cents",
        data_type: "BIGINT (centavos)",
        role: "Excel original",
    },
    FixedSchemaField {
        excel_header: "Total a cobrar",
        db_column: "total_a_cobrar_cents",
        data_type: "BIGINT (NULL)",
        role: "Excel / Auditoría",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogKind {
    Estamento,
    Categoria,
    Vinculo,
    Cargo,
}

impl CatalogKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Estamento => "Estamentos",
            Self::Categoria => "Categorías",
            Self::Vinculo => "Vínculos",
            Self::Cargo => "Cargos",
        }
    }

    pub fn table_name(self) -> &'static str {
        match self {
            Self::Estamento => "cat_estamentos",
            Self::Categoria => "cat_categorias",
            Self::Vinculo => "cat_vinculos",
            Self::Cargo => "cat_cargos",
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Categoria,
            2 => Self::Vinculo,
            3 => Self::Cargo,
            _ => Self::Estamento,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: i64,
    pub kind: CatalogKind,
    pub code: String,
    pub name: String,
    pub plaza_prefix: String,
    pub match_aliases: String,
    pub default_estamento_id: Option<i64>,
    pub sort_order: i32,
    pub active: bool,
    pub note: String,
    pub is_system: bool,
}

pub fn default_catalog_entries() -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    let estamentos = [
        ("C", "Cuadros", "C", "cuadro,cuadros,dirigente", 1),
        ("M", "Médicos", "M", "medico,medicos", 2),
        ("E", "Estomatólogos", "E", "estomatologo,estomatologos", 3),
        (
            "ES",
            "Enfermería Superior",
            "ES",
            "enfermeria superior,enfermera superior,enfermeras superiores",
            4,
        ),
        (
            "ET",
            "Enfermería Técnica",
            "ET",
            "enfermeria tecnica,enfermera tecnica,enfermeras tecnicas",
            5,
        ),
        ("TG", "Tecnólogos", "TG", "tecnologo,tecnologos", 6),
        ("TC", "Técnicos", "TC", "tecnico,tecnicos", 7),
        ("OP", "Operarios", "OP", "operario,operarios", 8),
        ("SE", "Servicios", "SE", "servicio,servicios", 9),
        (
            "AD",
            "Administrativos",
            "AD",
            "administrativo,administrativos",
            10,
        ),
    ];
    for (code, name, prefix, aliases, ord) in estamentos {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Estamento,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: prefix.to_string(),
            match_aliases: aliases.to_string(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Estamento base del sistema".to_string(),
            is_system: true,
        });
    }
    let categorias = [
        ("C", "Cuadro", 1),
        ("T", "Técnico / Profesional", 2),
        ("O", "Operario", 3),
        ("S", "Servicios", 4),
        ("A", "Administrativo", 5),
    ];
    for (code, name, ord) in categorias {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Categoria,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Categoría ocupacional".to_string(),
            is_system: true,
        });
    }
    let vinculos = [
        ("PL", "Plantilla", 1),
        ("PE", "Pluriempleo", 2),
        ("CD", "Contrato", 3),
    ];
    for (code, name, ord) in vinculos {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Vinculo,
            code: code.to_string(),
            name: name.to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: ord,
            active: true,
            note: "Vínculo laboral".to_string(),
            is_system: true,
        });
    }
    let cargos = [
        "Director General",
        "Jefe de Servicio",
        "Médico Especialista",
        "Médico de Guardia",
        "Estomatólogo General",
        "Estomatólogo de Guardia",
        "Lic. Enfermería",
        "Enfermera Técnica de Sala",
        "Tecnólogo de Laboratorio",
        "Técnico en Farmacia",
        "Operario de Mantenimiento",
        "Auxiliar de Servicios",
        "Especialista en Recursos Humanos",
        "Contadora Principal",
    ];
    for (idx, name) in cargos.iter().enumerate() {
        out.push(CatalogEntry {
            id: 0,
            kind: CatalogKind::Cargo,
            code: format!("CRG-{:02}", idx + 1),
            name: (*name).to_string(),
            plaza_prefix: String::new(),
            match_aliases: String::new(),
            default_estamento_id: None,
            sort_order: (idx + 1) as i32,
            active: true,
            note: String::new(),
            is_system: false,
        });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaDataType {
    Text,
    LongText,
    Ci11,
    Integer,
    Decimal,
    Money,
    Boolean,
    Date,
    Catalog,
    Calculated,
}

impl SchemaDataType {
    pub fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::LongText => "longtext",
            Self::Ci11 => "ci",
            Self::Integer => "int",
            Self::Decimal => "decimal",
            Self::Money => "money",
            Self::Boolean => "bool",
            Self::Date => "date",
            Self::Catalog => "catalog",
            Self::Calculated => "calc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Texto",
            Self::LongText => "Texto largo",
            Self::Ci11 => "CI 11 díg.",
            Self::Integer => "Entero",
            Self::Decimal => "Decimal / %",
            Self::Money => "Dinero",
            Self::Boolean => "Sí / No",
            Self::Date => "Fecha",
            Self::Catalog => "Catálogo",
            Self::Calculated => "Calculado",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "longtext" | "texto_largo" => Self::LongText,
            "ci" => Self::Ci11,
            "int" | "integer" | "entero" => Self::Integer,
            "decimal" | "pct" | "porcentaje" => Self::Decimal,
            "money" | "dinero" => Self::Money,
            "bool" | "boolean" | "booleano" | "si_no" => Self::Boolean,
            "date" | "fecha" => Self::Date,
            "catalog" | "lista" | "catalogo" => Self::Catalog,
            "calc" | "calculado" => Self::Calculated,
            _ => Self::Text,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SchemaColumnDef {
    pub key: String,
    pub display_name: String,
    pub data_type: SchemaDataType,
    pub note: String,
    pub sort_order: i32,
    pub visible: bool,
    pub sum_in_total: bool,
    pub excel_source: String,
    pub is_provisional: bool,
    pub is_system: bool,
    pub required: bool,
    pub is_unique: bool,
    pub default_value: String,
    pub catalog_key: String,
    pub formula_expr: String,
    pub format_hint: String,
    pub suggested_width: i32,
    pub editable_role: String,
    pub exportable: bool,
    pub is_locked: bool,
}

fn is_critical_schema_key(key: &str) -> bool {
    matches!(
        key,
        "nombre_apellidos"
            | "ci"
            | "estamento"
            | "categoria"
            | "grupo"
            | "grupo_salarial"
            | "salario_escala_cents"
            | "total_a_cobrar_cents"
    )
}

#[allow(clippy::too_many_arguments)]
pub fn make_col(
    key: &str,
    display_name: &str,
    data_type: SchemaDataType,
    note: &str,
    sort_order: i32,
    visible: bool,
    sum_in_total: bool,
    excel_source: &str,
    is_provisional: bool,
    is_system: bool,
) -> SchemaColumnDef {
    let catalog_key = match key {
        "estamento" => "estamento",
        "categoria" => "categoria",
        "vinculo" => "vinculo",
        "cargo" => "cargo",
        _ => "",
    };
    let is_locked = is_critical_schema_key(key);
    let required = matches!(
        key,
        "nombre_apellidos" | "estamento" | "salario_escala_cents"
    );
    let is_unique = key == "ci";
    let format_hint = match data_type {
        SchemaDataType::Money | SchemaDataType::Calculated => "CUP".to_string(),
        SchemaDataType::Decimal => "0.00".to_string(),
        SchemaDataType::Date => "YYYY-MM-DD".to_string(),
        _ => String::new(),
    };
    let suggested_width = match data_type {
        SchemaDataType::Text | SchemaDataType::LongText => 190,
        SchemaDataType::Ci11 => 114,
        SchemaDataType::Integer => 68,
        SchemaDataType::Boolean => 70,
        SchemaDataType::Money | SchemaDataType::Calculated => 112,
        SchemaDataType::Decimal => 92,
        SchemaDataType::Date => 104,
        SchemaDataType::Catalog => 136,
    };
    SchemaColumnDef {
        key: key.to_string(),
        display_name: display_name.to_string(),
        data_type,
        note: note.to_string(),
        sort_order,
        visible,
        sum_in_total,
        excel_source: excel_source.to_string(),
        is_provisional,
        is_system,
        required,
        is_unique,
        default_value: String::new(),
        catalog_key: catalog_key.to_string(),
        formula_expr: String::new(),
        format_hint,
        suggested_width,
        editable_role: "admin".to_string(),
        exportable: true,
        is_locked,
    }
}

pub fn default_schema_columns() -> Vec<SchemaColumnDef> {
    use SchemaDataType as T;
    vec![
        make_col(
            "nombre_apellidos",
            "Nombre y apellidos",
            T::Text,
            "Sin encabezado; separadores de estamento y vínculo",
            1,
            true,
            false,
            "A",
            false,
            true,
        ),
        make_col(
            "categoria",
            "Cat",
            T::Text,
            "Categoría ocupacional (fila 2)",
            2,
            true,
            false,
            "B",
            false,
            true,
        ),
        make_col(
            "grupo_salarial",
            "Grupo salarial",
            T::Text,
            "Escala IV–XXV (normaliza X1/x)",
            3,
            true,
            false,
            "C",
            false,
            true,
        ),
        make_col(
            "ci",
            "CI (11 dígitos)",
            T::Ci11,
            "Conserva ceros iniciales como texto",
            4,
            true,
            false,
            "D",
            false,
            true,
        ),
        make_col(
            "cargo_actual",
            "Cargo actual",
            T::Text,
            "Denominación oficial del cargo",
            5,
            true,
            false,
            "E",
            false,
            true,
        ),
        make_col(
            "salario_escala_cents",
            "Salario escala",
            T::Money,
            "Importe base según grupo",
            6,
            true,
            true,
            "F",
            false,
            true,
        ),
        make_col(
            "antiguedad_anios",
            "Antigüedad (años)",
            T::Integer,
            "Oculta si viene sin datos",
            7,
            false,
            false,
            "G",
            false,
            true,
        ),
        make_col(
            "antiguedad_cents",
            "Antigüedad (importe)",
            T::Money,
            "Pago mensual de antigüedad",
            8,
            true,
            true,
            "H",
            false,
            true,
        ),
        make_col(
            "antiguedad_1_cents",
            "Antigüedad 1",
            T::Money,
            "Columna sin encabezado; renombrable",
            9,
            true,
            true,
            "I",
            true,
            false,
        ),
        make_col(
            "antiguedad_2_cents",
            "Antigüedad 2",
            T::Money,
            "Columna sin encabezado; renombrable",
            10,
            true,
            true,
            "J",
            true,
            false,
        ),
        make_col(
            "antiguedad_3_cents",
            "Antigüedad 3",
            T::Money,
            "Columna sin encabezado; renombrable",
            11,
            true,
            true,
            "K",
            true,
            false,
        ),
        make_col(
            "antiguedad_4_cents",
            "Antigüedad 4",
            T::Money,
            "Columna sin encabezado; renombrable",
            12,
            true,
            true,
            "L",
            true,
            false,
        ),
        make_col(
            "cond_laborales_especiales_cents",
            "Cond. lab. especiales",
            T::Money,
            "Celdas combinadas M+N",
            13,
            true,
            true,
            "M+N",
            false,
            true,
        ),
        make_col(
            "sium_cents",
            "SIUM",
            T::Money,
            "Oculta por defecto; suma al total",
            14,
            false,
            true,
            "O",
            false,
            true,
        ),
        make_col(
            "maestria_cents",
            "Maestría",
            T::Money,
            "Adicional por maestría",
            15,
            true,
            true,
            "P",
            false,
            true,
        ),
        make_col(
            "categoria_docente_cents",
            "Categoría docente",
            T::Money,
            "Adicional docente",
            16,
            true,
            true,
            "Q",
            false,
            true,
        ),
        make_col(
            "extra_r_cents",
            "Provisional R",
            T::Money,
            "Sin encabezado; nombre editable",
            17,
            true,
            true,
            "R",
            true,
            false,
        ),
        make_col(
            "extra_s_cents",
            "Provisional S",
            T::Money,
            "Sin encabezado; nombre editable",
            18,
            true,
            true,
            "S",
            true,
            false,
        ),
        make_col(
            "as_doc_cents",
            "A.S.DOC",
            T::Money,
            "Oculta por defecto; suma al total",
            19,
            false,
            true,
            "T",
            false,
            true,
        ),
        make_col(
            "pacientes_hosp_cents",
            "Pacientes Hospitalizados",
            T::Money,
            "Importe mensual",
            20,
            true,
            true,
            "U",
            false,
            true,
        ),
        make_col(
            "c_espc_cents",
            "C.ESPC",
            T::Money,
            "Importe mensual",
            21,
            true,
            true,
            "V",
            false,
            true,
        ),
        make_col(
            "g_elec_cents",
            "G.ELEC",
            T::Money,
            "Oculta por defecto; suma al total",
            22,
            false,
            true,
            "W",
            false,
            true,
        ),
        make_col(
            "ptes_hosp_cents",
            "Ptes.Hosp",
            T::Money,
            "Oculta por defecto; suma al total",
            23,
            false,
            true,
            "X",
            false,
            true,
        ),
        make_col(
            "guayabo_cents",
            "Guayabo",
            T::Money,
            "Importe mensual",
            24,
            true,
            true,
            "Y",
            false,
            true,
        ),
        make_col(
            "total_a_cobrar_cents",
            "Total a cobrar (Excel)",
            T::Calculated,
            "Se audita contra el calculado",
            25,
            true,
            false,
            "Z",
            false,
            true,
        ),
    ]
}

pub fn human_metric_label(code: &str) -> &'static str {
    match code {
        "sum" => "Suma",
        "avg" => "Promedio",
        "count" => "Conteo",
        _ => "Suma",
    }
}

pub fn human_group_label(code: &str) -> &'static str {
    match code {
        "todos" => "Toda la plantilla",
        "estamento" => "Estamento",
        "categoria" => "Categoría",
        "grupo" => "Grupo salarial",
        "vinculo" => "Vínculo",
        "sexo" => "Sexo",
        "edad" => "Edad",
        "mes" => "Mes",
        _ => "Estamento",
    }
}

pub fn human_col_label(key: &str, schema: &[SchemaColumnDef]) -> String {
    if let Some(col) = schema.iter().find(|c| c.key == key) {
        return col.display_name.clone();
    }
    match key {
        "total_a_cobrar_cents" => "Total a cobrar".to_string(),
        "salario_escala_cents" => "Salario escala".to_string(),
        "nombre_apellidos" => "Plazas cubiertas".to_string(),
        other => other.replace('_', " "),
    }
}

pub fn make_col(
    db_column: &str,
    excel_header: &str,
    data_type: SchemaDataType,
    role: &str,
    position: i32,
    visible: bool,
    sum: bool,
    formula_expr: &str,
    editable: bool,
    required: bool,
) -> SchemaColumnDef {
    SchemaColumnDef {
        key: db_column.to_string(),
        db_column: db_column.to_string(),
        display_name: excel_header.to_string(),
        excel_header: excel_header.to_string(),
        data_type,
        role: role.to_string(),
        position,
        visible,
        sum,
        formula_expr: formula_expr.to_string(),
        editable,
        required,
        note: String::new(),
    }
}

