# RH Salud

Plantilla y nómina de salud para Windows, en Rust + Slint.

RH Salud convierte la gestión de plantilla y nómina en una aplicación nativa de escritorio para Windows con dashboard ejecutivo, tabla de plantilla con agrupación y subtotales por tramo, tablas estandarizadas con Slint Kit (`KitDataTable`), auditoría automática de consistencia salarial y demográfica, comparativo mensual de datos reales en SQLite, gestor de meses con copiado y creación manual, zona peligrosa de administración con respaldo verificado, e importación/exportación atómica de Excel y CSV.

## Privacidad y Datos

**Los datos reales nunca entran en este repositorio.** Ni nombres, ni carnets, ni salarios, ni el archivo original, ni la base SQLite de trabajo. El repositorio solo contiene código fuente y datos ficticios para pruebas unitarias. Los datos de trabajo reales residen exclusivamente de forma local en la máquina del usuario en `%LOCALAPPDATA%\RH-Salud`.

## Arquitectura y Componentes Clave

1. **Tablas Estandarizadas con Slint Kit (`KitDataTable`)**:
   - Tablas sencillas (Catálogos, Esquema dinámico, Escalas salariales, Auditoría, Comparativo, Usuarios, Registro de actividad, Mapeo Excel) integradas con Slint Kit `KitDataTable` 0.10.1 (`@kit`).
   - Selección múltiple, barra contextual de acciones (Editar, Copiar, Eliminar), ordenamiento por columnas, redimensión y diálogo modal de ajustes de tabla (tuerquita) en todas las tablas.
   - Tabla propia en Plantilla / Nómina: permite mostrar u ocultar cualquier columna, agrupar por estamento, categoría, grupo salarial, cargo o vínculo con conteo de plazas y subtotal de nómina en tiempo real, y visualización de cargo en tres estados (columna separada, bajo el nombre o totalmente oculto).

2. **Gestor de Meses Real**:
   - Almacenamiento relacional en SQLite v3 con vinculación por `month_id`. Catálogos, escalas salariales y esquemas compartidos entre períodos.
   - Selector interactivo de mes activo en la cabecera superior.
   - Operaciones de meses: crear mes vacío para llenado manual sin Excel, clonar mes existente (con o sin importes salariales), cerrar/reabrir mes y eliminar mes.
   - Selector de mes independiente en el Dashboard analítico.
   - Comparativo mensual estricto basado únicamente en meses reales registrados en SQLite.

3. **Zona Peligrosa en Administración**:
   - Exclusivo para administradores.
   - Acciones destructivas: vaciar mes activo, borrar mes activo o restablecer la base de datos completa.
   - Exige verificación previa de respaldo íntegro con la API en línea de SQLite (`PRAGMA quick_check == "ok"`).
   - Confirmación fuerte mediante escritura exacta de frase mecanografiada.

4. **Seguridad y Accesos**:
   - Cifrado seguro de contraseñas con Argon2id y migración transparente de hashes antiguos.
   - Sin credenciales prellenadas ni textos de contraseñas visibles en la interfaz.
   - Asistente de primer arranque: al iniciar con una base vacía sin usuarios, solicita la creación del Administrador principal y entrega un código único de recuperación de emergencia de 16 caracteres alfanuméricos.
   - Obligatoriedad de cambio de contraseña cuando `must_change_password` está activo.
   - Modal de recuperación de acceso con código único en la pantalla de inicio de sesión.
   - Si ocurre un fallo crítico al abrir la base SQLite, se muestra un diálogo de diagnóstico sin simular datos falsos en memoria.

5. **Tratamiento Regional Automático de Números**:
   - Detección automática de la configuración regional de Windows (`GetLocaleInfoEx`) para interpretar importes con punto o coma decimal (`4.500` o `4,500`).
   - Todo importe no vacío que no sea un número válido va directamente a Auditoría bajo la regla `importe-invalido`, sin convertirse silenciosamente a cero.

## Compilar y Ejecutar

Requiere Rust estable (Windows 10/11 recomendado):

```powershell
# Ejecutar pruebas unitarias de lógica y base de datos
cargo test --locked --all-targets

# Compilar binario de producción
cargo build --locked --release

# Ejecutar aplicación
.\target\release\rh-salud.exe
```

## Licencia

[GNU General Public License v3.0 or later (GPL-3.0-or-later)](LICENSE.md) © 2026 William Jiménez Puentes.

### Excepción de dependencia de gráficos (SlintPlot)

RH Salud utiliza [SlintPlot](https://github.com/trondegil/slintplot) bajo la licencia **PolyForm Noncommercial License 1.0.0** para fines no comerciales. Cualquier redistribución comercial cerrada requiere adquirir una licencia comercial de SlintPlot o sustituir dicha biblioteca.
