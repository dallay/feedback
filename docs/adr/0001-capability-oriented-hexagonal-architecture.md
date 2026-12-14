# ADR-0001: Arquitectura hexagonal orientada a capacidades

**Estado:** Accepted

**Alcance:** Piloto de entrega de respuestas; aplicar el patrón a otras capacidades cuando sus
límites aporten valor.

## Contexto

Antes del piloto, el servicio de correo de Laravel reunía las reglas de consentimiento y leases, la
llamada al proveedor y las transacciones de base de datos. Probar la orquestación requería iniciar
la aplicación completa.

## Decisión

Organizar el trabajo nuevo por capacidad y separar sus módulos de dominio, aplicación e
infraestructura. Mantener el binario Rust existente y la integración con Laravel.

Para el piloto de entrega de respuestas, la cola de Laravel actúa como adaptador de entrada. El caso
de uso de aplicación reclama la respuesta, envía el mensaje mediante un puerto de proveedor y
finaliza la reclamación mediante un puerto de almacenamiento. Las reglas de dominio determinan qué
respuesta se puede reclamar y qué destinatario está autorizado. El adaptador de Laravel resuelve el
workspace heredado, bloquea y vuelve a cargar la fila, y convierte los datos persistidos.

Mantener las llamadas al proveedor fuera de las transacciones. Los tipos de framework, base de
datos, HTTP y correo no deben entrar en los módulos de dominio y aplicación.

## Consecuencias

- Las pruebas en memoria verifican el orden del caso de uso sin iniciar Laravel.
- Las pruebas existentes con PostgreSQL y SQLite siguen verificando marcas de tiempo persistidas,
  deduplicación y alcance por tenant.
- Las políticas de reintento, lease y trabajo serializado existentes no cambian como parte del
  piloto.
- Mover otras capacidades solo cuando necesiten límites claros. No introducir buses CQRS, crates
  separados ni un repositorio por tabla sin una necesidad concreta.

## Fuentes

- [Piloto de arquitectura hexagonal para feedback](../architecture/hexagonal-feedback.md)
