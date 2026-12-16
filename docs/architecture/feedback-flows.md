# Flujos de Feedback

Estos diagramas complementan la [guía de arquitectura hexagonal](hexagonal-feedback.md) con los recorridos de ingreso de feedback y entrega de respuestas.

Los SVG son vistas estáticas de previsualización. GitHub no ejecuta los archivos HTML. Para explorar los diagramas interactivos, descarga [`feedback-intake.html`](feedback-intake.html) o [`feedback-reply-delivery.html`](feedback-reply-delivery.html) y abre el archivo descargado en un navegador.

## Ingreso desde el widget

![Secuencia de ingreso de feedback desde el widget](feedback-intake.svg)

El diagrama cubre la ruta principal hasta la persistencia. Deja fuera la rama opcional que registra y despacha un webhook cuando el proyecto tiene uno activo.

## Entrega de una respuesta

![Workflow de entrega de una respuesta al visitante](feedback-reply-delivery.svg)

El flujo muestra la programación asíncrona, los controles de autorización y lease, y las rutas de reintento o detención antes del envío.
