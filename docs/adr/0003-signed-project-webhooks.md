# ADR-0003: Webhooks firmados por proyecto

**Estado:** Accepted

## Contexto

Los propietarios pueden enviar eventos a endpoints que controlan. Las entregas deben permitir
verificar el origen y la integridad del mensaje, reconocer reintentos y limitar el riesgo de
solicitudes hacia destinos internos. El payload también debe evitar exponer el texto del comentario
y los datos de contacto del visitante.

## Decisión

Hacer opcionales los webhooks y configurarlos por proyecto. Enviar los eventos mediante HTTPS, con
una firma HMAC-SHA256 versionada que se calcula sobre la marca de tiempo y el cuerpo original de la
solicitud. Cada entrega conserva un ID estable para que el receptor pueda detectar duplicados.

Antes de cada intento, resolver el host y rechazar la entrega si alguna dirección no es pública.
Fijar las direcciones aceptadas, desactivar los proxies del entorno y no seguir redirecciones.
Reintentar una entrega fallida hasta tres veces; permitir que el propietario inicie manualmente otro
ciclo.

Limitar los eventos a identificadores y estados del proyecto y del comentario. No incluir el texto
del comentario, el correo del visitante ni el contexto de reproducción.

## Consecuencias

- El receptor debe verificar la firma usando el cuerpo original, comparar en tiempo constante,
  rechazar marcas de tiempo fuera de la ventana permitida y deduplicar por el ID estable del evento.
- El endpoint debe cumplir las restricciones de host público, HTTPS en el puerto 443 y formato de
  URL configurado por el proyecto.
- El historial de entregas no conserva cuerpos de respuesta, claves de firma, texto de comentarios
  ni correos de visitantes.

## Fuentes

- [Documentación de webhooks firmados por proyecto](../webhooks.md)
