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
- Ajustes de apariencia con persistencia entre arranques: tema Claro / Oscuro / Automático, acento «Sistema» siguiendo Windows en vivo más 5 acentos propios (Verde salud, Azul, Teal, Violeta, Ámbar), densidad Cómoda / Compacta, texto Normal / Grande, interruptor «Reducir transparencias» y sección Acerca de con `AboutSlint`.
- Notificaciones, popups, diálogos, comandos y controles siguiendo el acento elegido, con efecto acrílico suave en barra lateral y diálogos que pasa a sólido al activar «Reducir transparencias».
- Paleta de comandos `Ctrl+K` (búsqueda por nombre, CI, plaza, cargo y pantalla respetando permisos), atajos `Alt+1..5` y ayuda `?`.
- Pruebas del núcleo y de navegación, roles, permiso de exportar, filtros, auditoría con deshacer, escalas IV–XXV, comparativo y persistencia de preferencias.
- Base Rust + Slint con ventana principal, tema claro/oscuro y etiqueta de build visible.
- Núcleo puro con dinero en centavos enteros, validación de CI y detección de CI duplicados, con tests.
- CI en GitHub Actions (formato, Clippy, tests, compilación Windows y artefacto de prueba) y workflow de release por etiqueta.
- Reglas de privacidad: datos reales, Excel original y bases SQLite fuera del repositorio.
