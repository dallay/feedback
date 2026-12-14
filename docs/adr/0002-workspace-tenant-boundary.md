# ADR-0002: Workspace como límite de tenant

**Estado:** Proposed

**Alcance:** Decisión objetivo; el documento fuente describe una implementación por fases y
controles de producción pendientes.

## Contexto

La aplicación necesita admitir varias cuentas sin convertir `Project`, que representa la instalación
del widget, en el límite de tenant. La identidad de una persona debe poder existir globalmente y
tener roles distintos en workspaces distintos. El contexto de workspace no puede otorgar acceso solo
porque un cliente envíe un identificador.

## Decisión

Usar `Workspace` como límite de cuenta y tenant. Mantener `User` como identidad global y usar
`Membership` para asignar el rol de una persona en cada workspace. `Project` sigue representando la
instalación del widget.

Usar una sola base de datos y rutas privadas explícitas bajo `/w/{workspace}`. La selección guardada
en la sesión sirve solo como conveniencia; cada operación debe autorizar la membresía. No inferir
acceso a partir de un ID de workspace enviado por el cliente.

La propuesta incluye claves foráneas con tenant y políticas PostgreSQL RLS que fallen de forma
cerrada, con contexto de transacción y un rol de ejecución sin privilegios de propietario. El
onboarding inicial es solo por invitación; el registro público es una decisión independiente.

## Consecuencias

- Cada ruta privada y acceso de lectura o escritura debe comprobar la membresía y limitar los datos
  al workspace autorizado.
- El widget anónimo y los trabajos de cola deben obtener el contexto de workspace de datos
  verificados por el servidor, no del payload del visitante.
- La migración de datos heredados debe detenerse si la propiedad existente es ambigua; no debe
  asignar datos por suposición.
- El documento fuente mantiene pendientes las pruebas de producción con roles restringidos, la
  revisión de los procesos y el ensayo de rollout. No se debe interpretar este ADR como confirmación
  de que RLS o las invitaciones estén habilitados en producción.

## Fuentes

- [Diseño de tenancy de Margindrop SaaS](../workspace-tenancy.md)
