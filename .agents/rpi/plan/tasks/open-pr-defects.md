# Correcciones de defectos pendientes en PRs

## Ruta

- **Delegated direct**: los defectos requieren cambios coordinados en el historial de estados, el
  despacho y la entrega de respuestas, y su interfaz.
- Implementar en el worktree `feat/searchable-inbox-triage`, que contiene la cadena local de las PRs
  #16–#23. No actualizar `main`. El alcance de publicación acordado se limita a la PR #23; las PRs
  #17 y #19 quedan fuera.

## Alcance

- Hacer atómica la actualización del estado del feedback y la escritura de su evento; evitar estados
  anteriores obsoletos en transiciones concurrentes.
- Recuperar el despacho de una respuesta `queued` existente si falla el despacho inicial y se repite
  la solicitud con la misma clave idempotente.
- Recuperar reclamaciones de entrega abandonadas con un lease acotado, sin permitir que workers
  concurrentes envíen la misma respuesta.
- Reintentar de forma limitada los fallos transitorios del proveedor y registrar un fallo terminal
  visible.
- Mostrar errores de validación, HTTP y red en el formulario; diferenciar la aceptación en cola de
  la entrega completada.

## Criterios de aceptación

- El cambio de estado y su evento histórico se confirman juntos o se revierten juntos; las
  transiciones concurrentes registran el estado anterior real.
- Una solicitud repetida con la misma clave puede despachar una respuesta `queued` existente sin
  crear otra fila ni causar entregas concurrentes.
- Una reclamación abandonada se recupera al vencer el lease; workers concurrentes no reclaman a la
  vez una entrega activa.
- Los fallos del proveedor reciben reintentos limitados; el fallo terminal queda guardado y visible
  sin afirmar que el correo se entregó.
- Los errores HTTP y de red aparecen en la interfaz; `queued` se presenta como en cola, no como
  enviado.

## Evidencia

### Pruebas de regresión RED/GREEN

-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management status_change_rolls_back_when_history_cannot_be_written`:
RED dejó el registro en `resolved` tras fallar la inserción del evento; GREEN pasó al añadir la
transacción.
-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management concurrent_status_changes_record_the_actual_previous_status`:
RED registró `new` después de que `in progress` ya se había confirmado; GREEN pasó al volver a leer
bajo bloqueo.
-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management repeated_request_recovers_dispatch_for_an_existing_queued_reply`:
RED no encoló trabajos; GREEN encoló uno y conservó una sola fila de respuesta.
-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_reply_delivery reply_delivery_recovers_an_abandoned_claim_after_lease_expiry`:
RED dejó la respuesta `queued`; GREEN recuperó la reclamación y la marcó `sent`.
-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_reply_delivery provider_failure_retries_three_times_and_records_terminal_failure`:
RED con límite de un intento envió una vez en vez de tres; GREEN registró el estado terminal visible
`failed` con tres intentos.
-
`DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_reply_delivery transient_provider_failure_retries_and_marks_reply_sent`:
RED con límite de un intento dejó la respuesta `failed`; GREEN marcó `sent` tras el segundo intento.
-
`node --test --test-name-pattern='HTTP exceptions' resources/js/pages/Feedback/reply-submission.test.ts`:
RED no registró fallos; GREEN pasó al conectar `onHttpException`.
-
`node --test --test-name-pattern='network errors' resources/js/pages/Feedback/reply-submission.test.ts`:
RED no registró fallos; GREEN pasó al conectar `onNetworkError`.

### Validación

- Backend completo:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite` —
  70 pruebas aprobadas.
- Backend completo con PostgreSQL local:
  `DB_CONNECTION=postgres DATABASE_URL='postgres://postgres@127.0.0.1:5432/feedback' cargo test` —
  70 pruebas aprobadas, incluidas las transacciones y bloqueos de filas.
- Targets backend focalizados: `feedback_management` 22/22 y `feedback_reply_delivery` 7/7.
- `cargo fmt --all -- --check` — aprobado.
- `cargo clippy --all-targets -- -D warnings` — aprobado.
- `npm test` — 51/51 aprobadas.
- `npm run test:coverage` — 51/51 aprobadas; el reporte LCOV incluye `reply-submission.ts`.
- `npm run types:check` — aprobado.
- `npm run build` — aprobado.
- Check frontend focalizado:
  `npm run check -- resources/js/pages/Feedback/Show.vue resources/js/pages/Feedback/reply-submission.ts resources/js/pages/Feedback/reply-submission.test.ts package.json` —
  formato y lint/tipos aprobados para los archivos indicados.
- No se ejecutó `npm run check` global ni se aplicó autofix global; el check focalizado de los
  archivos afectados sí pasó.
- Los tipos y el runtime de Inertia 3.11.0 confirman que `onHttpException` recibe una respuesta HTTP
  y `onNetworkError` un error. La documentación y el código de Laravel for Rust 0.3.0 confirman las
  APIs de transacción, bloqueo de filas, reintentos de jobs, timeout y `Attempt::release`.

### Worktree y limitaciones

- La implementación se hizo solo en `/Users/acosta/Dev/worktrees/feedback-searchable-inbox`; al
  terminar esa etapa aún no había stage, commit ni publicación. `main` no cambió.
- Se preservaron los cambios locales preexistentes en
  `.agents/rpi/plan/tasks/searchable-inbox-triage.md` y `tests/feedback_management.rs`; el segundo
  archivo también contiene las nuevas pruebas de regresión.
- Las solicitudes repetidas de una respuesta aún `queued` pueden encolar varios jobs; la reclamación
  persistida y el lease permiten que solo un worker continúe con el envío.
- No se hizo smoke visual en navegador ni se enviaron correos con credenciales reales. Si el
  proveedor acepta un correo y el worker falla antes de guardar `sent`, la entrega exactamente una
  vez depende del soporte de idempotencia del proveedor.
- No se pudo sincronizar este registro con Engram porque la sesión no ofrece esa interfaz.

## Estado

La implementación está lista para revisión local. El alcance autorizado de publicación es la PR #23;
no incluye las PRs #17 y #19. Se registran arriba la falta de smoke visual/proveedor real y el
riesgo externo de entrega exactamente una vez.