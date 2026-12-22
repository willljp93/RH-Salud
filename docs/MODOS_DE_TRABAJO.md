# Modos de trabajo de RH Salud

> **Estado:** plan aprobado (2026-12-22), **pendiente de implementación**.
> Este documento define el diseño y las reglas de seguridad; los modos todavía no
> están implementados en el código Rust + Slint. Solo se usan datos ficticios en
> desarrollo y documentación.

## Objetivo

Permitir que RH Salud funcione en un departamento de Recursos Humanos con una o
varias computadoras Windows, usando una misma interfaz y una capa de datos
abstracta en el núcleo (`src/core.rs`) para que las pantallas no cambien según
el modo elegido.

## Los tres modos de trabajo

| Modo | Almacenamiento | Dónde se ejecuta | Ediciones admitidas |
| --- | --- | --- | --- |
| **Local** | SQLite en la propia PC | Una sola máquina, sin red | Instalable y portable |
| **Principal / Cliente** | SQLite alojada en una máquina **Principal**; los clientes hablan con su servicio local | Red local (LAN privada) | **Principal:** solo instalable (servicio de Windows). **Cliente:** instalable o portable |
| **Base de datos remota (SQL)** | Servidor SQL externo (**PostgreSQL** primero; luego MySQL, MariaDB o SQL Server) | Red interna o VPN | Instalable y portable por igual |

Reglas clave de nomenclatura y operación:

- En la interfaz se usa siempre **«Principal»** y **«Cliente»** (no
  máster/esclavo).
- Un cliente **nunca** abre el archivo SQLite (`.db`) por carpeta compartida de
  red: eso corrompe bases y bloquea registros. La Principal expone una API
  propia sobre la red local.
- Ser **Principal** requiere la versión **instalable**, porque registra un
  **servicio de Windows** que corre aunque nadie haya iniciado sesión. Los
  datos viven en `ProgramData` y la regla de firewall se limita a red privada.
- Si una copia **portable** intenta configurarse como Principal, la app avisa y
  recomienda instalar (a lo sumo un modo temporal «compartir mientras la app
  esté abierta», no recomendado).

## Decisiones aprobadas (`2-1-1-1`)

| # | Decisión | Valor aprobado |
| --- | --- | --- |
| **2** | Trabajo offline en Cliente | **Altas y cambios preparados en cola offline** (junto con consulta en caché cifrada). Cada elemento guarda usuario, equipo, hora y versión base; los **meses cerrados no se editan offline**. |
| **1** | Política de copias de seguridad | **Diaria con 30 días de retención** y **semanal con 12 semanas de retención**, cifradas y verificadas, más un **aviso visible recordando mantener una copia externa** fuera del equipo. |
| **1** | Sesión y reautenticación | **Bloqueo automático por inactividad a los 15 minutos** y **reautenticación de administrador tras 5 minutos** para acciones sensibles (configuración de modo, ACL, revocación, restauración). |
| **1** | Asistente de configuración | Se muestra en el primer arranque y **puede relanzarse desde Ajustes** (solo administrador), avisando antes qué ocurrirá con los datos antes de cambiar de modo. |

## Asistente inicial y apartado «Equipos conectados»

### Asistente de configuración

1. Se abre la primera vez que arranca RH Salud para elegir entre **Local**,
   **Principal**, **Cliente** o **Base de datos remota**.
2. En modo **Cliente**, permite descubrir la Principal en la LAN (solo para
   localizarla) o escribir su dirección, confirmar la huella del certificado en
   ambas pantallas, probar conexión e iniciar sesión.
3. Puede relanzarse desde **Ajustes** únicamente por un usuario administrador,
   con copia previa obligatoria y aviso claro antes de migrar o cambiar de modo.

### Apartado «Equipos conectados» (solo Principal)

Visible para administradores en la Principal. Muestra en vivo cada equipo
conectado:

- Nombre del equipo e IP.
- Usuario autenticado y rol.
- Hora de conexión, última actividad y versión de la app.
- Acciones: **aprobar** solicitudes de emparejamiento pendientes,
  **desconectar** una sesión activa y **revocar** el acceso de un equipo sin
  afectar a los demás.
- Todas las conexiones, desconexiones, aprobaciones y revocaciones quedan en el
  registro de actividad.

## Seguridad en dos capas y reglas técnicas

1. **Capa 1 — Emparejamiento y ACL de máquinas (sin contraseña compartida):**
   - Cada equipo se empareja con un **código de un solo uso que caduca**,
     aprobación manual en la Principal y clave/certificado propio por máquina.
   - Un equipo no autorizado o revocado ni siquiera llega a la pantalla de login.
   - Revocar un equipo no obliga a reconfigurar ni afecta a los demás.
2. **Capa 2 — Usuario, rol y autorización en el servidor:**
   - Autenticación con **Argon2**, bloqueo tras intentos fallidos, sesión con
     caducidad, bloqueo por inactividad (**15 min**) y reautenticación de
     administrador (**5 min**).
   - **Nunca se confía en el rol enviado por el cliente:** cada petición se
     autoriza en el servidor (Principal o backend SQL).
   - El permiso **`can_export`** se verifica siempre en la Principal (o capa
     autorizada) y cada exportación queda registrada en auditoría.
3. **Transporte cifrado (TLS con certificado fijado):**
   - Todas las conexiones Cliente ↔ Principal usan **TLS**.
   - El certificado de la Principal se **fija (pinning)** al emparejar y la
     huella se confirma visualmente en ambas pantallas contra suplantaciones.
   - El descubrimiento automático en LAN solo sirve para localizar equipos, nunca
     como prueba de confianza.
4. **Misma versión obligatoria:**
   - Un Cliente solo conecta a la Principal si ejecuta exactamente la **misma
     versión** de RH Salud. Si difiere, bloquea la conexión e indica con
     claridad qué lado (Cliente o Principal) debe actualizarse.
5. **Protección del servicio y datos en reposo:**
   - Servicio de Windows con privilegios mínimos (cuenta de servicio dedicada).
   - Base y copias en `ProgramData` con permisos NTFS solo para el servicio y
     administradores.
   - Cifrado en reposo con clave protegida por **DPAPI**.
   - Escucha únicamente en interfaz local/privada, firewall solo perfil privado,
     nunca expuesto a internet (acceso externo únicamente vía VPN) y límites de
     conexiones/peticiones.
6. **Concurrencia e integridad:**
   - Bloqueo optimista por registro (número de versión), metadato de «último
     cambio por quién» y meses cerrados bloqueados contra edición.
   - Detección y aviso si existen **dos Principales** en la misma red para
     evitar bases divididas (*split-brain*).
7. **Base de datos remota SQL:**
   - Usuario de base con privilegios mínimos, conexión TLS obligatoria, cadena
     de conexión guardada en el **Administrador de credenciales de Windows**
     (nunca en texto plano) y migraciones versionadas.
8. **Auditoría completa:**
   - Registra quién inició sesión, desde qué equipo, qué consultó, qué exportó,
     qué cambió y qué restauró.

## Caché offline y sincronización con vista previa

- Si al abrir RH Salud en modo **Cliente** no hay acceso a la Principal, la app
  abre con la **caché local cifrada** de la última sincronización.
- El usuario puede consultar datos y preparar **altas o cambios en una cola
  local** (con usuario, equipo, hora y versión base de cada registro). Los meses
  cerrados no admiten edición offline.
- Al recuperar conexión, **nada se aplica en silencio**: la app muestra primero
  una **vista previa de sincronización** con altas, modificaciones y bajas,
  comparando **campo a campo**.
- Si un registro también cambió en la Principal, se marca **conflicto** y se
  resuelve a mano eligiendo: **conservar lo mío**, **tomar lo de la Principal**
  o **mezclar campo a campo**.
- Las bajas viajan como **marcas de borrado** (no como desaparición silenciosa)
  y toda la sincronización queda anotada en el registro de actividad.

## Copias de seguridad y restauración

- **Principal:**
  - Copias automáticas **diarias (retención de 30 días)** y **semanales
    (retención de 12 semanas)**, más copias manuales bajo demanda.
  - Todas cifradas y con comprobación de integridad, acompañadas de un **aviso
    visible para guardar una copia externa** fuera del equipo.
  - Al restaurar: vista previa (fecha, tamaño, versión, meses incluidos), copia
    previa obligatoria del estado actual, desconexión ordenada de los clientes
    durante el proceso, solo administradores, doble confirmación y registro en
    auditoría.
- **Cliente:**
  - Copia y restauración de su caché cifrada, configuración y cola de cambios
    pendientes.
  - Un administrador desde un Cliente puede solicitar/descargar una copia de la
    Principal; la restauración de la base principal exige doble confirmación y
    queda auditada.
- **Modo Local:**
  - La misma experiencia de copias programadas (30 días / 12 semanas), manuales
    y restauración verificada sobre su base SQLite local.

## Capa de datos abstracta y fases de implementación

La app definirá una interfaz común en el núcleo para que SQLite local, el
servicio de la Principal y el servidor SQL remoto sean intercambiables sin
tocar las pantallas Slint.

1. **Fase 1 — Local sólido:**
   - SQLite local cifrada, hash Argon2, snapshots mensuales inmutables,
     importación/exportación fiel de Excel, bloqueo de sesión (15 min),
     reautenticación admin (5 min), copias automáticas (30 días / 12 semanas)
     con aviso externo y asistente inicial relanzable desde Ajustes.
2. **Fase 2 — Principal / Cliente:**
   - Servicio de Windows en el instalador (`ProgramData`, cuenta de servicio,
     firewall privado), emparejamiento por código de un solo uso, TLS con
     certificado fijado, verificación de misma versión obligatoria,
     autorización y `can_export` en el servidor, apartado «Equipos conectados»,
     caché offline cifrada con cola de altas/cambios, vista previa de
     sincronización y resolución de conflictos campo a campo.
3. **Fase 3 — Base de datos remota SQL (PostgreSQL primero):**
   - Conector **PostgreSQL** con TLS, credenciales en Administrador de
     credenciales de Windows, migraciones versionadas y asistente de migración
     con copia previa obligatoria (`Local → Principal → PostgreSQL`).
   - MySQL, MariaDB o SQL Server se valoran después, solo si existe necesidad
     real.

## Riesgos principales y qué queda fuera de la Fase 1

- **Riesgos clave:** la Principal es punto único de fallo (mitigado con copias
  diaria/semanal + prueba de restauración + copia externa); versiones
  desincronizadas (mitigado con misma versión obligatoria); red insegura
  (mitigado con TLS fijado, LAN privada y VPN); bases divididas (mitigado con
  detección de dos Principales).
- **Fuera de la Fase 1:** servicio de Windows, descubrimiento LAN, TLS entre
  máquinas, cola/sincronización offline multiusuario y conectores SQL remotos.

## Camino único del proyecto

El prototipo web React/TypeScript sirvió para cerrar diseño y flujo; la fuente
única de verdad es este repositorio **Rust + Slint** (`willljp93/RH-Salud`).
Cada avance se verifica con el artefacto Windows de GitHub Actions probado en
PC real.
