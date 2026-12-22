# Contribuir a RH Salud

Gracias por el interés. RH Salud es una herramienta de plantilla y nómina de
salud para Windows, escrita en Rust con Slint.

## Regla de oro: datos reales nunca

Este repositorio es público y solo contiene código y **datos ficticios** de
prueba. Nunca subas nombres reales, carnets de identidad, salarios reales,
archivos `.xlsx` de trabajo ni bases `.db`/`.sqlite`. El `.gitignore` bloquea
esos formatos, pero la responsabilidad final es de quien sube el cambio. Si
detectas un dato real en el repo o en un issue, avisa de inmediato sin
repetirlo.

## Flujo de trabajo

- `main` siempre compila. Los cambios chicos van directo a `main`; las
  funciones grandes, en una rama corta `feat/...` o `fix/...` con pull request.
- Mensajes de commit en formato
  [Conventional Commits](https://www.conventionalcommits.org/es/):
  `feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`.
- Cada cambio visible para el usuario se anota en `CHANGELOG.md`, bajo
  `[Unreleased]`, en español llano.

## Antes de subir

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

El CI de GitHub Actions ejecuta lo mismo en Windows y deja un artefacto
portable de prueba en cada ejecución.

## Estilo

- Núcleo (`src/core.rs` y módulos puros) sin interfaz ni red, con tests.
- Dinero siempre en centavos enteros; el carnet de identidad, como texto.
- Interfaz Slint con estilo Fluent Design 2 de Windows 11, tema claro/oscuro
  y acento del sistema.
- Textos de la interfaz en español, claros y sin jerga.
