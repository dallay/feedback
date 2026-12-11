# Alistamiento de las PRs abiertas #27–#29

## Ruta

- **Delegated direct**: corregir bloqueos de calidad en tres heads acumulativos y comprobar su estado en GitHub.
- Trabajar de forma aislada en las ramas de las PRs #27, #29 y #28, en ese orden. Añadir commits normales a las ramas existentes; no reescribir historia, hacer force-push ni eludir las protecciones de `main`.

## Alcance

- PR #27 (`feat/inbox-search-pagination`): eliminar el import `ref` si no tiene uso en ese head y dar un nombre accesible explícito al campo de nota privada.
- PR #29 (`yacosta738-patch-1`): confirmar la eliminación aprobada de `skills-lock.json` y su integración segura en `main`.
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

- PR #27: el merge local `b3ce9e3` integra `origin/main` (`aabadbd`); falta publicar y ejecutar CI para ese head. El head anterior tenía todos los checks aprobados, pero la última actualización requiere una nueva aprobación humana.
- PR #28, head remoto `37dae23`: su diff contra la `main` actual eliminaría el panel de respuestas y la migración de intentos; además conserva cinco hilos sin resolver y un review `CHANGES_REQUESTED`. No se debe fusionar sin una decisión sobre cómo sustituir o cerrar esta PR.
- PR #29: fusionada en `main` tras aprobación humana y todos los checks requeridos aprobados; GitHub marcó `mergeStateStatus=CLEAN` antes del merge.
- La PR #26 ya está integrada en `main`. El ruleset requiere una aprobación humana válida, checks requeridos y conversaciones resueltas; no se elude.

## Limitaciones

- La aprobación humana sigue siendo obligatoria para fusionar en `main`.
- No hay interfaz de Engram disponible para espejar este registro.
- No se alterará la base ni la topología de ramas sin evidencia de conflicto que lo requiera; si la actualización exige reescribir commits, detenerse y pedir decisión.

## Estado

Working — #29 está integrada; #27 requiere publicar el merge de base, esperar CI y obtener aprobación humana; #28 requiere una decisión de alcance antes de cambios o cierre.