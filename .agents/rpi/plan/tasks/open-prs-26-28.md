# Alistamiento de las PRs abiertas #27–#29

## Ruta

- **Delegated direct**: corregir bloqueos de calidad en tres heads acumulativos y comprobar su estado en GitHub.
- Trabajar de forma aislada en las ramas de las PRs #27, #29 y #28, en ese orden. Añadir commits normales a las ramas existentes; no reescribir historia, hacer force-push ni eludir las protecciones de `main`.

## Alcance

- PR #27 (`feat/inbox-search-pagination`): conservar el import `ref` requerido tras integrar `main` y dar un nombre accesible explícito al campo de nota privada.
- PR #29 (`yacosta738-patch-1`): confirmar la eliminación aprobada de `skills-lock.json` y su integración segura en `main`.
- PR #28 (`feat/feedback-status-history`): verificar los fixes para transiciones atómicas, despacho idempotente, recuperación de entrega y la prueba de solicitudes concurrentes con la misma clave que ya existe en la rama.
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

- PR #27, head `9e33eae`, base `aabadbd`: todos los checks requeridos pasan (`verify`, CodeQL, SonarCloud y Codecov incluidos); GitHub reporta `REVIEW_REQUIRED`.
- PR #28, head `37dae23`, base `b0240bf`: la prueba concurrente focalizada pasa en SQLite. El merge simulado encontró 11 conflictos y el diff contra `main` eliminaría el panel de respuestas y la migración de intentos; GitHub reporta cinco hilos sin resolver y `CHANGES_REQUESTED`. No fusionar esta rama tal cual.
- PR #29, head `6c5ba58`: fusionada en `main` (`aabadbd`) tras aprobación humana y todos los checks requeridos aprobados; GitHub marcó `mergeStateStatus=CLEAN` antes del merge.
- La PR #26 ya está integrada en `main`. El ruleset requiere una aprobación humana válida, checks requeridos y conversaciones resueltas; no se elude.

## Limitaciones

- La aprobación humana sigue siendo obligatoria para fusionar en `main`.
- No hay interfaz de Engram disponible para espejar este registro.
- No se alterará la base ni la topología de ramas sin evidencia de conflicto que lo requiera; si la actualización exige reescribir commits, detenerse y pedir decisión.

## Estado

Working — #29 está integrada; #27 tiene checks verdes y requiere aprobación humana; #28 requiere una decisión de alcance antes de resolver conflictos o cerrar la PR.