# RH Salud

Plantilla y nómina de salud para Windows, en Rust + Slint.

RH Salud convierte la base de datos Excel de plantilla/nómina en una aplicación
de escritorio con dashboard ejecutivo, tabla de plantilla y nómina, auditoría
automática de errores, comparativo mensual, importación de Excel y exportación
de vuelta en el mismo formato del archivo original. Tiene acceso con usuarios
administradores y de solo lectura; el permiso de exportación de cada lector lo
activa o desactiva un administrador.

## Privacidad

**Los datos reales nunca entran en este repositorio.** Ni nombres, ni carnets,
ni salarios, ni el Excel original, ni la base SQLite de trabajo. El repo solo
contiene código y datos ficticios de prueba. Los datos reales viven únicamente
en la PC donde se usa la app.

## Estado

Versión `0.1.0`, en desarrollo. Esta primera base trae la ventana principal
con tema claro/oscuro, etiqueta de build visible y el núcleo con reglas de
auditoría probadas. Las pantallas completas se portan desde el prototipo de
Google AI Studio.

## Versionado

- **SemVer** (`MAJOR.MINOR.PATCH`) en `Cargo.toml`, la única fuente de verdad.
- Etiqueta visible en la app: `RH Salud v0.1.0 · build N (commit)`, donde el
  número de build es el run de GitHub Actions.
- Etiquetas de Git `vX.Y.Z` para releases; `CHANGELOG.md` con `[Unreleased]`.
- Commits con Conventional Commits (`feat:`, `fix:`, `docs:`, `ci:`...).

## Compilar

Requiere Rust estable. En Windows:

```powershell
cargo test
cargo build --release
.\target\release\rh-salud.exe
```

Cada push a `main` compila en GitHub Actions y deja un artefacto
`rh-salud-win64-test-bundle` listo para probar en la PC.

## Estilo

Fluent Design 2 de Windows 11: tema claro/oscuro/automático y acento del
sistema por defecto, con acentos propios elegibles en Ajustes, notificaciones
y popups siguiendo el acento, y transparencias acrílicas con opción de
reducirlas.

La interfaz usa [Slint](https://slint.dev) bajo su licencia royalty-free para
escritorio, con atribución AboutSlint en la app, y
[SlintPlot](https://slintplot.dev) para los gráficos interactivos del dashboard.
La importación y exportación real de Excel (`.xlsx`) utilizan `calamine` y
`rust_xlsxwriter`.

## Documentación

- [Arquitectura](docs/ARQUITECTURA.md)
- [Esquema fijo de base de datos](docs/ESQUEMA_BASE_DATOS.md)
- [Modos de trabajo (plan aprobado)](docs/MODOS_DE_TRABAJO.md)
- [Versionado y releases](docs/VERSIONADO_Y_RELEASES.md)
- [Contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md) ·
  [Código de conducta](CODE_OF_CONDUCT.md) · [Changelog](CHANGELOG.md)

## Licencia

[MIT](LICENSE.md) © 2026 William Jiménez Puentes.

### Excepción de dependencia de gráficos (SlintPlot)

El código propio de RH Salud se distribuye bajo licencia **MIT**. La librería
[SlintPlot](https://github.com/trondegil/slintplot) se ofrece bajo licencia
triple (`GPL-3.0-only OR PolyForm-Noncommercial-1.0.0 OR
LicenseRef-SlintPlot-Commercial`). RH Salud la utiliza expresamente bajo la
opción **PolyForm Noncommercial 1.0.0** para uso **no comercial**. Cualquier
redistribución comercial cerrada requiere adquirir una licencia comercial de
SlintPlot o sustituir dicha dependencia.

