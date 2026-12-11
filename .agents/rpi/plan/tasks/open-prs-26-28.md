# Alistamiento de las PRs abiertas #26–#28

## Ruta

- **Delegated direct**: corregir bloqueos de calidad en tres heads acumulativos y comprobar su estado en GitHub.
- Trabajar de forma aislada en las ramas de las PRs #27, #28 y #26, en ese orden. Añadir commits normales a las ramas existentes; no reescribir historia, hacer force-push ni eludir las protecciones de `main`.

## Alcance

- PR #27 (`feat/inbox-search-pagination`): eliminar el import `ref` si no tiene uso en ese head y dar un nombre accesible explícito al campo de nota privada.
- PR #28 (`feat/feedback-status-history`): dar nombres accesibles explícitos al campo de nota privada, al campo de URL de issue y al consentimiento de respuesta.
- PR #26 (`feat/feedback-reply-api`): aplicar los mismos nombres accesibles explícitos a los controles de su head final, preservando la etiqueta del cuerpo de respuesta ya existente.
- Consultar y registrar checks, cobertura, revisiones y el estado de merge de las tres PRs. No fusionar sin la aprobación humana requerida por el ruleset de `main`.

## Criterios de aceptación

- SonarCloud pasa en cada PR sin debilitar ni omitir reglas.
- `verify` y CodeQL completan con éxito en los heads actualizados; los checks requeridos quedan verdes.
- No se introduce regresión en las etiquetas visibles ni en sus nombres accesibles.
- Las PRs quedan listas para revisión humana; ninguna se aprueba ni se fusiona desde esta tarea.

## Validación

- Ejecutar pruebas frontend, comprobación de tipos, validación focalizada y build en los worktrees afectados.
- Confirmar en GitHub el resultado de SonarCloud, `verify`, CodeQL, cobertura, revisión humana y estado de merge después de cada push.
- Preservar el worktree de implementación existente y los artefactos locales sin seguimiento.

### Evidencia local y estado remoto

- PR #27, head `88c78c5`: se integró `origin/main` con un merge commit; los hooks de pre-push pasaron backend, 47 pruebas frontend y tipos. Los checks remotos de este nuevo head están pendientes; en el head anterior pasaron `verify`, CodeQL, SonarCloud y Codecov.
- PR #28, head `e9d49ae`: se integró `origin/main` con un merge commit; los hooks de pre-push pasaron backend, 48 pruebas frontend y tipos. Los checks remotos de este nuevo head están pendientes; en el head anterior pasaron `verify`, CodeQL, SonarCloud y Codecov.
- PR #26: el head remoto `ca9dbee` tenía todos sus checks aprobados. El merge local `9ab79eb` conserva esa actualización y el commit RPI local; en el estado combinado pasaron 73 pruebas backend SQLite, 51 frontend, tipos, checker focalizado, build, formato Rust y Clippy. Falta publicar la actualización local.
- Las tres PRs siguen abiertas y requieren una aprobación humana; el ruleset también exige que la rama incluya la última `main`. #27 y #28 ya integraron esa base; #26 también la contiene.

## Limitaciones

- La aprobación humana sigue siendo obligatoria para fusionar en `main`.
- No hay interfaz de Engram disponible para espejar este registro.
- No se alterará la base ni la topología de ramas sin evidencia de conflicto que lo requiera; si la actualización exige reescribir commits, detenerse y pedir decisión.

## Estado

Working — correcciones y merges de base validados localmente; queda publicar #26, esperar checks remotos de los nuevos heads y obtener la aprobación humana requerida para cada PR.