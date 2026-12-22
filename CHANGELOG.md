# Changelog

Todos los cambios notables de RH Salud se anotan aquí.
Formato basado en Keep a Changelog; versionado SemVer.

## [Unreleased]

### Agregado
- Icono oficial de RH Salud incrustado en el ejecutable de Windows, la ventana, la barra de tareas, el instalador y la interfaz (con tamaños de 16 px a 512 px en `assets/`).
- Inicio de sesión de demostración al abrir la app con roles visibles: Administrador y Solo lectura (el lector no ve Usuarios ni Importar/Exportar). Incluye botón para cerrar sesión y acceso rápido de prueba.
- Navegación funcional completa con barra lateral colapsable en ventanas estrechas, mes activo (`Febrero 2026`) y etiqueta de versión/build siempre visibles.
- Dashboard ejecutivo interactivo: aviso «Calidad crítica» a ancho completo sin tapar el botón «Ver auditoría», tarjetas KPI clicables (47 plazas, 44 cubiertas / 3 vacantes, 41 personas únicas, nómina `249 290.00`, 8 alertas) y cuatro gráficos interactivos por estamento, grupo salarial, desglose de nómina y edad/sexo que filtran la Plantilla al hacer clic.
- Pantalla Plantilla / Nómina con búsqueda, filtros, estados vacíos, exportación autorizada y botón «Nuevo trabajador» exclusivo para administradores (alta en blanco con plaza sugerida, cancelar no guarda, guardar actualiza lista, indicadores y registro de actividad).
- Pantalla Auditoría con 8 alertas ficticias (7 errores y 1 aviso), severidad visible, explicación en lenguaje llano, diálogo de detalle («Ver»), confirmación antes de resolver («Resolver») y opción «Deshacer».
- Pantallas Comparativo (enero → febrero 2026), Importar / Exportar (con botón «Exportar como el Excel original» que genera un archivo ficticio de demostración), Escalas salariales IV–XXV con conceptos y montos, y Usuarios con interruptor «Permitir exportar» por usuario de solo lectura y registro de actividad.
- Ajustes de apariencia con persistencia entre arranques: tema Claro / Oscuro / Automático, acento «Sistema» siguiendo Windows en vivo con tono armonizado (contraste accesible AA y series de gráficos independientes) más 5 acentos propios (Verde salud, Azul, Teal, Violeta, Ámbar), densidad Cómoda / Compacta, texto Normal / Grande, interruptor «Reducir transparencias» y sección Acerca de compacta con `AboutSlint`.
- Notificaciones, popups, diálogos, comandos y controles siguiendo el acento elegido, con efecto acrílico suave en barra lateral y diálogos que pasa a sólido al activar «Reducir transparencias».
- Paleta de comandos `Ctrl+K` (búsqueda por nombre, CI, plaza, cargo y pantalla respetando permisos), atajos `Alt+1..5` y ayuda `?`.
- Pruebas del núcleo y de navegación, roles, permiso de exportar, filtros, ordenación, corrección/deshacer de auditoría, escalas IV–XXV, comparativo por 9 estamentos, armonización de acento y persistencia de preferencias.

### Mejorado
- Iconografía vectorial propia en Slint en barra lateral, cabecera, botones, KPIs, auditoría y ajustes (sin glifos Unicode ni cajitas en Windows).
- Cabecera limpia de una sola línea: periodo activo (`Febrero 2026`) mostrado una sola vez centrado, buscador `Ctrl+K` tipo campo y etiqueta de build solo en el pie de la barra lateral y Acerca de.
- Dashboard ampliado a los 8 KPI clicables del prototipo (plazas, cubiertas/vacantes, mujeres derivado del CI, en misión, pluriempleo/contrato, personas únicas por CI, nómina total mensual y alertas pendientes) y cuatro gráficos con colores independientes: barras verticales apiladas por los 10 estamentos reales (`Cubiertas` en verde salud / `Vacantes` en gris pizarra, eje 0–12), grupo salarial, desglose de nómina con importes y porcentaje, y edad/sexo agrupado vertical.
- Plantilla / Nómina alineada columna a columna con el prototipo (`Plaza`, `Nombre y apellidos`, `CI`, `Estamento`, `Cat.` `A`/`C`/`T`/`O`/`S`, `Grupo`, `Calculado`), códigos reales (`AD-001..004`, `C-001..003`, `E-001..004`, `ES-001..006`, `ET-001..006`, `M-001..010`, `OP-001..003`, `SE-001..003`, `TC-001..004`, `TG-001..004`), salarios de `2 910.00` a `9 560.00` (total `249 290.00`), filtros con desplegables, casillas «En misión» y «Solo con errores», edición/detalle y fila de totales al pie.
- Auditoría con tarjetas compactas idénticas a la referencia (etiqueta de severidad con icono, plaza, trabajador y estamento, título claro, explicación, «Actual / Sugerencia» y botones «Ver en plantilla», acción concreta, «Ignorar» y «Deshacer») cubriendo `ES-002`, `ET-003`, `M-002`, `TC-001`, `TG-001`, `AD-004`, `M-009` y el aviso de `ES-006`.
- Pantalla de acceso alineada a la referencia (barra superior con icono y cambio rápido de tema, campos con icono, ver/ocultar contraseña, botón «Entrar a RH Salud» y tarjetas clicables `admin / Admin123!` y `consulta / Lectura123!`).
- Ajustes organizados en tres tarjetas Fluent: «Apariencia y personalización» (tarjetas grandes de tema, acento «Sistema» + 5 propios, controles segmentados de densidad y texto, interruptor de transparencias), «Atajos de teclado» con teclas visuales y «RH Salud» compacto con `AboutSlint`.
- Comparativo enero → febrero 2026 actualizado a los 10 estamentos reales con lista nominal de altas, bajas y cambios.
- Flujos de CI en GitHub Actions sin doble compresión: `rh-salud-win64-test-bundle` sube los archivos sueltos de `dist/` y el release genera un único `.zip` portable limpio.
- Documentación del plan aprobado de [modos de trabajo](docs/MODOS_DE_TRABAJO.md) (Local, Principal / Cliente con SQLite y base remota SQL empezando por PostgreSQL), incluyendo decisiones `2-1-1-1`, seguridad, caché offline cifrada, vista previa de sincronización y copias/restauración. Todavía no implementado en código.
- Base Rust + Slint con ventana principal, tema claro/oscuro y etiqueta de build visible.
- Núcleo puro con dinero en centavos enteros, validación de CI y detección de CI duplicados, con tests.
- CI en GitHub Actions (formato, Clippy, tests, compilación Windows y artefacto de prueba) y workflow de release por etiqueta.
- Reglas de privacidad: datos reales, Excel original y bases SQLite fuera del repositorio.
