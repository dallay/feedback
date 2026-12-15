export const betaWaitlistMessages = {
    title: { en: 'Beta waitlist', es: 'Lista de espera de la beta' },
    description: {
        en: 'Review beta requests and choose which workspace to invite people to.',
        es: 'Revisa las solicitudes de beta y elige a qué espacio invitar a cada persona.',
    },
    pending: { en: 'Pending', es: 'Pendientes' },
    inviting: { en: 'Awaiting retry', es: 'Por reintentar' },
    queued: { en: 'Queued', es: 'En cola' },
    discarded: { en: 'Discarded', es: 'Descartadas' },
    search: { en: 'Search by email', es: 'Buscar por correo' },
    searchButton: { en: 'Search', es: 'Buscar' },
    requests: { en: 'Requests', es: 'Solicitudes' },
    email: { en: 'Email address', es: 'Correo electrónico' },
    requested: { en: 'Requested', es: 'Fecha de solicitud' },
    state: { en: 'State', es: 'Estado' },
    actions: { en: 'Actions', es: 'Acciones' },
    loading: { en: 'Loading requests…', es: 'Cargando solicitudes…' },
    noRequests: { en: 'No beta requests yet.', es: 'Todavía no hay solicitudes.' },
    noMatches: { en: 'No requests match your search.', es: 'No hay resultados para tu búsqueda.' },
    truncated: {
        en: 'Showing up to 100 requests. Search for a specific address.',
        es: 'Se muestran hasta 100 solicitudes. Busca una dirección concreta.',
    },
    invite: { en: 'Invite', es: 'Invitar' },
    retry: { en: 'Retry invitation', es: 'Reintentar invitación' },
    discard: { en: 'Discard', es: 'Descartar' },
    cancel: { en: 'Cancel', es: 'Cancelar' },
    workspace: { en: 'Destination workspace', es: 'Espacio de destino' },
    choose: { en: 'Choose a workspace', es: 'Elige un espacio' },
    queue: { en: 'Queue invitation', es: 'Poner invitación en cola' },
    discardConfirm: { en: 'Confirm discard', es: 'Confirmar descarte' },
    queuedNotice: { en: 'Invitation queued.', es: 'Invitación puesta en cola.' },
    discardNotice: { en: 'Request discarded.', es: 'Solicitud descartada.' },
    help: {
        en: 'Queuing is not delivery. Check the destination workspace for delivery and acceptance.',
        es: 'Poner en cola no confirma el envío. Consulta el espacio de destino para ver el envío y la aceptación.',
    },
    failed: {
        en: 'Could not update the waitlist. Refresh and retry.',
        es: 'No se pudo actualizar la lista. Actualiza y vuelve a intentarlo.',
    },
    unavailable: {
        en: 'The waitlist is unavailable. Try again shortly.',
        es: 'La lista no está disponible. Vuelve a intentarlo en unos instantes.',
    },
    conflict: {
        en: 'The request changed. Refresh the list before trying again.',
        es: 'La solicitud cambió. Actualiza la lista antes de volver a intentarlo.',
    },
    noDestination: {
        en: 'Invitations are unavailable or no eligible workspace is available.',
        es: 'Las invitaciones no están disponibles o no hay un espacio válido.',
    },
} as const;

export type BetaWaitlistTranslationKey = `waitlist.${keyof typeof betaWaitlistMessages}`;
