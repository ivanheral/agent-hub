---
name: ci-verify
description: >-
  Usa esta skill cuando el usuario pida validar el proyecto, comprobar que pasa
  CI antes de hacer commit/PR o revisar formato, clippy y tests unitarios de
  agent-hub.
---

# Verificación local equivalente a CI

Replica exactamente las comprobaciones de `.github/workflows/ci.yml`.

## Pasos

1. **Comprobar formato:**
   ```powershell
   cargo fmt --check
   ```
   Si falla, ejecuta `cargo fmt` (solo si el usuario permite modificar archivos) y vuelve a comprobar.

2. **Ejecutar Clippy estricto:**
   ```powershell
   cargo clippy --all-targets -- -D warnings
   ```
   No suprimas warnings con `#[allow(...)]` salvo que exista una razón justificada como en `catalog.rs`.

3. **Ejecutar tests unitarios:**
   ```powershell
   cargo test
   ```
   Para comprobar también que `Cargo.lock` está sincronizado (como en `release.yml`), puedes usar `cargo test --locked`.

4. **Resumir resultados:**
   - Informa en español qué comandos pasaron, cuántos tests se ejecutaron y cualquier aviso o error pendiente.
