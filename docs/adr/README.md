# Registros de decisiones de arquitectura

Este directorio conserva las decisiones de arquitectura que afectan los límites y la operación del
sistema. Cada ADR registra el estado, el contexto, la decisión, sus consecuencias y la documentación
fuente. Los documentos fuente siguen siendo la referencia para los detalles operativos y las etapas
de implementación.

| ADR                                                                                                            | Decisión                                                                                              | Estado   |
|----------------------------------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------|----------|
| [ADR-0001: Arquitectura hexagonal orientada a capacidades](0001-capability-oriented-hexagonal-architecture.md) | Aplicar límites hexagonales por capacidad en el piloto de entrega de respuestas.                      | Accepted |
| [ADR-0002: Workspace como límite de tenant](0002-workspace-tenant-boundary.md)                                 | Usar `Workspace` como límite de tenant; tenencia e invitaciones activas en producción, RLS pendiente. | Accepted |
| [ADR-0003: Webhooks firmados por proyecto](0003-signed-project-webhooks.md)                                    | Entregar eventos opcionales por proyecto con firma HMAC y controles del destino.                      | Accepted |

## Estados

- `Proposed`: la decisión está documentada como propuesta y no se debe tratar como rollout
  terminado.
- `Accepted`: la decisión está documentada como adoptada; este estado no afirma que todas sus
  consecuencias o etapas de rollout estén completadas.
