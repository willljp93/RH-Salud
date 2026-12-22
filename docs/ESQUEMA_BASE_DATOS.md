# Esquema fijo de base de datos — RH Salud

Este documento define la **estructura permanente** de la base de datos de
RH Salud (SQLite en modo Local/Principal y PostgreSQL en modo remoto).

> **Principio rector:** la base de datos **no** se crea ni se altera
> dinámicamente cada vez que se importa un Excel. El Excel es únicamente una
> vía de entrada/salida de datos: al importar, las columnas del archivo se
> **mapean** hacia este esquema fijo. Si en el futuro un Excel cambia de orden
> o nombres de columna, se ajusta el **perfil de mapeo**, nunca la estructura
> de las tablas.

> **Privacidad:** este documento contiene únicamente nombres de campos, tipos
> y reglas técnicas. Nunca incluye datos reales.

## 1. Snapshots mensuales

Cada mes se guarda como una instantánea independiente identificada por
`period` (`YYYY-MM`, p. ej. `2026-02`). El comparativo consulta dos meses
distintos sin sobrescribir el histórico.

## 2. Tabla principal fija: `plantilla_registros`

Agrupa los campos de organización interna de RH Salud y los campos exactos del
Excel original. Todos los importes monetarios se almacenan como **enteros en
centavos** (`INTEGER` en SQLite / `BIGINT` en PostgreSQL), nunca en coma
flotante. El Carnet de Identidad (`ci`) se almacena siempre como **texto** para
preservar ceros iniciales.

### Organización y snapshot

| Columna DB | Tipo | Regla / Descripción |
| :--- | :--- | :--- |
| `id` | `INTEGER / BIGSERIAL` | Clave primaria interna. |
| `period` | `TEXT (YYYY-MM)` | Mes / snapshot mensual inmutable. |
| `plaza` | `TEXT` | Código único de plaza dentro del mes (p. ej. `M-001`, `ET-006`). |
| `estamento` | `TEXT` | Agrupación fija: `Cuadros`, `Médicos`, `Estomatólogos`, `Enfermería Superior`, `Enfermería Técnica`, `Tecnólogos`, `Técnicos`, `Operarios`, `Servicios`, `Administrativos`. |
| `vacant` | `BOOLEAN` | `true` si la plaza está vacante. |
| `vinculo` | `TEXT` | `Plantilla`, `Pluriempleo` o `Contrato`. |
| `in_mission` | `BOOLEAN` | `true` si la persona cumple misión / colaboración externa. |
| `pluriempleo` | `BOOLEAN` | Indicador derivado/explícito cuando `vinculo = 'Pluriempleo'`. |
| `sex` | `TEXT` | Derivado del CI (`F`, `M`, o `—` en vacantes). |
| `age_bracket` | `TEXT` | Tramo etario derivado del CI (`<30`, `30–44`, `45–59`, `60+`). |

### Campos fijos del Excel original

| Columna del Excel original | Columna DB fija | Tipo | Notas |
| :--- | :--- | :--- | :--- |
| Nombre y apellidos | `nombre_apellidos` | `TEXT` | `Vacante` si la plaza no está cubierta. |
| Cat | `categoria` | `TEXT` | Categoría ocupacional (`C`, `A`, `T`, `O`, `S`). |
| Grupo salarial | `grupo_salarial` | `TEXT` | Escala vigente `IV`–`XXV` (p. ej. `XX`). |
| CI (Carnet de Identidad) | `ci` | `TEXT` | Exactamente 11 dígitos como texto (conserva `0` inicial). |
| Cargo actual | `cargo_actual` | `TEXT` | Denominación oficial del cargo. |
| Salario escala | `salario_escala_cents` | `BIGINT` | Importe base en centavos. |
| Antigüedad (años) | `antiguedad_anios` | `INTEGER` | Años reconocidos. |
| Antigüedad (importe) | `antiguedad_cents` | `BIGINT` | Importe mensual en centavos. |
| Condiciones laborales especiales | `cond_laborales_especiales_cents` | `BIGINT` | Importe mensual en centavos. |
| SIUM | `sium_cents` | `BIGINT` | Importe mensual en centavos. |
| Maestría | `maestria_cents` | `BIGINT` | Importe mensual en centavos. |
| Categoría docente | `categoria_docente_cents` | `BIGINT` | Importe mensual en centavos. |
| A.S. DOC | `as_doc_cents` | `BIGINT` | Importe mensual en centavos. |
| Pacientes hospitalizados | `pacientes_hosp_cents` | `BIGINT` | Importe mensual en centavos. |
| C. ESPC | `c_espc_cents` | `BIGINT` | Importe mensual en centavos. |
| G. ELEC | `g_elec_cents` | `BIGINT` | Importe mensual en centavos. |
| Ptes. Hosp. | `ptes_hosp_cents` | `BIGINT` | Importe mensual en centavos. |
| Guayabo | `guayabo_cents` | `BIGINT` | Importe mensual en centavos. |
| Total a cobrar | `total_a_cobrar_cents` | `BIGINT (NULL)` | Total reportado por Excel (para auditar descuadres contra la suma calculada). |

`total_calculado_cents` nunca se guarda como dato mutable: siempre se calcula
como la suma exacta de `salario_escala_cents + antiguedad_cents` más los diez
conceptos adicionales fijos.

## 3. DDL de referencia (SQLite / PostgreSQL)

```sql
CREATE TABLE plantilla_registros (
    id                              INTEGER PRIMARY KEY, -- BIGSERIAL en PostgreSQL
    period                          TEXT NOT NULL,
    plaza                           TEXT NOT NULL,
    estamento                       TEXT NOT NULL,
    vacant                          INTEGER NOT NULL DEFAULT 0, -- BOOLEAN en PG
    vinculo                         TEXT NOT NULL DEFAULT 'Plantilla',
    in_mission                      INTEGER NOT NULL DEFAULT 0,
    pluriempleo                     INTEGER NOT NULL DEFAULT 0,
    sex                             TEXT NOT NULL DEFAULT '—',
    age_bracket                     TEXT NOT NULL DEFAULT '—',
    nombre_apellidos                TEXT NOT NULL,
    categoria                       TEXT NOT NULL,
    grupo_salarial                  TEXT NOT NULL,
    ci                              TEXT NOT NULL,
    cargo_actual                    TEXT NOT NULL,
    salario_escala_cents            INTEGER NOT NULL DEFAULT 0, -- BIGINT en PG
    antiguedad_anios                INTEGER NOT NULL DEFAULT 0,
    antiguedad_cents                INTEGER NOT NULL DEFAULT 0,
    cond_laborales_especiales_cents INTEGER NOT NULL DEFAULT 0,
    sium_cents                      INTEGER NOT NULL DEFAULT 0,
    maestria_cents                  INTEGER NOT NULL DEFAULT 0,
    categoria_docente_cents         INTEGER NOT NULL DEFAULT 0,
    as_doc_cents                    INTEGER NOT NULL DEFAULT 0,
    pacientes_hosp_cents            INTEGER NOT NULL DEFAULT 0,
    c_espc_cents                    INTEGER NOT NULL DEFAULT 0,
    g_elec_cents                    INTEGER NOT NULL DEFAULT 0,
    ptes_hosp_cents                 INTEGER NOT NULL DEFAULT 0,
    guayabo_cents                   INTEGER NOT NULL DEFAULT 0,
    total_a_cobrar_cents            INTEGER, -- NULL cuando no viene informado
    UNIQUE(period, plaza)
);

CREATE TABLE excel_mapping_profiles (
    id              INTEGER PRIMARY KEY,
    profile_name    TEXT NOT NULL UNIQUE,
    sheet_name      TEXT NOT NULL,
    header_row      INTEGER NOT NULL,
    column_map_json TEXT NOT NULL, -- mapeo columna Excel -> columna DB fija
    updated_at      TEXT NOT NULL
);
```

## 4. Contrato del importador y exportador

1. **Importar:** lee la hoja y encabezados, sugiere o recupera el perfil en
   `excel_mapping_profiles`, valida cada fila (CI como texto de 11 dígitos,
   grupo salarial válido, importes en centavos, duplicados y descuadre de
   `total_a_cobrar_cents`) y guarda en `plantilla_registros` bajo el `period`
   seleccionado.
2. **Trabajar sin Excel:** altas, bajas, ediciones, filtros, ordenación y
   auditoría operan siempre contra `plantilla_registros`.
3. **Exportar fiel al original:** genera un archivo respetando el orden de
   columnas y tipos del Excel original (CI como texto y montos decimales) o una
   plantilla limpia con solo los encabezados del esquema fijo.
4. **Contrato en código:** definido en `src/core.rs` (`WorkerRecord` y
   `FIXED_EXCEL_COLUMNS`).
