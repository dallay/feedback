# Webhooks firmados por proyecto

Los webhooks son opcionales y tienen alcance por proyecto. Cada proyecto puede tener un endpoint HTTPS. Si no hay un endpoint activo, el envío de comentarios no crea ni despacha un evento webhook.

El trabajador de cola emite `feedback.submitted` y `feedback.status_changed` cuando el proyecto tiene un endpoint activo.

## Solicitud de entrega

Cada entrega es una solicitud HTTPS `POST` con estos encabezados:

| Encabezado | Significado |
| --- | --- |
| `X-Feedback-Delivery` | ID estable de la entrega. No cambia cuando el trabajador de cola reintenta. |
| `X-Feedback-Event` | Tipo de evento, por ejemplo `feedback.submitted`. |
| `X-Feedback-Timestamp` | Marca de tiempo Unix en segundos para este intento. |
| `X-Feedback-Signature` | Firma HMAC-SHA256 con versión: `v1=<hexadecimal en minúsculas>`. |

La entrada de la firma es la marca de tiempo, un punto y el cuerpo UTF-8 exacto de la solicitud:

```text
HMAC-SHA256(signing_key, timestamp + "." + raw_request_body)
```

Verifica la firma contra el cuerpo original de la solicitud con una comparación de tiempo constante. Rechaza marcas de tiempo fuera de la ventana permitida para evitar repeticiones. Usa el `id` estable del evento para ignorar entregas duplicadas después de los reintentos.

## Estructura del evento

`feedback.submitted` tiene un ID de evento y una hora de creación estables. El cuerpo solo incluye los identificadores del proyecto y del comentario, la categoría y el estado. No incluye el texto del comentario, el correo del visitante ni el contexto de reproducción.

```json
{
  "id": "evt_123",
  "type": "feedback.submitted",
  "created_at": "2026-12-13T20:00:00Z",
  "data": {
    "project_id": 42,
    "feedback_id": 991,
    "category": "bug",
    "previous_status": null,
    "status": "new"
  }
}
```

`feedback.status_changed` usa la misma estructura e incluye `project_id`, `feedback_id`, `category`, `previous_status` y el nuevo `status`.

## Controles del endpoint y las entregas

- Configura el endpoint desde la página del proyecto. La clave de firma se muestra una sola vez al crearla o rotarla y se cifra en reposo.
- Usa un nombre de host con una dirección DNS pública. El endpoint debe usar HTTPS en el puerto 443 y no debe incluir credenciales, parámetros ni fragmentos.
- Antes de cada intento, el trabajador de cola resuelve el nombre de host y rechaza el destino si alguna dirección resuelta no es pública. Fija las direcciones aceptadas, desactiva los proxies del entorno, no sigue redirecciones y aplica límites de tiempo de conexión y solicitud.
- El trabajador de cola reintenta cada entrega fallida hasta tres veces. La página del proyecto muestra el último estado, la cantidad de intentos y un mensaje genérico de error. El propietario puede iniciar manualmente un nuevo ciclo de tres intentos para una entrega fallida.
<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:07ff6ab236816134d10052a30ecc7344e1bb6ccf5ca7878ddecff308effaa3b8 -->

- La lista reciente muestra las diez últimas entregas. Abre **Entregas fallidas** para consultar todas las entregas pendientes de reintento, por páginas.
- El historial de entregas no guarda cuerpos de respuesta, claves de firma, texto de comentarios ni correos de visitantes.

## Recuperación de la cola

Ejecuta `schedule:work` junto con el trabajador de cola. La configuración de producción incluye este servicio. El programador ejecuta `webhooks:recover` cada minuto para buscar entregas pendientes que quedaron sin trabajo en la cola. Una reserva de despacho caduca a los 35 minutos, después del plazo de reintentos del trabajo. También puedes ejecutar `webhooks:recover` manualmente.

<!-- /coderabbit-ai-generated:v1 -->
