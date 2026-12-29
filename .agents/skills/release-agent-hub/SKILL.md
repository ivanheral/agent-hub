---
name: release-agent-hub
description: >-
  Usa esta skill cuando el usuario pida preparar una nueva versión/release de
  Agent Hub, subir la versión en Cargo.toml, compilar el binario release o
  generar el instalador de Windows con Inno Setup.
---

# Preparar y publicar una release de Agent Hub

## Pasos

1. **Actualizar la versión en `Cargo.toml`:**
   - Modifica `version = "X.Y.Z"` en `Cargo.toml`.
   - `installer/build-installer.ps1` y `.github/workflows/release.yml` leen automáticamente la versión desde `Cargo.toml`.
   - `updater.rs` usa `env!("CARGO_PKG_VERSION")` para comprobar auto-actualizaciones.

2. **Sincronizar `Cargo.lock` y validar:**
   - Ejecuta `cargo fmt --check`.
   - Ejecuta `cargo clippy --all-targets -- -D warnings`.
   - Ejecuta `cargo test` (actualiza `Cargo.lock` si es necesario) y comprueba luego con `cargo test --locked`.

3. **Generar binario e instalador de Windows (opcional en local):**
   - Asegúrate de tener Inno Setup 6 instalado (`winget install JRSoftware.InnoSetup`).
   - Ejecuta:
     ```powershell
     .\installer\build-installer.ps1
     ```
   - Verifica que se genera `dist\AgentHub-Setup-X.Y.Z.exe`.

4. **Publicación en GitHub Releases:**
   - Revisa `README.md` si hubo cambios funcionales importantes.
   - Haz commit de los cambios y crea un tag `vX.Y.Z`.
   - Al hacer push del tag `vX.Y.Z`, `.github/workflows/release.yml` ejecutará tests en Windows/Linux/macOS, compilará los 3 artefactos (`x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`), generará el instalador Inno Setup y publicará la Release automáticamente con notas.
