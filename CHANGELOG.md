# Changelog

Todos los cambios notables de RH Salud se anotan aquí.
Formato basado en Keep a Changelog; versionado SemVer.

## [Unreleased]

### Agregado
- **Slint Kit `KitDataTable` 0.10.1**: Estandarización de tablas sencillas (Catálogos maestros, Esquema dinámico, Escalas salariales, Auditoría, Comparativo mensual, Usuarios del sistema, Registro de actividad y Mapeo Excel) con selección múltiple, barra de acciones contextuales (Editar, Copiar, Eliminar, Deseleccionar), ordenamiento en vivo, redimensión de columnas y diálogo modal de ajustes de tabla (tuerquita) en todas las tablas.
- **Tabla Potente Propia en Plantilla / Nómina**:
  - Posibilidad de mostrar u ocultar cualquier columna mediante modal de ajustes.
  - Agrupación dinámica por estamentos, categorías, grupos salariales, cargos o vínculos (o sin agrupar) con conteos de plazas y subtotales de nómina calculados en vivo.
  - Visualización de cargo en 3 estados: columna separada, etiqueta bajo el nombre o totalmente oculto.
- **Gestor de Meses Real en SQLite v3**:
  - Almacenamiento con `month_id` y cascada referencial. Catálogos, escalas y esquemas compartidos entre períodos.
  - Selector de mes activo en la cabecera superior.
  - Creación de meses vacíos para captura manual sin necesidad de hojas Excel.
  - Clonación de meses existentes (con opción de conservar o no importes salariales).
  - Cierre y reapertura de períodos; eliminación de meses.
  - Selector de mes independiente en el Dashboard analítico.
  - Comparativo mensual estricto basado exclusivamente en meses reales guardados en SQLite.
- **Zona Peligrosa en Administración**:
  - Acciones destructivas restringidas a administradores: vaciar mes activo, borrar mes activo y restablecer base de datos completa.
  - Generación y verificación previa obligatoria de respaldo íntegro SQLite (`PRAGMA quick_check == "ok"`).
  - Confirmación fuerte mediante escritura manual exacta de frase mecanografiada.
- **Seguridad y Accesos Robustos**:
  - Cifrado seguro de contraseñas con Argon2id y migración transparente de hashes antiguos.
  - Eliminación total de credenciales prellenadas (`Admin123!`), accesos demo rápidos y contraseñas legibles en pantalla.
  - Asistente de primer arranque: en bases vacías sin usuarios, solicita crear el Administrador principal y genera un código de recuperación único de 16 caracteres alfanuméricos (hasheado con Argon2id).
  - Cambio obligatorio de contraseña cuando `must_change_password` está marcado.
  - Diálogo de recuperación de acceso con código en la pantalla de inicio de sesión.
  - Diálogo de diagnóstico de SQLite en caso de error de conexión en `%LOCALAPPDATA%\RH-Salud`, sin fingir datos en memoria.
- **Tratamiento Regional Automático de Importes**:
  - Detección automática de la configuración regional de Windows (`GetLocaleInfoEx`) para interpretar importes con punto o coma decimal (`4.500` o `4,500`).
  - Importes no vacíos inválidos enviados a Auditoría (`importe-invalido`), nunca convertidos silenciosamente a cero.
- **Importación y Exportación Atómica**:
  - Transacciones atómicas de importación multi-hoja (rollback automático si alguna hoja o validación falla).
  - Exportación real de CSV y Excel con columnas fijas y dinámicas del esquema mediante los crates `csv` y `rust_xlsxwriter`.
- **Botones con Contenido Centrado**:
  - Alineación vertical y horizontalmente centrada en todos los botones y márgenes de la aplicación.
- **Licencia GPL-3.0-or-later**:
  - Actualización de licencia del repositorio a GPL-3.0-or-later con anotación de excepción no comercial PolyForm para SlintPlot.

### Corregido
- Eliminación de la tarjeta KPI de nómina duplicada en el Dashboard analítico.
- Corrección de prefijo "Firmat" al normalizar nombres de hojas en la importación.
- Eliminación de invenciones sintéticas de grupo ("XV"), sexo o edad. El sexo y la edad se derivan estrictamente del CI cubano según el año del período activo.
- Corrección del almacenamiento: directorio único y limpio en `%LOCALAPPDATA%\RH-Salud`, sin leer ni migrar desde `%APPDATA%`.
- Eliminación de llamadas silenciosas `let _ =` en operaciones de base de datos y preferencias.
