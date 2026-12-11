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

- PR #27, head `897d725`: 47 pruebas frontend, tipos, checker focalizado y build aprobados. GitHub informa `verify`, SonarCloud y Codecov aprobados; CodeQL Rust sigue en curso.
- PR #28, head `a824640`: 48 pruebas frontend, tipos, checker focalizado y build aprobados; los hooks de pre-push también pasaron. GitHub informa SonarCloud aprobado; `verify` y CodeQL Rust siguen en curso.
- PR #26: 73 pruebas backend SQLite, 51 pruebas frontend, tipos, checker focalizado y build aprobados localmente.
- Las tres PRs siguen abiertas y requieren aprobación humana. GitHub informa que #27 y #28 están detrás de `main`; #26 está bloqueada por falta de aprobación.

## Limitaciones

- La aprobación humana sigue siendo obligatoria para fusionar en `main`.
- No hay interfaz de Engram disponible para espejar este registro.
- No se alterará la base ni la topología de ramas sin evidencia de conflicto que lo requiera; si la actualización exige reescribir commits, detenerse y pedir decisión.

## Estado

Working — correcciones aplicadas y validaciones locales aprobadas; quedan pendientes los checks remotos de #26, los checks aún en curso de #27/#28 y la aprobación humana de las tres PRs.