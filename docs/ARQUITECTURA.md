# Arquitectura de RH Salud

## Idea Central

RH Salud es una aplicación nativa de escritorio para Windows 10/11 en Rust + Slint, respaldada por SQLite v3 local con transacciones atómicas y respaldos verificados en línea. No requiere conexión a la nube, no utiliza cuentas externas y garantiza que los datos reales de salud permanezcan exclusivamente en el equipo del usuario en `%LOCALAPPDATA%\RH-Salud`.

## Capas y Organización Modular

### 1. Núcleo Puro (`src/core/*`)
- `locale.rs`: Detección automática de la configuración regional de Windows (`GetLocaleInfoEx`), parseo estricto de dinero con registro de importes inválidos hacia auditoría (nunca a cero), derivación de sexo y edad según CI cubano y año del período.
- `auth.rs`: Cifrado y verificación de contraseñas con Argon2id, migración automática de hashes legados, generación y validación de códigos únicos de recuperación de emergencia (16 caracteres alfanuméricos).
- `schema.rs`: Definición del esquema fijo de 23 columnas Excel, catálogos maestros y columnas dinámicas.
- `model.rs`: Tipos de datos inmutables (`WorkerRecord`, `MonthMeta`, `PlantillaGroupSummary`, etc.), algoritmos de agrupación, ordenación y estadísticas del dashboard.
- `formula.rs`: Evaluador seguro de fórmulas aritméticas para columnas calculadas con detección de dependencias cíclicas.
- `audit.rs`: Reglas de consistencia (salario mínimo, antigüedad, concordancia grupo-básico, importes inválidos), correcciones automáticas y exportación de incidencias.
- `import.rs` / `export.rs`: Procesamiento real de archivos `.xlsx`, `.xls`, `.ods` y `.csv` usando `calamine`, `csv` y `rust_xlsxwriter`.
- `prefs.rs`: Almacenamiento seguro de preferencias de usuario en `%LOCALAPPDATA%\RH-Salud\preferences.json`.
- `test_fixtures.rs`: Datos ficticios de prueba aislados estrictamente bajo `#[cfg(test)]`.

### 2. Base de Datos SQLite v3 (`src/db/*`)
- `mod.rs`: Gestión de conexión SQLite (`rh_salud.db`), sembrado puramente estructural (`seed_structure_only` sin registros de demostración en tiempo de ejecución), y respaldos íntegros verificados (`backup_database_verified` mediante la API en línea de SQLite y validación con `PRAGMA quick_check == "ok"`).
- `migrations.rs`: Migraciones automáticas v1 → v2 → v3 con integridad referencial (`PRAGMA foreign_keys = ON`).
- `months.rs`: Motor de gestión de meses vinculados por `month_id`. Permite crear meses vacíos para captura manual, clonar meses (con o sin importes salariales), cerrar/reabrir períodos, vaciar mes, borrar mes y restablecer la base de datos completa tras verificar el respaldo.
- `workers.rs`: Carga y persistencia de registros de plantilla y auditoría por período. Soporte para importación atómica multi-hoja.
- `catalogs.rs`: Almacenamiento de catálogos maestros compartidos, escalas salariales IV–XXV y columnas dinámicas.
- `users.rs`: Control de accesos de usuarios, hashes Argon2id, códigos de recuperación y registro de auditoría de actividad (`activity_log`).
- `profiles.rs`: Perfiles de mapeo de importación persistentes.

### 3. Interfaz de Usuario Slint Modular (`ui/*`)
- `theme.slint`: Tokens de diseño Fluent 2, paletas de colores claras y oscuras, tipografías y acentos.
- `icons.slint`: Iconografía vectorial propia embebida en la aplicación.
- `structs.slint`: Modelos de datos compartidos entre Slint y Rust.
- `components.slint`: Componentes atómicos (botones, tarjetas, encabezados, interruptores) con alineación estrictamente centrada en sus márgenes.
- `table_card.slint` (`KitTableCard`): Envoltorio estandarizado que integra `KitDataTable` de Slint Kit 0.10.1 (`@kit`) con selección múltiple, barra contextual de acciones (Editar, Copiar, Eliminar), ordenamiento, redimensión y botón de ajustes de tabla (tuerquita).
- `charts.slint`: Gráficos interactivos del dashboard analítico mediante SlintPlot.
- `modals.slint`: Diálogos modales del sistema (alta/edición de plaza, ajustes de tabla, zona peligrosa con confirmación fuerte mecanografiada, gestor de meses, revelación única de código de recuperación, restablecimiento de acceso y cambio de contraseña obligatoria).
- `app.slint`: Ventana principal responsiva que ensambla la barra lateral, la cabecera con gestor de meses y las vistas de página.

### 4. Controlador de la Aplicación (`src/app/*`)
- `state.rs`: Estado global `AppState` con separación limpia de datos en memoria, selecciones múltiples por tabla y estados de modales.
- `tables.rs`: Constructores de columnas (`TableColumn`) y filas (`TableRow`) para Slint Kit y generación de filas agrupadas para Plantilla / Nómina.
- `actions.rs`: Despachador de eventos y callbacks sin supresión silenciosa de errores (`let _ =`).
- `sync.rs`: Sincronización declarativa unidireccional de propiedades hacia `AppWindow`.
- `main.rs`: Inicialización ligera que registra Slint Kit (`slint_kit::install`), enlaza los controladores y ejecuta el bucle de eventos.

## Reglas Inquebrantables de Integridad

1. **Dinero**: Se procesa y almacena en centavos enteros (`i64`), nunca en números de coma flotante.
2. **Carnet de Identidad (CI)**: Se almacena como texto de 11 dígitos exactos. El sexo y la edad se derivan estrictamente de su estructura según el año del período activo.
3. **Tratamiento Regional**: La configuración regional de Windows determina el separador de decimales. Todo valor no numérico no vacío se envía a Auditoría como `importe-invalido` y nunca se convierte en cero silenciosamente.
4. **Respaldos Verificados**: Ninguna acción destructiva en la Zona Peligrosa se ejecuta sin haber completado y verificado un respaldo previo en disco mediante `PRAGMA quick_check`.
5. **Privacidad Absoluta**: Ningún dato real entra en el repositorio de código.
