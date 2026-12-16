export const invitationMessages = {
    destination: { en: 'Destination workspace', es: 'Espacio de destino' },
    acceptTitle: { en: 'Join a workspace', es: 'Únete a un espacio' },
    acceptDescription: {
        en: 'Accept the invitation to join your team on Margindrop.',
        es: 'Acepta la invitación para unirte a tu equipo en Margindrop.',
    },
    reopen: {
        en: 'Open the link from your invitation email.',
        es: 'Abre el enlace del correo de invitación.',
    },
    name: { en: 'Your name', es: 'Tu nombre' },
    linkFailed: {
        en: 'This link could not be accepted. If you already have an account, sign in and reopen the email.',
        es: 'No se pudo aceptar este enlace. Si ya tienes cuenta, inicia sesión y vuelve a abrir el correo.',
    },
    join: { en: 'Accept invitation', es: 'Aceptar invitación' },
    existing: { en: 'Already have an account?', es: '¿Ya tienes cuenta?' },
    manage: { en: 'Manage invitations', es: 'Gestionar invitaciones' },
    manageDescription: {
        en: 'Invite members by email. Each link can be used once within 24 hours.',
        es: 'Invita por correo. Cada enlace se puede usar una vez en 24 horas.',
    },
    send: { en: 'Send invitation', es: 'Enviar invitación' },
    queued: { en: 'Invitation request queued.', es: 'Solicitud de invitación en cola.' },
    revoked: { en: 'Invitation revoked.', es: 'Invitación revocada.' },
    managementFailed: {
        en: 'The invitation could not be updated. Check the email address or try again.',
        es: 'No se pudo actualizar la invitación. Comprueba el correo o inténtalo de nuevo.',
    },
    empty: { en: 'No invitations yet.', es: 'Todavía no hay invitaciones.' },
    stateAccepted: { en: 'Accepted', es: 'Aceptada' },
    stateExpired: { en: 'Expired', es: 'Caducada' },
    statePending: { en: 'Pending', es: 'Pendiente' },
    stateRevoked: { en: 'Revoked', es: 'Revocada' },
    stateQueued: { en: 'Queued', es: 'En cola' },
    stateSending: { en: 'Sending', es: 'Enviando' },
    stateFailed: { en: 'Not sent', es: 'No enviada' },
    stateUnconfirmed: { en: 'Delivery unconfirmed', es: 'Envío no confirmado' },
    revoke: { en: 'Revoke', es: 'Revocar' },
} as const;

export type InvitationTranslationKey = `invitations.${keyof typeof invitationMessages}`;
