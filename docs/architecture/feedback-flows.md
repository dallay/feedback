# Flujos de Feedback

Estos diagramas complementan la [guía de arquitectura hexagonal](hexagonal-feedback.md) con los recorridos de ingreso de feedback y entrega de respuestas.

Los SVG son vistas estáticas. Selecciona cada imagen para abrir el HTML interactivo, que conserva las referencias al código usado como fuente.

## Ingreso desde el widget

[![Secuencia de ingreso de feedback desde el widget](feedback-intake.svg)](feedback-intake.html)

El diagrama cubre la ruta principal hasta la persistencia. Deja fuera la rama opcional que registra y despacha un webhook cuando el proyecto tiene uno activo.

## Entrega de una respuesta

[![Workflow de entrega de una respuesta al visitante](feedback-reply-delivery.svg)](feedback-reply-delivery.html)

El flujo muestra la programación asíncrona, los controles de autorización y lease, y las rutas de reintento o detención antes del envío.
