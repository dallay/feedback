# Respuestas del owner con consentimiento del visitante

## Ruta

- **Delegated direct**: la respuesta requiere cambios acoplados en el widget, el API, la base de
  datos, la bandeja privada y el envío de correo.
- La implementación continúa en `feat/searchable-inbox-triage`, porque la vista privada de detalle
  de feedback vive en ese worktree y sus cambios siguen sin commit.

## Alcance

- Registrar el consentimiento explícito por separado del email. El email y el consentimiento siguen
  siendo opcionales; no se atribuye consentimiento a registros existentes.
- Mostrar en el widget un control de consentimiento claro y localizado. El servidor solo registra el
  consentimiento cuando el visitante lo marca y proporciona un email válido.
- Permitir que el owner redacte, previsualice y envíe una respuesta individual desde el detalle
  privado.
- Guardar cada respuesta y su estado `queued`, `sent` o `failed`; usar el remitente y el mailer
  configurados por Laravel for Rust.
- Evitar que reintentos de la petición o del job creen envíos duplicados; permitir únicamente envíos
  iniciados explícitamente por el owner.

## Tareas

- [x] Añadir migración y modelo para el consentimiento nullable, sin atribuirlo a registros
  anteriores.
- [x] Añadir captura de consentimiento al widget, relay, validación API y pruebas de no regresión
  para envíos sin email.
- [x] Añadir migración y modelo de respuestas con clave única de idempotencia y estados de entrega.
- [x] Añadir vista previa, acción de envío autenticada y estado/historial de respuestas en el
  detalle privado.
- [x] Encolar el envío mediante el mailer configurado, con protección idempotente y registro final
  de fallos.
- [x] Probar consentimiento ausente/explícito, autorización y aislamiento de proyecto, preview sin
  envío, idempotencia, éxito y fallo del proveedor con un proveedor stub.
- [x] Actualizar `README.md` con configuración del remitente y worker.
- [x] Ejecutar la suite Rust, pruebas frontend, tipos, build, formato y clippy.

## Límites

- No se implementan respuestas masivas ni emails automáticos por cambio de estado.
- No se configura ni publica credenciales de un proveedor real.
- No se hace commit, push ni PR como parte de esta tarea.

## Evidencia y estado

- Issue: https://github.com/dallay/feedback/issues/4
- Verificado antes de escribir este registro: `.agents/rpi/plan/tasks/` es la ruta canónica;
  `plan/tasks/` no existe en el worktree y no hay colisión con este nombre de archivo.
- La documentación instalada de `laravel-rust 0.3.0` confirma mailer Resend, sender
  `MAIL_FROM_ADDRESS`/`MAIL_FROM_NAME`, `mail::fake()` y jobs con reintentos.
- Context7 agotó la cuota mensual en dos intentos; verifiqué las APIs de `laravel-rust 0.3.0`
  directamente en el código fuente bloqueado del crate.
- RED de consentimiento, verificado con la implementación temporalmente desactivada:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback reply_opt_in`
  falló en ambos casos esperados: aceptó opt-in sin email válido (201 en vez de 422) y guardó
  `reply_consent_at` como `NULL` al solicitar respuesta.
- RED de relay, verificado con la implementación temporalmente desactivada:
  `node --test --test-name-pattern='forwards explicit reply consent' resources/js/widget/relay.test.ts`
  falló porque el JSON no incluía `reply_consent: true`.
- GREEN de consentimiento y relay:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback`
  pasó (10/10); `node --test resources/js/widget/relay.test.ts` pasó (21/21); `npm run types:check`
  terminó correctamente.
- RED de acciones privadas:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management reply`
  ejecutó 5 pruebas y fallaron 4: tres solicitudes recibieron 404 y el preview autorizado devolvió
  `canReply: false`; la vista sin consentimiento pasó.
- RED de autenticación:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management guest_cannot_send_feedback_replies`
  recibió 404 en lugar de redirección a login.
- RED de entrega con proveedor stub:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_reply_delivery`
  compiló y falló en los cuatro casos: el estado quedó `queued`, no se registró ID ni fallo y el
  mailer configurado no envió el mensaje fake.
- GREEN de entrega reportado en la implementación delegada: el mismo comando pasó (4/4); cubre ID
  del proveedor, fallo seguro, reejecución idempotente, revalidación de consentimiento y remitente
  configurado.
- GREEN de envío privado:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_management`
  pasó (19/19), incluida autorización, alcance por proyecto, no envío automático al cambiar estado,
  preview sin correo y una sola respuesta/job por clave.
- RED de concurrencia, verificado de forma independiente:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test feedback_reply_delivery concurrent_reply_delivery_jobs_send_only_once`
  falló al observar dos envíos para la misma respuesta.
- GREEN de concurrencia, verificado de forma independiente: el mismo test pasó después de reclamar
  el envío con una actualización condicional atómica; dos jobs concurrentes produjeron un solo
  envío.
- Verificación final, verificada de forma independiente: la suite SQLite pasó (65/65); `npm test`
  pasó (48/48); `npm run types:check`, `npm run build`, `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings` y `git diff --check` terminaron con código 0.
- Frontend focalizado, verificado de forma independiente: `vp fmt --check` y
  `vp lint --type-aware --deny-warnings` pasaron en los ocho archivos seleccionados.
- No ejecuté `npm run check` global ni apliqué autofix global; los checks dirigidos cubrieron los
  archivos frontend afectados.
- Worktree verificado en `feat/searchable-inbox-triage`; los cambios del issue 3 siguen sin commit.
  No se creó commit, push ni PR.
- Estado: `Ready`.
- Próximo paso: configurar las credenciales de Resend y verificar la entrega en el entorno de
  despliegue cuando estén disponibles.
- Engram no está disponible en esta sesión; este registro no se espejó a memoria.