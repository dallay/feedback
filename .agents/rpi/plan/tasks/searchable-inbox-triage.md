# Issue #3 — Bandeja buscable y triage privado

**Estado:** Ready **Ruta:** Delegated direct **Issue:** https://github.com/dallay/feedback/issues/3

## Objetivo

Permitir al owner buscar reportes, abrir un detalle privado de triage, añadir notas privadas,
revisar cambios de estado y enlazar un issue existente de Linear o GitHub.

## Tareas

- [x] Añadir búsqueda y paginación estable al dashboard global y a cada proyecto, conservando los
  filtros de categoría y estado.
- [x] Añadir una vista de detalle autenticada y aislada por proyecto.
- [x] Guardar notas privadas e historial de cambios de estado, y mostrarlos cronológicamente.
- [x] Guardar y abrir una URL de issue existente de Linear o GitHub, sin crear issues externos.
- [x] Cubrir búsqueda, filtros combinados, paginación determinista, registros antiguos sin
  categoría, resultados vacíos, autorización y aislamiento entre proyectos.
- [x] Validar pruebas backend y frontend, tipos, build y formato.

## Criterios de aceptación

- Las bandejas global y por proyecto buscan y paginan con orden estable; se combinan búsqueda,
  categoría y estado.
- Solo el owner autenticado puede ver los detalles, las notas privadas y el historial de estados.
- Las notas privadas no se exponen en el widget público ni en el endpoint anónimo de envío.
- Los cambios de estado añaden entradas al historial sin alterar los estados permitidos.
- El owner puede enlazar un issue existente de GitHub o Linear; la aplicación no crea issues
  externos.
- Las pruebas cubren registros antiguos sin categoría, resultados vacíos, autorización, aislamiento
  y paginación determinista.

## Decisiones y restricciones

- Usar páginas de 25 reportes en ambas bandejas.
- Conservar la autenticación del owner y los límites actuales de origen/CORS del widget.
- No añadir registro público, creación automática de tickets ni acceso público al triage.
- Escribir primero pruebas de regresión y comprobar RED antes de implementar.

## Evidencia

- RED: el flujo de triage devolvió `404 Not Found` antes de añadir la ruta y la vista de detalle.
- RED: al restaurar temporalmente los handlers previos, fallaron tres regresiones globales
  (búsqueda, resultado vacío y paginación) y dos de proyecto (búsqueda y paginación); los filtros
  existentes de categoría/estado pasaron. Se restauró la implementación al terminar estas
  comprobaciones.
- GREEN: suite backend completa con SQLite aprobada (52 pruebas); `npm test` aprobado (47 pruebas);
  `npm run types:check` y `npm run build` aprobados.
- GREEN: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `vp fmt --check`
  focalizado, `vp lint` focalizado con análisis de tipos y `git diff --check` aprobados.
- Advertencia: `npm run check` global sigue fallando por formato en 99 archivos sin cambios. Los
  archivos frontend modificados pasan los checks focalizados.
- Engram no está disponible en esta sesión; no se puede espejar este registro.
