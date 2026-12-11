# CI con PostgreSQL y smoke E2E del widget

Ruta: **Delegated direct**

Issue: [#2 — Add PostgreSQL CI and a cross-origin widget smoke test](https://github.com/dallay/feedback/issues/2)

Estado: **Ready**

## Tareas

- `RPI-001`: Ejecutar en PR y `main` formato Rust, Clippy, lint/formato del E2E, tipos Vue, tests backend/frontend y build; usar PostgreSQL desechable para los tests de persistencia.
- `RPI-002`: Añadir un smoke test Playwright entre orígenes: enviar desde un origen autorizado y comprobar el feedback en el inbox autenticado; confirmar que un origen no autorizado no persiste entradas.
- `RPI-003`: Usar únicamente datos sintéticos, no depender de secretos de producción y conservar/subir trazas solo cuando falle el test.

## Criterios de aceptación

- El workflow se ejecuta en pull requests y pushes a `main`.
- CI ejecuta formato/Clippy/tests Rust, tests/build frontend, tipos Vue y lint/formato del test Playwright; la suite backend se conecta a PostgreSQL temporal.
- Playwright demuestra envío autorizado, visibilidad del registro en el inbox y rechazo/no persistencia desde un origen no autorizado.
- La configuración no requiere credenciales de producción; los traces se suben solo si falla Playwright.

## Evidencia

- `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` y `actionlint .github/workflows/ci.yml`: aprobados.
- `cargo test` contra PostgreSQL 17 desechable: 43 tests aprobados; `npm test`: 47 aprobados; `npm run types:check` y `npm run build`: aprobados.
- `npm exec -- vp lint e2e/widget-smoke.spec.js playwright.config.js --type-aware --deny-warnings` y `npm exec -- vp fmt --check e2e playwright.config.js package.json`: aprobados.
- `npm run test:e2e` en Chromium: 1/1 aprobado; el origen autorizado recibió HTTP `201` y apareció en el inbox; `4174` fue rechazado por CSP/CORS y el mensaje no persistió.
- `git diff --check`: aprobado. El workflow usa PostgreSQL `17-alpine`, datos sintéticos, permisos `contents: read` y carga `trace.zip` solo al fallar.

## Limitaciones

- `npm run check -- --no-fmt` falla en el chequeo interno de Vite Plus al resolver imports `.vue` en componentes existentes (`TS2307`); `vue-tsc --noEmit` sí pasa. Por eso CI usa lint dirigido a los archivos E2E nuevos y ejecuta el verificador Vue del proyecto para tipos.
- No se ejecutó el workflow remoto de GitHub Actions; se validó localmente con PostgreSQL 17, Playwright y `actionlint`.
- No se espejó este registro a Engram porque la sesión no expone una interfaz de memoria.

## Siguiente paso

- Publicar la rama y revisar su primera ejecución remota de GitHub Actions; esta sesión no hizo push ni creó un PR.