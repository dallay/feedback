import { ref } from 'vue';
import { dashboardMessages } from './dashboard/messages.ts';
import { invitationMessages, type InvitationTranslationKey } from './invitations/messages.ts';
import { betaWaitlistMessages, type BetaWaitlistTranslationKey } from './workspaces/beta-waitlist-messages.ts';
import { workspaceCreationMessages } from './workspaces/creation-messages.ts';

export type Locale = 'en' | 'es';
export type LocaleStorage = Pick<Storage, 'getItem' | 'setItem'>;

const reproductionContextLabels = {
    pagePath: ['Page path', 'Ruta de la página'],
    pathOmitted: [
        'Omitted because this route has dynamic segments.',
        'Omitida porque esta ruta tiene segmentos dinámicos.',
    ],
    appVersion: ['App version', 'Versión de la aplicación'],
    viewport: ['Approximate viewport', 'Tamaño aproximado de la ventana'],
} as const;

const pairedMessages = {
    ...dashboardMessages,
    ...workspaceCreationMessages,
    'workspaceLifecycle.settings': ['Workspace settings', 'Ajustes del espacio'],
    'workspaceLifecycle.name': ['Workspace name', 'Nombre del espacio'],
    'workspaceLifecycle.save': ['Save', 'Guardar'],
    'workspaceLifecycle.members': ['Members', 'Miembros'],
    'workspaceLifecycle.owner': ['Owner', 'Propietario'],
    'workspaceLifecycle.member': ['Member', 'Miembro'],
    'workspaceLifecycle.transfer': ['Transfer ownership', 'Transferir propiedad'],
    'workspaceLifecycle.remove': ['Remove', 'Quitar'],
    'workspaceLifecycle.confirmRemove': [
        'Remove this member from the workspace?',
        '¿Quitar a este miembro del espacio?',
    ],
    'workspaceLifecycle.confirmTransfer': [
        'Transfer ownership? You will become a member.',
        '¿Transferir la propiedad? Pasarás a ser miembro.',
    ],
    'workspaceLifecycle.confirmArchive': [
        'Leave and archive this workspace for 30 days?',
        '¿Salir y archivar este espacio durante 30 días?',
    ],
    'workspaceLifecycle.confirmLeave': ['Leave this workspace?', '¿Salir de este espacio?'],
    'workspaceLifecycle.close': ['Leave or close workspace', 'Salir o cerrar el espacio'],
    'workspaceLifecycle.closeDescription': [
        'Transfer ownership before leaving if you are the last owner and other members remain. An empty workspace is archived for 30 days.',
        'Transfiere la propiedad antes de salir si eres el último propietario y quedan otros miembros. Un espacio vacío se archiva durante 30 días.',
    ],
    'workspaceLifecycle.leave': ['Leave workspace', 'Salir del espacio'],
    'workspaceLifecycle.erase': ['Delete permanently', 'Eliminar definitivamente'],
    'workspaceLifecycle.eraseDescription': [
        'This permanently deletes projects and feedback and stops their widgets. This action cannot be undone.',
        'Se eliminarán definitivamente los proyectos y el feedback, y sus widgets dejarán de funcionar. Esta acción no se puede deshacer.',
    ],
    'workspaceLifecycle.password': ['Current password', 'Contraseña actual'],
    'workspaceLifecycle.confirmDelete': ['Confirm permanent deletion', 'Confirmar el borrado definitivo'],
    'workspaceLifecycle.cancel': ['Cancel', 'Cancelar'],
    'workspaceLifecycle.archived': ['Archived workspaces', 'Espacios archivados'],
    'workspaceLifecycle.archivedDescription': [
        'Restore a workspace before its retention period ends.',
        'Restaura un espacio antes de que termine el plazo de conservación.',
    ],
    'workspaceLifecycle.archivedEmpty': [
        'No archived workspaces to restore.',
        'No hay espacios archivados para restaurar.',
    ],
    'workspaceLifecycle.purgeAt': ['Scheduled deletion:', 'Borrado programado:'],
    'workspaceLifecycle.restore': ['Restore', 'Restaurar'],
    'workspaceLifecycle.lastOwner': ['Transfer ownership before leaving.', 'Transfiere la propiedad antes de salir.'],
    'workspaceLifecycle.membersRemain': [
        'Other members still belong to this workspace.',
        'Todavía hay otros miembros asignados al espacio.',
    ],
    'workspaceLifecycle.invalidPassword': ['The password is incorrect.', 'La contraseña no es correcta.'],
    'workspaceLifecycle.notFound': [
        'This workspace or member is no longer available.',
        'El espacio o miembro ya no está disponible.',
    ],
    'workspaceLifecycle.invalidInput': [
        'Check the information and try again.',
        'Revisa los datos y vuelve a intentarlo.',
    ],
    'workspaceLifecycle.error': [
        'Could not update the workspace. Try again.',
        'No se pudo actualizar el espacio. Vuelve a intentarlo.',
    ],
    'workspaces.switch': ['Switch workspace', 'Cambiar de espacio'],
    'nav.account': ['Account menu', 'Menú de cuenta'],
    'nav.appVersion': ['App version', 'Versión de la aplicación'],
    'workspaces.title': ['Workspaces', 'Espacios de trabajo'],
    'workspaces.description': [
        'Choose a workspace to open its projects and inbox.',
        'Elige un espacio para abrir sus proyectos y bandeja.',
    ],
    'workspaces.empty': [
        'This account does not belong to any workspaces yet.',
        'Esta cuenta aún no pertenece a ningún espacio.',
    ],
    'feedback.replyTitle': ['Reply to visitor', 'Responder al visitante'],
    'feedback.replyDescription': [
        'The visitor agreed to receive a reply by email.',
        'El visitante aceptó recibir una respuesta por correo electrónico.',
    ],
    'feedback.replyUnavailable': [
        'A reply is unavailable because the visitor did not provide both an email address and consent.',
        'No se puede responder porque el visitante no proporcionó correo y consentimiento.',
    ],
    'feedback.backToInbox': ['Back to inbox', 'Volver a la bandeja'],
    'feedback.reportContext': ['Report context', 'Contexto del reporte'],
    'feedback.replyBody': ['Your reply', 'Tu respuesta'],
    'feedback.replyBodyPlaceholder': ['Write your reply…', 'Escribe tu respuesta…'],
    'feedback.replyPreviewAction': ['Preview reply', 'Previsualizar respuesta'],
    'feedback.replyPreviewTitle': ['Email preview', 'Vista previa del correo'],
    'feedback.replyTo': ['To', 'Para'],
    'feedback.replySubject': ['Subject', 'Asunto'],
    'feedback.replySend': ['Send reply', 'Enviar respuesta'],
    'feedback.replySending': ['Sending reply…', 'Enviando respuesta…'],
    'feedback.replyQueued': ['Reply queued for delivery.', 'La respuesta quedó en cola para su envío.'],
    'feedback.replySendFailed': [
        'The reply could not be queued. Please try again.',
        'No se pudo poner la respuesta en cola. Inténtalo de nuevo.',
    ],
    'feedback.replyHistory': ['Reply history', 'Historial de respuestas'],
    'feedback.replyStatusQueued': ['Queued', 'En cola'],
    'feedback.replyStatusSent': ['Sent', 'Enviada'],
    'feedback.replyStatusFailed': ['Failed', 'Fallida'],
    'feedback.duplicateGroup': ['Related reports', 'Reportes relacionados'],
    'feedback.duplicateCount': ['Reports in this group', 'Reportes en este grupo'],
    'feedback.duplicateEmpty': ['No related reports yet.', 'Aún no hay reportes relacionados.'],
    'feedback.duplicateReport': ['Report', 'Reporte'],
    'feedback.duplicateIdLabel': ['Find a report to link', 'Buscar un reporte para vincular'],
    'feedback.duplicateSearchPlaceholder': ['Search by message text or #ID…', 'Buscar por texto del mensaje o #ID…'],
    'feedback.duplicateSearching': ['Searching eligible reports…', 'Buscando reportes elegibles…'],
    'feedback.duplicateNoCandidates': [
        'No eligible reports match your search.',
        'Ningún reporte elegible coincide con tu búsqueda.',
    ],
    'feedback.duplicateSearchFailed': [
        'Could not load candidate reports. Try again.',
        'No se pudieron cargar los reportes candidatos. Inténtalo de nuevo.',
    ],
    'feedback.duplicateClearSelection': ['Clear selected report', 'Quitar reporte seleccionado'],
    'feedback.linkDuplicate': ['Link report', 'Vincular reporte'],
    'feedback.unlinkDuplicate': ['Unlink', 'Desvincular'],
    'feedback.statusSaving': ['Saving…', 'Guardando…'],
    'feedback.statusRateLimited': [
        'Too many status updates. Wait a moment and try again.',
        'Demasiados cambios de estado. Espera un momento e inténtalo de nuevo.',
    ],
    'feedback.statusUpdateFailed': [
        'Could not update status. Try again.',
        'No se pudo actualizar el estado. Inténtalo de nuevo.',
    ],
    'feedback.duplicateMember': [
        'This report is part of the group for report',
        'Este reporte forma parte del grupo del reporte',
    ],
    'feedback.viewCanonical': ['View canonical report', 'Ver reporte principal'],
    'feedback.replyBodyInvalid': [
        'Enter a reply of no more than 2,000 characters.',
        'Escribe una respuesta de no más de 2000 caracteres.',
    ],
    'auth.welcome': ['Sign in to Margindrop', 'Accede a Margindrop'],
    'auth.description': [
        'Private owner access. There is no public sign-up.',
        'Acceso privado para propietarios. No hay registro público.',
    ],
    'projects.new': ['New project', 'Nuevo proyecto'],
    'projects.cancel': ['Cancel', 'Cancelar'],
    'projects.search': ['Search projects', 'Buscar proyectos'],
    'projects.noMatches': ['No projects match your search.', 'Ningún proyecto coincide con la búsqueda.'],
    'projects.clearSearch': ['Clear search', 'Borrar búsqueda'],
    'projects.actions': ['Actions', 'Acciones'],
    'projects.actionsFor': ['Actions for', 'Acciones para'],
    'projects.updated': ['Last updated', 'Última actualización'],
    'projects.manageOrigins': ['Manage website origins', 'Gestionar orígenes'],
    'projects.createDescription': [
        'Name the project and enter the exact website origin. You will add the widget next.',
        'Escribe el nombre del proyecto y el origen exacto del sitio. Después instalarás el widget.',
    ],
    'projects.originLabel': ['Website origin', 'Origen del sitio web'],
    'projects.originPlaceholder': ['https://www.example.com', 'https://www.example.com'],
    'projects.originHelp': [
        'Enter the exact origin only: scheme, host, and optional port. No path or trailing slash. www and non-www are different origins.',
        'Escribe solo el origen exacto: protocolo, dominio y puerto opcional. Sin ruta ni barra final. www y el dominio sin www son orígenes distintos.',
    ],
    'projectShow.tabsLabel': ['Project sections', 'Secciones del proyecto'],
    'projectShow.tab.feedback': ['Feedback', 'Comentarios'],
    'projectShow.tab.installation': ['Installation', 'Instalación'],
    'projectShow.tab.appearance': ['Appearance', 'Apariencia'],
    'projectShow.tab.webhooks': ['Webhooks', 'Webhooks'],
    'projectShow.setupTitle': ['Set up the feedback widget', 'Configura el widget de comentarios'],
    'projectShow.setupDescription': [
        'Authorize your website, install the snippet, and verify that the widget loads.',
        'Autoriza tu sitio, instala el fragmento y verifica que el widget cargue.',
    ],
    'projectShow.stepAuthorize': ['1. Authorize your website', '1. Autoriza tu sitio web'],
    'projectShow.stepInstall': ['2. Install the widget', '2. Instala el widget'],
    'projectShow.stepVerify': ['3. Verify the widget', '3. Verifica el widget'],
    'projectShow.originAuthorized': ['Origin authorized', 'Origen autorizado'],
    'projectShow.installInstructions': [
        'Copy this snippet and add it before the closing body tag. Optional: set data-app-version="2.4.1" and data-route-template="/projects/:projectId" on the script; dynamic paths are omitted unless you configure a safe template.',
        'Copia este fragmento y agrégalo antes de la etiqueta de cierre body. Opcional: define data-app-version="2.4.1" y data-route-template="/projects/:projectId" en el script; las rutas dinámicas se omiten si no configuras una plantilla segura.',
    ],
    'feedback.reproductionContext': ['Reproduction context', 'Contexto de reproducción'],
    'feedback.reproductionPagePath': reproductionContextLabels.pagePath,
    'feedback.reproductionPathOmitted': reproductionContextLabels.pathOmitted,
    'feedback.reproductionAppVersion': reproductionContextLabels.appVersion,
    'feedback.reproductionViewport': reproductionContextLabels.viewport,
    'feedback.screenshotTitle': ['Screenshot', 'Captura de pantalla'],
    'feedback.screenshotAlt': ['Bug report screenshot attachment', 'Captura de pantalla adjunta al reporte de error'],
    'feedback.screenshotDelete': ['Delete screenshot', 'Eliminar captura'],
    'feedback.screenshotDeleting': ['Deleting…', 'Eliminando…'],
    'feedback.screenshotDeleted': [
        'Screenshot permanently deleted. The feedback report was kept.',
        'Captura eliminada definitivamente. El reporte se conservó.',
    ],
    'feedback.screenshotDeleteFailed': [
        'Could not delete the screenshot. Please try again.',
        'No se pudo eliminar la captura. Inténtalo de nuevo.',
    ],
    'projectShow.verifyInstructions': [
        'Open each authorized website in a new tab. Then refresh the status to see when the widget last loaded.',
        'Abre cada sitio autorizado en una pestaña nueva. Luego actualiza el estado para ver cuándo cargó el widget por última vez.',
    ],
    'projectShow.openWebsite': ['Open website', 'Abrir sitio web'],
    'projectShow.widgetNotDetected': ['Not detected yet.', 'Todavía no se detectó.'],
    'projectShow.lastDetected': ['Last detected at', 'Última detección:'],
    'projectShow.refreshStatus': ['Refresh status', 'Actualizar estado'],
    'projectShow.refreshingStatus': ['Refreshing…', 'Actualizando…'],
    'projectShow.statusRefreshed': ['Status refreshed.', 'Estado actualizado.'],
    'projectShow.statusRefreshFailed': [
        'Could not refresh the status. Try again.',
        'No se pudo actualizar el estado. Inténtalo de nuevo.',
    ],
    'projectShow.firstFeedbackPending': ['No feedback received yet.', 'Todavía no se recibió ningún comentario.'],
    'projectShow.firstFeedbackReceived': ['First feedback received.', 'Ya se recibió el primer comentario.'],
    'projectShow.originDescription': [
        'Use an exact HTTP or HTTPS origin. Do not include a path or trailing slash. www and non-www are different origins.',
        'Usa un origen HTTP o HTTPS exacto. No incluyas una ruta ni una barra final. www y el dominio sin www son orígenes distintos.',
    ],
    'projectShow.webhooksTitle': ['Signed webhook', 'Webhook firmado'],
    'projectShow.webhooksDescription': [
        'Send signed project events to your HTTPS endpoint. Payloads omit feedback text, visitor email, and reproduction context.',
        'Envía eventos firmados del proyecto a un endpoint HTTPS. Los datos no incluyen el texto, el correo ni el contexto de reproducción.',
    ],
    'projectShow.webhookEndpoint': ['HTTPS endpoint URL', 'URL del endpoint HTTPS'],
    'projectShow.webhookEndpointPlaceholder': ['https://hooks.example.com/events', 'https://hooks.example.com/events'],
    'projectShow.webhookEndpointHelp': [
        'Use a DNS hostname with HTTPS on port 443. Do not include credentials, a query, or a fragment.',
        'Usa un nombre de host DNS con HTTPS en el puerto 443. No incluyas credenciales, parámetros ni fragmentos.',
    ],
    'projectShow.webhookSave': ['Save endpoint', 'Guardar endpoint'],
    'projectShow.webhookUpdate': ['Update endpoint', 'Actualizar endpoint'],
    'projectShow.webhookSaving': ['Saving…', 'Guardando…'],
    'projectShow.webhookActive': ['Active', 'Activo'],
    'projectShow.webhookInactive': ['Disabled', 'Desactivado'],
    'projectShow.webhookDisable': ['Disable endpoint', 'Desactivar endpoint'],
    'projectShow.webhookRotate': ['Rotate signing key', 'Rotar clave de firma'],
    'projectShow.confirmRemoveOriginTitle': ['Remove this website origin?', '¿Quitar este origen del sitio web?'],
    'projectShow.confirmRemoveOriginDescription': [
        'The feedback widget will no longer load from this origin.',
        'El widget de comentarios dejará de cargarse desde este origen.',
    ],
    'projectShow.confirmDisableWebhookTitle': [
        'Disable this webhook endpoint?',
        '¿Desactivar este endpoint de webhook?',
    ],
    'projectShow.confirmDisableWebhookDescription': [
        'No new project events will be sent to this endpoint.',
        'No se enviarán eventos nuevos a este endpoint.',
    ],
    'projectShow.confirmRotateWebhookTitle': ['Rotate this signing key?', '¿Rotar esta clave de firma?'],
    'projectShow.confirmRotateWebhookDescription': [
        'The current key will stop working. Update your receiver with the new key; it will be shown only once.',
        'La clave actual dejará de funcionar. Actualiza el receptor con la nueva clave; solo se mostrará una vez.',
    ],
    'projectShow.webhookSecretTitle': ['Save your signing key', 'Guarda tu clave de firma'],
    'projectShow.webhookSecretHelp': [
        'This key is shown once. Copy it now and store it in a secure place.',
        'Esta clave se muestra una sola vez. Cópiala ahora y guárdala en un lugar seguro.',
    ],
    'projectShow.webhookCopySecret': ['Copy key', 'Copiar clave'],
    'projectShow.webhookCopySecretSuccess': ['Signing key copied.', 'Clave de firma copiada.'],
    'projectShow.webhookCopySecretFailed': ['Could not copy the key.', 'No se pudo copiar la clave.'],
    'projectShow.webhookDeliveriesTitle': ['Recent deliveries', 'Entregas recientes'],
    'projectShow.webhookFailedTitle': ['Failed deliveries', 'Entregas fallidas'],
    'projectShow.webhookPrevious': ['Previous deliveries', 'Entregas anteriores'],
    'projectShow.webhookNext': ['Next deliveries', 'Entregas siguientes'],
    'projectShow.webhookDeliveriesEmpty': [
        'No webhook events have been sent yet.',
        'Todavía no se enviaron eventos webhook.',
    ],
    'projectShow.webhookEventSubmitted': ['Feedback submitted', 'Comentario recibido'],
    'projectShow.webhookEventStatusChanged': ['Feedback status changed', 'Estado del comentario actualizado'],
    'projectShow.webhookStatusQueued': ['Queued', 'En cola'],
    'projectShow.webhookStatusDelivered': ['Delivered', 'Entregado'],
    'projectShow.webhookStatusFailed': ['Failed', 'Fallido'],
    'projectShow.webhookAttempts': ['Attempts', 'Intentos'],
    'projectShow.webhookFailedEmpty': ['No failed deliveries.', 'No hay entregas fallidas.'],
    'projectShow.webhookFailure': [
        'The receiver did not confirm delivery. You can retry this event.',
        'El receptor no confirmó la entrega. Puedes volver a intentarlo.',
    ],
    'projectShow.webhookRetry': ['Retry delivery', 'Reintentar entrega'],
    'projectShow.webhookRetryRequiresActive': [
        'Activate the webhook endpoint before retrying.',
        'Activa el endpoint del webhook antes de reintentar.',
    ],
    'projectShow.webhookRetrying': ['Retrying…', 'Reintentando…'],
    'nav.skipToContent': ['Skip to content', 'Saltar al contenido'],
    'feedback.tableTitle': ['Feedback messages', 'Comentarios recibidos'],
    'feedback.table.date': ['Received', 'Recibido'],
    'feedback.table.message': ['Message', 'Mensaje'],
    'feedback.table.category': ['Category', 'Categoría'],
    'feedback.table.status': ['Status', 'Estado'],
    'feedback.table.project': ['Project', 'Proyecto'],
    'feedback.table.actions': ['Actions', 'Acciones'],
    'feedback.tableScrollHint': [
        'Scroll horizontally to see all columns.',
        'Desplázate horizontalmente para ver todas las columnas.',
    ],
    'tour.start': ['Guided tour', 'Visita guiada'],
    'tour.progress': ['{{current}} of {{total}}', '{{current}} de {{total}}'],
    'tour.next': ['Next', 'Siguiente'],
    'tour.previous': ['Previous', 'Anterior'],
    'tour.done': ['Finish tour', 'Terminar visita'],
    'tour.close': ['Close tour', 'Cerrar visita'],
    'tour.dashboard.title': ['Review the inbox', 'Revisa la bandeja'],
    'tour.dashboard.description': [
        'This page collects feedback from all your projects. Filters help you find messages without changing them.',
        'Esta página reúne los comentarios de todos tus proyectos. Los filtros te ayudan a encontrar mensajes sin modificarlos.',
    ],
    'tour.projects.title': ['Create or open a project', 'Crea o abre un proyecto'],
    'tour.projects.description': [
        'Create a project for each website you want to collect feedback from. Open an existing project to configure its widget.',
        'Crea un proyecto por cada sitio del que quieras recibir comentarios. Abre un proyecto existente para configurar su widget.',
    ],
    'tour.projectSetup.title': ['Set up the widget', 'Configura el widget'],
    'tour.projectSetup.description': [
        'Authorize your website’s exact origin, install the snippet, and check when the widget was last detected. This tour does not change settings.',
        'Autoriza el origen exacto de tu sitio, instala el fragmento y consulta cuándo se detectó el widget por última vez. La visita no cambia la configuración.',
    ],
    'tour.projectFeedback.title': ['Review project feedback', 'Revisa los comentarios del proyecto'],
    'tour.projectFeedback.description': [
        'Open an existing message to read its details. The tour will not change its status or add notes.',
        'Abre un comentario existente para leer sus detalles. La visita no cambia el estado ni agrega notas.',
    ],
    'tour.feedbackDetail.title': ['Review a feedback message', 'Revisa un comentario'],
    'tour.feedbackDetail.description': [
        'Read the message and review its history here. The tour will not change its status, add notes, or send a reply.',
        'Lee el mensaje y revisa su historial aquí. La visita no cambia su estado, agrega notas ni envía respuestas.',
    ],
} as const;

const en = {
    'language.label': 'Language',
    'theme.label': 'Theme',
    'theme.toggle': 'Toggle theme',
    'theme.light': 'Light',
    'theme.dark': 'Dark',
    'theme.system': 'System',
    'welcome.title': 'Feedback, made useful.',
    'welcome.description': 'Collect clear website feedback and keep every project organized.',
    'welcome.instructions':
        'Create a project, allow the website origins you trust, and add the feedback loader to your site.',
    'welcome.signIn': 'Owner sign in',
    'auth.ownerSignIn': 'Owner sign in',
    'auth.email': 'Email',
    'auth.password': 'Password',
    'auth.signIn': 'Sign in',
    'auth.signingIn': 'Signing in…',
    'nav.main': 'Primary',
    'nav.inbox': 'Inbox',
    'nav.projects': 'Projects',
    'nav.signOut': 'Sign out',
    'dashboard.greeting': 'Welcome,',
    'dashboard.description': 'Review and organize messages from all your projects.',
    'dashboard.messages': 'Messages',
    'dashboard.filterStatus': 'Filter feedback by status',
    'dashboard.filterCategory': 'Filter feedback by category',
    'dashboard.searchLabel': 'Search feedback messages and emails',
    'dashboard.searchPlaceholder': 'Search messages or email addresses',
    'dashboard.search': 'Search',
    'status.all': 'All',
    'status.new': 'New',
    'status.inProgress': 'In progress',
    'status.resolved': 'Resolved',
    'feedback.emptyTitle': 'No feedback yet',
    'feedback.emptyDescription': 'New messages from your website will appear here.',
    'feedback.anonymous': 'Anonymous visitor',
    'feedback.project': 'Project',
    'feedback.statusFor': 'Status for feedback',
    'feedback.openTriage': 'Open triage',
    'feedback.pagination': 'Feedback pages',
    'feedback.page': 'Page',
    'feedback.of': 'of',
    'feedback.previousPage': 'Previous',
    'feedback.nextPage': 'Next',
    'feedback.triageTitle': 'Feedback triage',
    'feedback.privateDetails': 'Private report details',
    'feedback.backToProject': 'Back to project inbox',
    'feedback.addPrivateNote': 'Add a private note',
    'feedback.noteLabel': 'Private note',
    'feedback.saveNote': 'Add note',
    'feedback.issueLink': 'Link an existing issue',
    'feedback.issueUrlLabel': 'GitHub or Linear issue URL',
    'feedback.saveIssueLink': 'Save issue link',
    'feedback.timeline': 'Triage timeline',
    'feedback.statusChanged': 'Status changed',
    'feedback.privateNote': 'Private note',
    'feedback.timelineEmpty': 'No notes or status changes yet.',
    'category.all': 'All categories',
    'category.uncategorized': 'Uncategorized',
    'category.bug': 'Bug',
    'category.feature': 'Feature request',
    'category.question': 'Question',
    'category.praise': 'Praise',
    'projects.title': 'Projects',
    'projects.description': 'Create a project for each website that will collect feedback.',
    'projects.createTitle': 'Create a project',
    'projects.nameLabel': 'Project name',
    'projects.namePlaceholder': 'e.g. Product website',
    'projects.creating': 'Creating…',
    'projects.createAction': 'Create project',
    'projects.emptyTitle': 'No projects yet',
    'projects.emptyDescription': 'Create a project to configure its website origins and install the feedback widget.',
    'projects.createFirst': 'Create your first project',
    'projects.manageDescription': 'Manage website origins, the embed snippet, and project feedback.',
    'projects.open': 'Open project',
    'projectShow.description': 'Configure origins, install the widget, and review this project’s feedback.',
    'projectShow.back': 'Back to projects',
    'projectShow.embedTitle': 'Embed the feedback widget',
    'projectShow.embedDescription':
        'This snippet includes the public project identifier only. It is not a secret or an origin credential.',
    'projectShow.copySnippet': 'Copy snippet',
    'projectShow.snippetCopied': 'Snippet copied.',
    'projectShow.clipboardUnavailable': 'Clipboard access is unavailable in this browser.',
    'projectShow.allowedOrigins': 'Allowed website origins',
    'projectShow.adding': 'Adding…',
    'projectShow.addOrigin': 'Add origin',
    'projectShow.allowedOrigin': 'Allowed origin',
    'projectShow.originExactMatch': 'Exact browser origin match',
    'projectShow.removeOrigin': 'Remove origin',
    'projectShow.noOrigins': 'No origins are allowed yet. The widget cannot be framed until one is added.',
    'projectShow.feedback': 'Project feedback',
    'appearance.title': 'Widget appearance',
    'appearance.description':
        'Customize the button and feedback panel. Existing snippets use saved settings automatically.',
    'appearance.buttonSection': 'Floating button',
    'appearance.panelSection': 'Feedback panel',
    'appearance.labelEnglish': 'Button label (English)',
    'appearance.labelSpanish': 'Button label (Spanish)',
    'appearance.buttonBackground': 'Button background color',
    'appearance.buttonText': 'Button text color',
    'appearance.buttonRadius': 'Button corner radius',
    'appearance.radiusSquare': 'Square (0 px)',
    'appearance.radius8': 'Rounded (8 px)',
    'appearance.radius16': 'Rounded (16 px)',
    'appearance.radius24': 'Rounded (24 px)',
    'appearance.radiusPill': 'Pill',
    'appearance.buttonPosition': 'Button position',
    'appearance.positionBottomRight': 'Bottom right',
    'appearance.positionBottomLeft': 'Bottom left',
    'appearance.positionTopRight': 'Top right',
    'appearance.positionTopLeft': 'Top left',
    'appearance.panelBackground': 'Panel background color',
    'appearance.panelText': 'Panel text color',
    'appearance.panelAccent': 'Panel accent color',
    'appearance.panelWidth': 'Panel width (px)',
    'appearance.panelWidthDescription': 'Choose a width from 320 to 520 px. The default is 380 px.',
    'appearance.preview': 'Live preview',
    'appearance.previewDescription': 'The preview updates as you change the settings.',
    'appearance.save': 'Save appearance',
    'appearance.saving': 'Saving…',
    'appearance.saved': 'Appearance saved.',
    'error.email': 'Check the email address and try again.',
    'error.password': 'Check the password and try again.',
    'error.projectName': 'Enter a project name with no more than 120 characters.',
    'error.origin': 'Enter an exact HTTP or HTTPS origin without a path.',
    'error.webhookEndpoint':
        'Enter an HTTPS endpoint on port 443 that uses a DNS hostname and has no credentials, query, or fragment.',
    'error.appearanceLabel': 'Use a button label of no more than 40 characters.',
    'error.appearanceColor': 'Choose a six-digit hexadecimal color (#RRGGBB).',
    'error.appearanceRadius': 'Choose one of the supported corner radii.',
    'error.appearancePosition': 'Choose one of the four supported button positions.',
    'error.appearanceWidth': 'Choose a panel width between 320 and 520 pixels.',
    'error.feedbackMessage': 'Enter a message with no more than 2,000 characters.',
    'error.feedbackEmail': 'Check the email address and try again.',
    'error.feedbackCategory': 'Choose a valid feedback category.',
    'widget.title': 'Share feedback',
    'widget.close': 'Close feedback',
    'widget.description': 'Tell us what would make your experience better.',
    'widget.openAllowed': 'Open this widget from an allowed website to send feedback.',
    'widget.categoryLabel': 'Category',
    'widget.categoryPlaceholder': 'Choose a category',
    'widget.messageLabel': 'Message',
    'widget.messagePlaceholder': 'What should we know?',
    'widget.emailLabel': 'Email (optional)',
    'widget.emailPlaceholder': 'you@example.com',
    'widget.replyConsent': 'I would like a reply by email.',
    'widget.replyConsentDescription': 'To request a reply, enter your email. You can submit feedback without it.',
    'widget.contextInclude': 'Include reproduction context',
    'widget.contextDescription':
        'We read this only when you opt in. We show a safe page path, configured app version, and approximate viewport. We never collect cookies, browser storage, console output, or page contents.',
    'widget.contextLoading': 'Loading context preview…',
    'widget.contextUnavailable': 'Context is unavailable. Turn this option off to submit without it.',
    'widget.contextPreview': 'Context preview',
    'widget.contextPagePath': reproductionContextLabels.pagePath[0],
    'widget.contextPathOmitted': reproductionContextLabels.pathOmitted[0],
    'widget.contextAppVersion': reproductionContextLabels.appVersion[0],
    'widget.contextViewport': reproductionContextLabels.viewport[0],
    'widget.screenshotLabel': 'Screenshot (optional)',
    'widget.screenshotDescription': 'Attach or paste one PNG, JPEG, or WebP image up to 5 MiB.',
    'widget.screenshotChoose': 'Choose image',
    'widget.screenshotPasteHint': 'You can also paste an image from your clipboard while Bug is selected.',
    'widget.screenshotPreviewAlt': 'Selected screenshot preview',
    'widget.screenshotRemove': 'Remove',
    'widget.screenshotInvalidType': 'Choose a PNG, JPEG, or WebP image.',
    'widget.screenshotTooLarge': 'Screenshot must be 5 MiB or smaller.',
    'widget.screenshotServerInvalid': 'Upload a valid PNG, JPEG, or WebP screenshot up to 5 MiB.',
    'widget.replyEmailRequired': 'Enter your email address to request a reply.',
    'widget.submitFailed': 'Submission failed',
    'widget.sending': 'Sending…',
    'widget.send': 'Send feedback',
    'widget.messageRequired': 'Enter a message.',
    'widget.messageTooLong': 'Message must be 2,000 characters or fewer.',
    'widget.emailTooLong': 'Email must be 254 characters or fewer.',
    'widget.characters': 'characters',
    'widget.requestFailed': 'The message could not be submitted. Please try again.',
    'widget.rateLimited': 'You have reached the limit of 5 submissions per minute. Wait a minute and try again.',
    'widget.originNotAllowed':
        'This website is not authorized to send feedback here. Contact the site owner if this keeps happening.',
    'widget.reproductionContextFailed':
        'The attached reproduction context could not be accepted. Turn off reproduction context and try again.',
    'widget.serviceUnavailable':
        'The feedback service is temporarily unavailable. Your message is still here. Try again in a moment.',
    'widget.networkError': 'Could not reach the feedback service. Check your connection and try again.',
    'widget.verificationFailed': 'Verification could not be completed. Your message is still here. Try again.',
    'widget.timedOut': 'The submission timed out. Please try again.',
    'widget.success': 'Feedback received.',
    'widget.confirmationDescription': 'Thank you for sharing your feedback. The team will review your message.',
    'widget.sendAnother': 'Send another message',
    'widget.closePanel': 'Close',
} as const;

export type TranslationKey =
    | keyof typeof en
    | keyof typeof pairedMessages
    | InvitationTranslationKey
    | BetaWaitlistTranslationKey;
type CatalogKey = keyof typeof en;

const es: Record<CatalogKey, string> = {
    'language.label': 'Idioma',
    'theme.label': 'Tema',
    'theme.toggle': 'Cambiar tema',
    'theme.light': 'Claro',
    'theme.dark': 'Oscuro',
    'theme.system': 'Sistema',
    'welcome.title': 'Comentarios útiles, sin complicaciones.',
    'welcome.description': 'Recopila comentarios claros sobre tu sitio y mantén cada proyecto organizado.',
    'welcome.instructions':
        'Crea un proyecto, autoriza los orígenes web que consideres confiables y agrega el cargador de comentarios a tu sitio.',
    'welcome.signIn': 'Acceso del propietario',
    'auth.ownerSignIn': 'Acceso del propietario',
    'auth.email': 'Correo electrónico',
    'auth.password': 'Contraseña',
    'auth.signIn': 'Iniciar sesión',
    'auth.signingIn': 'Iniciando sesión…',
    'nav.main': 'Secciones principales',
    'nav.inbox': 'Bandeja de entrada',
    'nav.projects': 'Proyectos',
    'nav.signOut': 'Cerrar sesión',
    'dashboard.greeting': 'Te damos la bienvenida,',
    'dashboard.description': 'Revisa y organiza los mensajes de todos tus proyectos.',
    'dashboard.messages': 'Mensajes',
    'dashboard.filterStatus': 'Filtrar comentarios por estado',
    'dashboard.filterCategory': 'Filtrar comentarios por categoría',
    'dashboard.searchLabel': 'Buscar comentarios y correos electrónicos',
    'dashboard.searchPlaceholder': 'Buscar mensajes o correos electrónicos',
    'dashboard.search': 'Buscar',
    'status.all': 'Todos',
    'status.new': 'Nuevo',
    'status.inProgress': 'En curso',
    'status.resolved': 'Resuelto',
    'feedback.emptyTitle': 'Todavía no hay comentarios',
    'feedback.emptyDescription': 'Aquí aparecerán los mensajes nuevos de tu sitio web.',
    'feedback.anonymous': 'Visitante anónimo',
    'feedback.project': 'Proyecto',
    'feedback.statusFor': 'Estado del comentario',
    'feedback.openTriage': 'Abrir triage',
    'feedback.pagination': 'Páginas de comentarios',
    'feedback.page': 'Página',
    'feedback.of': 'de',
    'feedback.previousPage': 'Anterior',
    'feedback.nextPage': 'Siguiente',
    'feedback.triageTitle': 'Triage de comentarios',
    'feedback.privateDetails': 'Detalles privados del comentario',
    'feedback.backToProject': 'Volver a la bandeja del proyecto',
    'feedback.addPrivateNote': 'Agregar una nota privada',
    'feedback.noteLabel': 'Nota privada',
    'feedback.saveNote': 'Agregar nota',
    'feedback.issueLink': 'Enlazar un issue existente',
    'feedback.issueUrlLabel': 'URL del issue de GitHub o Linear',
    'feedback.saveIssueLink': 'Guardar enlace del issue',
    'feedback.timeline': 'Historial de triage',
    'feedback.statusChanged': 'Estado actualizado',
    'feedback.privateNote': 'Nota privada',
    'feedback.timelineEmpty': 'Todavía no hay notas ni cambios de estado.',
    'category.all': 'Todas las categorías',
    'category.uncategorized': 'Sin categoría',
    'category.bug': 'Error',
    'category.feature': 'Idea o mejora',
    'category.question': 'Pregunta',
    'category.praise': 'Elogio',
    'projects.title': 'Proyectos',
    'projects.description': 'Crea un proyecto para cada sitio web que recopile comentarios.',
    'projects.createTitle': 'Crear un proyecto',
    'projects.nameLabel': 'Nombre del proyecto',
    'projects.namePlaceholder': 'p. ej., Sitio web del producto',
    'projects.creating': 'Creando…',
    'projects.createAction': 'Crear proyecto',
    'projects.emptyTitle': 'Todavía no hay proyectos',
    'projects.emptyDescription':
        'Crea un proyecto para configurar sus orígenes web e instalar el widget de comentarios.',
    'projects.createFirst': 'Crea tu primer proyecto',
    'projects.manageDescription':
        'Administra los orígenes web, el fragmento de inserción y los comentarios del proyecto.',
    'projects.open': 'Abrir proyecto',
    'projectShow.description': 'Configura los orígenes, instala el widget y revisa los comentarios de este proyecto.',
    'projectShow.back': 'Volver a los proyectos',
    'projectShow.embedTitle': 'Insertar el widget de comentarios',
    'projectShow.embedDescription':
        'Este fragmento solo incluye el identificador público del proyecto. No es un secreto ni una credencial de origen.',
    'projectShow.copySnippet': 'Copiar fragmento',
    'projectShow.snippetCopied': 'Fragmento copiado.',
    'projectShow.clipboardUnavailable': 'El navegador no permite acceder al portapapeles.',
    'projectShow.allowedOrigins': 'Orígenes web autorizados',
    'projectShow.adding': 'Agregando…',
    'projectShow.addOrigin': 'Agregar origen',
    'projectShow.allowedOrigin': 'Origen autorizado',
    'projectShow.originExactMatch': 'Coincidencia exacta del origen del navegador',
    'projectShow.removeOrigin': 'Quitar origen',
    'projectShow.noOrigins': 'Todavía no hay orígenes autorizados. No se puede insertar el widget hasta agregar uno.',
    'projectShow.feedback': 'Comentarios del proyecto',
    'appearance.title': 'Apariencia del widget',
    'appearance.description':
        'Personaliza el botón y el panel de comentarios. Los fragmentos instalados aplicarán los ajustes guardados automáticamente.',
    'appearance.buttonSection': 'Botón flotante',
    'appearance.panelSection': 'Panel de comentarios',
    'appearance.labelEnglish': 'Texto del botón (inglés)',
    'appearance.labelSpanish': 'Texto del botón (español)',
    'appearance.buttonBackground': 'Color de fondo del botón',
    'appearance.buttonText': 'Color del texto del botón',
    'appearance.buttonRadius': 'Radio de las esquinas del botón',
    'appearance.radiusSquare': 'Cuadrado (0 px)',
    'appearance.radius8': 'Redondeado (8 px)',
    'appearance.radius16': 'Redondeado (16 px)',
    'appearance.radius24': 'Redondeado (24 px)',
    'appearance.radiusPill': 'Píldora',
    'appearance.buttonPosition': 'Posición del botón',
    'appearance.positionBottomRight': 'Abajo a la derecha',
    'appearance.positionBottomLeft': 'Abajo a la izquierda',
    'appearance.positionTopRight': 'Arriba a la derecha',
    'appearance.positionTopLeft': 'Arriba a la izquierda',
    'appearance.panelBackground': 'Color de fondo del panel',
    'appearance.panelText': 'Color del texto del panel',
    'appearance.panelAccent': 'Color de acento del panel',
    'appearance.panelWidth': 'Ancho del panel (px)',
    'appearance.panelWidthDescription': 'Elige un ancho entre 320 y 520 px. El valor inicial es 380 px.',
    'appearance.preview': 'Vista previa en vivo',
    'appearance.previewDescription': 'La vista previa se actualiza al cambiar los ajustes.',
    'appearance.save': 'Guardar apariencia',
    'appearance.saving': 'Guardando…',
    'appearance.saved': 'Se guardó la apariencia.',
    'error.email': 'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    'error.password': 'Revisa la contraseña e inténtalo de nuevo.',
    'error.projectName': 'Escribe un nombre de proyecto de 120 caracteres o menos.',
    'error.origin': 'Escribe un origen HTTP o HTTPS exacto, sin una ruta.',
    'error.webhookEndpoint':
        'Escribe un endpoint HTTPS en el puerto 443 que use un nombre de host DNS y no tenga credenciales, parámetros ni fragmentos.',
    'error.appearanceLabel': 'Usa un texto de botón de 40 caracteres o menos.',
    'error.appearanceColor': 'Elige un color hexadecimal de seis dígitos (#RRGGBB).',
    'error.appearanceRadius': 'Elige uno de los radios de esquina disponibles.',
    'error.appearancePosition': 'Elige una de las cuatro posiciones disponibles para el botón.',
    'error.appearanceWidth': 'Elige un ancho de panel entre 320 y 520 píxeles.',
    'error.feedbackMessage': 'Escribe un mensaje de 2.000 caracteres o menos.',
    'error.feedbackEmail': 'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    'error.feedbackCategory': 'Elige una categoría de comentarios válida.',
    'widget.title': 'Compartir comentarios',
    'widget.close': 'Cerrar comentarios',
    'widget.description': 'Cuéntanos qué mejoraría tu experiencia.',
    'widget.openAllowed': 'Abre este widget desde un sitio web autorizado para enviar comentarios.',
    'widget.categoryLabel': 'Categoría',
    'widget.categoryPlaceholder': 'Elige una categoría',
    'widget.messageLabel': 'Mensaje',
    'widget.messagePlaceholder': '¿Qué deberíamos saber?',
    'widget.emailLabel': 'Correo electrónico (opcional)',
    'widget.emailPlaceholder': 'tu@ejemplo.com',
    'widget.replyConsent': 'Quiero recibir una respuesta por correo electrónico.',
    'widget.replyConsentDescription':
        'Para solicitar una respuesta, escribe tu correo. Puedes enviar comentarios sin ese dato.',
    'widget.contextInclude': 'Incluir contexto de reproducción',
    'widget.contextDescription':
        'Solo lo leemos si eliges incluirlo. Mostramos una ruta segura, la versión configurada y el tamaño aproximado de la ventana. Nunca recopilamos cookies, almacenamiento del navegador, consola ni contenido de la página.',
    'widget.contextLoading': 'Cargando vista previa del contexto…',
    'widget.contextUnavailable': 'El contexto no está disponible. Desactiva esta opción para enviar el reporte sin él.',
    'widget.contextPreview': 'Vista previa del contexto',
    'widget.contextPagePath': reproductionContextLabels.pagePath[1],
    'widget.contextPathOmitted': reproductionContextLabels.pathOmitted[1],
    'widget.contextAppVersion': reproductionContextLabels.appVersion[1],
    'widget.contextViewport': reproductionContextLabels.viewport[1],
    'widget.screenshotLabel': 'Captura de pantalla (opcional)',
    'widget.screenshotDescription': 'Adjunta o pega una imagen PNG, JPEG o WebP de hasta 5 MiB.',
    'widget.screenshotChoose': 'Elegir imagen',
    'widget.screenshotPasteHint':
        'También puedes pegar una imagen desde el portapapeles mientras Error está seleccionado.',
    'widget.screenshotPreviewAlt': 'Vista previa de la captura seleccionada',
    'widget.screenshotRemove': 'Quitar',
    'widget.screenshotInvalidType': 'Elige una imagen PNG, JPEG o WebP.',
    'widget.screenshotTooLarge': 'La captura debe pesar 5 MiB o menos.',
    'widget.screenshotServerInvalid': 'Sube una captura válida en PNG, JPEG o WebP de hasta 5 MiB.',
    'widget.replyEmailRequired': 'Escribe tu correo electrónico para solicitar una respuesta.',
    'widget.submitFailed': 'No se pudo enviar',
    'widget.verificationFailed': 'No se pudo completar la verificación. Tu mensaje sigue aquí. Inténtalo de nuevo.',
    'widget.sending': 'Enviando…',
    'widget.send': 'Enviar comentario',
    'widget.messageRequired': 'Escribe un mensaje.',
    'widget.messageTooLong': 'El mensaje no puede superar los 2.000 caracteres.',
    'widget.emailTooLong': 'El correo electrónico no puede superar los 254 caracteres.',
    'widget.characters': 'caracteres',
    'widget.requestFailed': 'No se pudo enviar el mensaje. Inténtalo de nuevo.',
    'widget.rateLimited': 'Alcanzaste el límite de 5 envíos por minuto. Espera un minuto e inténtalo de nuevo.',
    'widget.originNotAllowed':
        'Este sitio web no está autorizado para enviar comentarios aquí. Contacta al propietario del sitio si el problema continúa.',
    'widget.reproductionContextFailed':
        'No se pudo aceptar el contexto de reproducción adjunto. Desactiva el contexto de reproducción e inténtalo de nuevo.',
    'widget.serviceUnavailable':
        'El servicio de comentarios no está disponible temporalmente. Tu mensaje sigue aquí. Inténtalo de nuevo en un momento.',
    'widget.networkError':
        'No se pudo conectar con el servicio de comentarios. Revisa tu conexión e inténtalo de nuevo.',
    'widget.timedOut': 'Se agotó el tiempo de envío. Inténtalo de nuevo.',
    'widget.success': 'Recibimos tus comentarios.',
    'widget.confirmationDescription': 'Gracias por compartir tus comentarios. El equipo revisará tu mensaje.',
    'widget.sendAnother': 'Enviar otro mensaje',
    'widget.closePanel': 'Cerrar',
};

const catalogs: Record<Locale, Record<CatalogKey, string>> = { en, es };

export type FieldError =
    | 'email'
    | 'password'
    | 'projectName'
    | 'origin'
    | 'webhookEndpoint'
    | 'appearanceLabel'
    | 'appearanceColor'
    | 'appearanceRadius'
    | 'appearancePosition'
    | 'appearanceWidth'
    | 'feedbackMessage'
    | 'feedbackEmail'
    | 'feedbackCategory';

const fieldErrorKeys: Record<FieldError, TranslationKey> = {
    email: 'error.email',
    password: 'error.password',
    projectName: 'error.projectName',
    origin: 'error.origin',
    webhookEndpoint: 'error.webhookEndpoint',
    appearanceLabel: 'error.appearanceLabel',
    appearanceColor: 'error.appearanceColor',
    appearanceRadius: 'error.appearanceRadius',
    appearancePosition: 'error.appearancePosition',
    appearanceWidth: 'error.appearanceWidth',
    feedbackMessage: 'error.feedbackMessage',
    feedbackEmail: 'error.feedbackEmail',
    feedbackCategory: 'error.feedbackCategory',
};

const dateTimeOptions: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    second: '2-digit',
};

export const currentLocale = ref<Locale>('en');

export function normalizeLocale(value: string | null | undefined): Locale {
    const language = value?.toLowerCase().split(/[-_]/, 1)[0];
    return language === 'es' ? 'es' : 'en';
}

function browserLanguages(): readonly string[] {
    if (typeof navigator === 'undefined') {
        return [];
    }

    return [...(navigator.languages ?? []), navigator.language];
}

export function readSavedLocale(
    storage?: Pick<Storage, 'getItem'>,
    preferredLanguages: readonly string[] = browserLanguages(),
): Locale {
    let savedLocale: string | null = null;

    try {
        savedLocale = (storage ?? window.localStorage).getItem('feedback.locale');
    } catch {
        // Use the browser language when storage is unavailable.
    }

    if (savedLocale === 'es' || savedLocale === 'en') {
        return savedLocale;
    }

    for (const preferredLanguage of preferredLanguages) {
        const language = preferredLanguage.toLowerCase().split(/[-_]/, 1)[0];

        if (language === 'es' || language === 'en') {
            return language;
        }
    }

    return 'en';
}

export function initializeLocale(
    storage?: LocaleStorage,
    preferredLanguages: readonly string[] = browserLanguages(),
): Locale {
    const locale = readSavedLocale(storage, preferredLanguages);
    setLocale(locale, true, storage);
    return locale;
}

export function setLocale(next: Locale, persist = true, storage?: LocaleStorage): void {
    currentLocale.value = next;

    if (typeof document !== 'undefined') {
        document.documentElement.lang = next;
    }

    if (!persist) {
        return;
    }

    try {
        (storage ?? window.localStorage).setItem('feedback.locale', next);
    } catch {
        // Keep the selected locale for this page when storage is unavailable.
    }
}

export function translate(key: TranslationKey, locale: Locale): string {
    if (key.startsWith('invitations.')) {
        const name = key.slice('invitations.'.length) as keyof typeof invitationMessages;
        return invitationMessages[name][locale];
    }
    if (key.startsWith('waitlist.')) {
        const name = key.slice('waitlist.'.length) as keyof typeof betaWaitlistMessages;
        return betaWaitlistMessages[name][locale];
    }
    if (key in pairedMessages) {
        const messages = pairedMessages[key as keyof typeof pairedMessages];
        return messages[locale === 'en' ? 0 : 1];
    }

    return catalogs[locale][key as CatalogKey];
}

export function t(key: TranslationKey): string {
    return translate(key, currentLocale.value);
}

export function translateFieldError(field: FieldError, locale = currentLocale.value): string {
    return translate(fieldErrorKeys[field], locale);
}

export function formatDate(value: string, locale = currentLocale.value): string {
    return new Intl.DateTimeFormat(locale, dateTimeOptions).format(new Date(value));
}
