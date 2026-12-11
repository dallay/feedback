# Alistamiento de las PRs abiertas #27–#29

## Ruta

- **Delegated direct**: corregir bloqueos de calidad en tres heads acumulativos y comprobar su estado en GitHub.
- Trabajar de forma aislada en las ramas de las PRs #27, #29 y #28, en ese orden. Añadir commits normales a las ramas existentes; no reescribir historia, hacer force-push ni eludir las protecciones de `main`.

## Alcance

- PR #27 (`feat/inbox-search-pagination`): eliminar el import `ref` si no tiene uso en ese head y dar un nombre accesible explícito al campo de nota privada.
- PR #29 (`yacosta738-patch-1`): conservar la eliminación aprobada de `skills-lock.json` y sincronizar la rama con `main`.
- PR #28 (`feat/feedback-status-history`): verificar los fixes publicados para transiciones atómicas, despacho idempotente y recuperación de entrega; añadir una regresión para solicitudes concurrentes con la misma clave.
- Consultar y registrar checks, cobertura, revisiones y el estado de merge de las tres PRs. No fusionar sin la aprobación humana requerida por el ruleset de `main`.

## Criterios de aceptación

- SonarCloud pasa en cada PR sin debilitar ni omitir reglas.
- `verify` y CodeQL completan con éxito en los heads actualizados; los checks requeridos quedan verdes.
- No se introduce regresión en las etiquetas visibles ni en sus nombres accesibles.
- Solicitudes simultáneas con la misma clave idempotente crean un solo reply y ambas reciben una respuesta válida.
- No se publican respuestas ni se resuelven hilos de revisión sin autorización explícita.
- Solo se fusionan PRs con checks requeridos verdes, conversaciones resueltas y aprobación humana válida; no se elude el ruleset.

## Validación

- Ejecutar pruebas frontend, comprobación de tipos, validación focalizada y build en los worktrees afectados.
- Confirmar en GitHub el resultado de SonarCloud, `verify`, CodeQL, cobertura, revisión humana y estado de merge después de cada push.
- Preservar el worktree de implementación existente y los artefactos locales sin seguimiento.

### Evidencia local y estado remoto

- PR #27: el merge local `88de093` integra `origin/main` (`7fbccf8`); aún no se publicó. El head remoto anterior tenía `verify`, CodeQL, SonarCloud y Codecov aprobados, una aprobación de `yuniel-acosta` y cero hilos sin resolver.
- PR #28, head remoto `37dae23`: contiene las correcciones revisadas por CodeRabbit, pero conserva cinco hilos obsoletos sin resolver, un review `CHANGES_REQUESTED` de CodeRabbit y no tiene aprobación humana vigente.
- PR #29: revisión `APPROVED` y cero hilos sin resolver; falta sincronizar la rama con la `main` actual y volver a validar los checks.
- La PR #26 ya está integrada en `main`. El ruleset requiere una aprobación humana válida, checks requeridos y conversaciones resueltas; no se elude.

## Limitaciones

- La aprobación humana sigue siendo obligatoria para fusionar en `main`.
- No hay interfaz de Engram disponible para espejar este registro.
- No se alterará la base ni la topología de ramas sin evidencia de conflicto que lo requiera; si la actualización exige reescribir commits, detenerse y pedir decisión.

## Estado

Working — el merge local de #27 está pendiente de publicación; #29 requiere sincronización y checks; #28 requiere prueba concurrente, checks y resolución autorizada de los hilos obsoletos y aprobación humana.