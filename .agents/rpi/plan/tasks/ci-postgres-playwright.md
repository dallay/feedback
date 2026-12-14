# CI con PostgreSQL y smoke E2E del widget

Ruta: **Delegated direct**

Issue: [#2 — Add PostgreSQL CI and a cross-origin widget smoke test](https://github.com/dallay/feedback/issues/2)

Estado: **Ready**

## Tareas

- `RPI-001`: Ejecutar en PR y `main` formato Rust, Clippy, lint/formato del E2E, tipos Vue, tests
  backend/frontend y build; usar PostgreSQL desechable para los tests de persistencia.
- `RPI-002`: Añadir un smoke test Playwright entre orígenes: enviar desde un origen autorizado y
  comprobar el feedback en el inbox autenticado; confirmar que un origen no autorizado no persiste
  entradas.
- `RPI-003`: Usar únicamente datos sintéticos, no depender de secretos de producción y
  conservar/subir trazas solo cuando falle el test.
- `RPI-004`: Corregir las alertas `githubactions:S6505`: bloquear scripts de ciclo de vida durante
  `npm ci` y ejecutar las herramientas instaladas localmente, sin `npm exec`.
- `RPI-005`: Generar reportes LCOV de Rust y frontend y publicarlos a Codecov con flags separados;
  mantener el reporte informativo hasta tener una línea base de cobertura.

## Criterios de aceptación

- El workflow se ejecuta en pull requests y pushes a `main`.
- CI ejecuta formato/Clippy/tests Rust, tests/build frontend, tipos Vue y lint/formato del test
  Playwright; la suite backend se conecta a PostgreSQL temporal.
- Playwright demuestra envío autorizado, visibilidad del registro en el inbox y rechazo/no
  persistencia desde un origen no autorizado.
- La configuración no requiere credenciales de producción; los traces se suben solo si falla
  Playwright.
- La instalación de npm no ejecuta scripts de dependencias; los comandos CI usan binarios instalados
  y no descargan paquetes al vuelo.
- Codecov recibe reportes reales de ambas suites y no impone un umbral de cobertura sin una línea
  base.
- El permiso OIDC se limita a un job de carga separado; no está disponible para pruebas ejecutadas
  desde PRs de forks.

## Decisiones

- Mantener el análisis automático de SonarCloud, que ya revisa la PR. No añadir el escáner CI de
  `cortex`: SonarCloud no permite combinar ambos modos y el análisis automático no importa reportes
  de cobertura.
- Usar OIDC para Codecov en vez de guardar un token. El job de carga se limita a `main` y PRs del
  mismo repositorio; las PRs de forks no reciben ese permiso.

## Evidencia

- `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` y
  `actionlint .github/workflows/ci.yml`: aprobados.
- `cargo test` contra PostgreSQL 17 desechable: 43 tests aprobados; `npm test`: 47 aprobados;
  `npm run types:check` y `npm run build`: aprobados.
-
`./node_modules/.bin/vp lint e2e/widget-smoke.spec.js playwright.config.js --type-aware --deny-warnings`
y `./node_modules/.bin/vp fmt --check e2e playwright.config.js package.json`: aprobados.
- `npm run test:e2e` en Chromium: 1/1 aprobado; el origen autorizado recibió HTTP `201` y apareció
  en el inbox; `4174` fue rechazado por CSP/CORS y el mensaje no persistió.
- `npm ci --ignore-scripts`: aprobado; la auditoría mantiene los 24 hallazgos previos (18 moderados
  y 6 altos), sin nuevas dependencias.
- `npm run test:coverage`: 47 tests aprobados y LCOV frontend generado; cobertura de líneas
  reportada por Node: 95.1% en módulos ejercitados.
- `cargo llvm-cov --features laravel-rust/database-sqlite --all-targets --lcov`: 43 tests aprobados
  y LCOV Rust generado.
- `npm run types:check`, `npm run build`, `actionlint`, Vite Plus lint/formato y validación del
  esquema `codecov.yml`: aprobados.
- `git diff --check`: aprobado. `verify` conserva `contents: read`; Codecov tiene un job OIDC
  separado y Playwright traces se cargan solo al fallar.
- Commit `1fd2116` publicado en `chore/postgres-playwright-ci`; GitHub Actions `48817467717` pasó
  `verify` y `Upload coverage to Codecov`.
- SonarCloud pasó en la PR #10; la API reporta 0 issues abiertos y las cuatro alertas
  `githubactions:S6505` originales en estado `CLOSED`.
- El job Codecov encontró ambos LCOV y completó ambos pasos de carga; el análisis automático
  SonarCloud no requiere un scanner CI adicional.

## Limitaciones

- `npm run check -- --no-fmt` falla en el chequeo interno de Vite Plus al resolver imports `.vue` en
  componentes existentes (`TS2307`); `vue-tsc --noEmit` sí pasa. Por eso CI usa lint dirigido a los
  archivos E2E nuevos y ejecuta el verificador Vue del proyecto para tipos.
- `taiki-e/install-action` no tiene `cargo-llvm-cov@0.9.4` precompilado para `x86_64_linux`;
  recurrió a `cargo-binstall` y el job terminó correctamente.
- No se espejó este registro a Engram porque la sesión no expone una interfaz de memoria.

## Siguiente paso

- La PR #10 permanece en borrador y no se fusionó; revisar el cambio y decidir cuándo marcarla lista
  para revisión.