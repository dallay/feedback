# Categorías y filtros de feedback — Tareas RPI

**Ruta:** Delegated direct **Estado:** Ready **Actualizado:** 2026-12-11

## Objetivo

Añadir categorías de feedback al widget y filtros combinables al inbox global y a cada proyecto.
Esta es la primera entrega del producto ampliado; no incluye encuestas, capturas, SSO, boards
públicos, IA ni integraciones.

## Diseño y decisiones

- Diseño aprobado: `tmp/plans/2026-12-11-feedback-categories-design.md`.
- Plan táctico: `tmp/plans/2026-12-11-feedback-categories-implementation-plan.md`.
- Categorías fijas: `bug`, `feature`, `question`, `praise`; textos de interfaz en inglés y español.
- El widget nuevo requiere selección sin preseleccionar; el API acepta categoría ausente o `null`
  para compatibilidad con clientes antiguos.
- Persistencia nullable; las categorías se filtran en servidor junto al estado en dashboard y
  páginas de proyecto.

## Tareas

- [x] Añadir primero pruebas de backend para persistencia, validación y compatibilidad.
- [x] Agregar migración nullable, modelo y validación del endpoint.
- [x] Implementar filtros server-side combinables en dashboard y proyecto.
- [x] Añadir selección localizada, validación y relay de la categoría en el widget.
- [x] Mostrar etiquetas y controles de filtro en ambas vistas, conservando el query al navegar.
- [x] Actualizar README y este registro con evidencia.
- [x] Ejecutar pruebas backend SQLite, frontend, tipos, formato Rust, build y revisión de diff.

## Criterios de aceptación

- Cada categoría permitida se guarda; categorías vacías o desconocidas se rechazan sin guardar.
- Solicitudes antiguas con categoría ausente o `null` siguen funcionando y quedan sin categoría.
- El widget nuevo exige una selección y presenta las etiquetas/errores en inglés y español.
- Los filtros por categoría, estado y combinación funcionan en dashboard y proyecto; valores
  inválidos vuelven a `all` independientemente.
- Los resultados de un proyecto no incluyen feedback de otros proyectos.
- Se conservan las comprobaciones actuales de origen, CSP, rate limit y emisor del relay.

## Evidencia y límites

- El usuario seleccionó la primera entrega de categorías y filtros, confirmó selección obligatoria,
  solicitó filtros en ambos inboxes y aprobó el diseño.
- `tech-lead` revisó la arquitectura en modo READ-ONLY; recomendó columna nullable, validación fija
  y filtros AND en servidor.
- La nota temporal y este plan se guardan en rutas ignoradas/canónicas, respectivamente. Engram no
  está disponible en esta sesión, así que no se pudo espejar el registro.
- Se movió `ConvertEmptyStringsToNull` del ámbito global al grupo web para distinguir `category: ""`
  de ausencia/`null`; el endpoint conserva el email vacío como `NULL`.
- `just test`: 43 pruebas backend SQLite y 42 pruebas frontend aprobadas; `npm run types:check` y
  `npm run build` aprobados.
- `cargo fmt --all -- --check`, el checker frontend dirigido (11 archivos formateados; sin
  advertencias/lint/tipos en 10 archivos) y `git diff --check` aprobaron.
- Las pruebas se escribieron antes del código, pero no se ejecutaron en RED antes de implementar; la
  suite final sí pasó. Esta limitación queda registrada sin afirmar evidencia RED.
- No se aplicó la migración a PostgreSQL local ni se reinició la aplicación. Para probar en la app
  local, ejecutar `cargo run -- migrate` contra la base destino y reiniciar el backend;
  `public/feedback-loader.js` se incrusta durante la compilación.