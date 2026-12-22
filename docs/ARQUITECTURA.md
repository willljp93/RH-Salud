# Arquitectura de RH Salud

## Idea central

Prototipo visual en Google AI Studio (datos ficticios) → app real en
Rust + Slint para Windows 10/11, con SQLite local. Sin nube, sin cuentas
externas, sin datos reales fuera de la PC del usuario.

## Capas

- `src/core.rs` — núcleo puro: dinero en centavos enteros, reglas de
  auditoría, validaciones. Sin interfaz y con tests.
- `ui/app.slint` — interfaz Fluent Design 2: tema claro/oscuro/automático,
  acento Sistema por defecto y acentos propios, acrílico con opción de
  reducir transparencias, diseño responsivo.
- Importador Excel con mapeo asistido: detecta hoja, encabezados y columnas,
  propone el mapeo y deja corregirlo antes de guardar; guarda el perfil de
  formato para exportar fiel al original.
- Exportador fiel: mismas hojas, orden de columnas, filas separadoras,
  anchos y encabezados del Excel original, con datos corregidos y totales
  como fórmulas vivas.
- SQLite local con snapshots mensuales inmutables: cada importación es una
  foto del mes; el comparativo nunca pisa el mes anterior.
- Usuarios locales: administrador y solo lectura, contraseñas con hash
  fuerte (Argon2), permiso de exportación por lector configurable.

## Reglas de datos

- Dinero en centavos enteros, nunca flotantes.
- CI como texto de 11 dígitos; de él se derivan edad, sexo y jubilación.
- Auditoría como flujo: severidad, explicación llana, corrección con un
  clic, deshacer e ignorar con motivo.
- Copia de seguridad automática de la base antes de importar o corregir.

## Fases

1. Base compilable con CI y artefacto (esta fase).
2. Port de pantallas del prototipo: dashboard, plantilla, auditoría,
   comparativo, importar/exportar, usuarios y ajustes.
3. Importación real local, comparativo entre meses y exportación fiel.
4. Servidor web local opcional de solo lectura, apagado por defecto.

Para el plan aprobado de operación multi-equipo (Local, Principal/Cliente con
SQLite y base remota SQL empezando por PostgreSQL), consulta
[Modos de trabajo](MODOS_DE_TRABAJO.md).

La estructura permanente de columnas fijas (equivalente al Excel original,
independiente de cada importación) está definida en
[Esquema fijo de base de datos](ESQUEMA_BASE_DATOS.md).
