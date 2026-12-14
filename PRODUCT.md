# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- Propietario del sitio: crea proyectos, registra los orígenes web permitidos, instala el widget y
  revisa los comentarios en un dashboard privado.
- Visitante del sitio: envía feedback anónimo desde el widget incrustado, sin crear una cuenta.

## Product Purpose

Feedback es un inbox de feedback operado por el propietario. Permite reunir comentarios anónimos de
visitantes de sitios registrados y revisarlos desde una aplicación privada.

## Positioning

No hay un posicionamiento comparativo confirmado en la documentación revisada. El mecanismo conocido
es un widget de proyecto que carga un iframe en el sitio anfitrión y envía comentarios anónimos al
inbox del propietario. No se deben inventar ventajas comparativas.

## Operating Context

- El propietario entra en el dashboard con autenticación de sesión; no hay registro público ni un
  usuario predeterminado.
- El propietario crea un proyecto y registra los orígenes exactos de los sitios donde instalará el
  widget.
- Los visitantes envían feedback desde esos sitios. El propietario revisa las entradas en el inbox
  global o en la página del proyecto.
- La aplicación y la cola se ejecutan localmente con los comandos descritos en `README.md`;
  `pnpm run demo` sirve páginas estáticas separadas para probar la integración.

## Capabilities and Constraints

- El widget es anónimo y permite clasificar el feedback como Bug, Feature request, Question o
  Praise. El propietario puede filtrar por categoría y estado.
- El origen permitido debe coincidir exactamente e incluir esquema, host y puerto cuando
  corresponda. No acepta ruta, query, wildcard ni fragmento. `localhost` y `127.0.0.1` son orígenes
  distintos.
- El ID del proyecto es público y no es una credencial. La comprobación de `Origin` no impide que
  clientes no-browser falsifiquen el header.
- Los envíos tienen validación de entrada y rate limit de cinco solicitudes por minuto por proyecto
  e IP.
- El loader y el texto del widget admiten inglés y español; el dashboard comienza en inglés.
- No se debe cambiar el flujo de autenticación, el control exacto de origen ni los límites de abuso
  como parte de cambios de diseño de demos.

## Evidence on Hand

- La documentación de producto y el flujo de integración están en `README.md` y `.agents/AGENTS.md`.
- Las capacidades y restricciones anteriores se reflejan en el loader y el backend del repositorio.
- No hay testimonios, métricas de adopción, clientes aprobados ni afirmaciones comparativas
  verificadas en la documentación revisada. No se deben inventar.
- `demo/index.html` y `demo/marea.html` son páginas de demostración, no evidencia de clientes ni de
  uso real.
