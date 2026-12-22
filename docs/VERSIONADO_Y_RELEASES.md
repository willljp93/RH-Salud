# Versionado y releases de RH Salud

## Versionado semántico

RH Salud usa [SemVer](https://semver.org/lang/es/): `MAJOR.MINOR.PATCH`.

- **0.1.0** es la etapa actual: base en construcción, aún no es la herramienta
  de trabajo diaria.
- **1.0.0** llegará cuando importe el Excel real, audite, compare meses y
  exporte como el original de forma fiable.
- `MINOR` sube con funciones nuevas compatibles; `PATCH`, con correcciones.

La versión vive en `Cargo.toml` y se muestra en la app junto a la compilación:
`RH Salud v0.1.0 · build N (commit)`. Así siempre sabes si estás probando lo
último.

## Changelog

`CHANGELOG.md` sigue [Keep a Changelog](https://keepachangelog.com/es-ES/):
todo cambio visible se anota bajo `[Unreleased]` en español llano, y al
publicar una versión esa sección se convierte en la de la versión con su fecha.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/es/):
`feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`.

## CI en cada push

El workflow **CI** compila en Windows en cada push a `main`: formato
(`cargo fmt --check`), Clippy estricto, tests y compilación release. Deja un
artefacto portable de prueba, `rh-salud-win64-test-bundle`, para descargar y
probar sin instalar. Los cambios solo de documentación no disparan el CI, y
las ejecuciones superadas se cancelan solas.

## Release oficial

La release se lanza creando una etiqueta `vX.Y.Z` (o a mano desde Actions) y
genera **dos artefactos**:

1. **Portable** — `RH-Salud-vX.Y.Z-win64-portable.zip`: ejecutable sin
   instalar, ideal para probar o llevar en una memoria.
2. **Instalable** — `RH-Salud-vX.Y.Z-instalador.exe`: instalador Inno Setup
   por usuario, con acceso en el menú Inicio y desinstalador. Los datos viven
   en AppData y se conservan al actualizar o desinstalar.

Ambos llevan su huella en `SHA256SUMS.txt`.

Antes de etiquetar: pasar `[Unreleased]` a la sección de la versión en
`CHANGELOG.md`, subir la versión en `Cargo.toml` y comprobar el CI verde.

## Datos reales

Ninguna release ni artefacto contiene datos reales. El repositorio es público
solo con código y datos ficticios; la plantilla real vive en la PC de cada
usuario.
