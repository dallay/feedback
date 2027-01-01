export const trackerMessages = {
    tab: { en: 'Issue trackers', es: 'Rastreadores' },
    settingsTitle: { en: 'Default issue trackers', es: 'Rastreadores de incidencias predeterminados' },
    settingsDescription: {
        en: 'Configure default GitHub and Linear targets so triage owners can launch prefilled issues in one click. Margindrop stores no tracker tokens or API keys.',
        es: 'Configura destinos predeterminados de GitHub y Linear para abrir incidencias prellenadas en un clic. Margindrop no guarda tokens ni claves API.',
    },
    githubLabel: { en: 'GitHub repository', es: 'Repositorio de GitHub' },
    githubPlaceholder: { en: 'acme/web-app', es: 'acme/web-app' },
    githubHelp: {
        en: 'Use owner/repo format without https://github.com/. Leave blank to disable GitHub launch links.',
        es: 'Usa el formato propietario/repositorio sin https://github.com/. Déjalo vacío para desactivar los enlaces de GitHub.',
    },
    linearWorkspaceLabel: { en: 'Linear workspace slug', es: 'Slug del espacio de trabajo en Linear' },
    linearWorkspacePlaceholder: { en: 'acme', es: 'acme' },
    linearWorkspaceHelp: {
        en: 'The workspace segment from https://linear.app/<workspace>. Leave blank to disable Linear launch links.',
        es: 'El segmento del espacio de trabajo en https://linear.app/<espacio>. Déjalo vacío para desactivar los enlaces de Linear.',
    },
    linearTeamLabel: { en: 'Linear team key (optional)', es: 'Clave de equipo en Linear (opcional)' },
    linearTeamPlaceholder: { en: 'ENG', es: 'ENG' },
    linearTeamHelp: {
        en: 'Optional team key such as ENG to open https://linear.app/<workspace>/team/<key>/new.',
        es: 'Clave de equipo opcional como ENG para abrir https://linear.app/<espacio>/team/<clave>/new.',
    },
    save: { en: 'Save tracker defaults', es: 'Guardar rastreadores' },
    saving: { en: 'Saving…', es: 'Guardando…' },
    saved: { en: 'Tracker defaults saved.', es: 'Rastreadores predeterminados guardados.' },
    cardTitle: { en: 'Tracker issue', es: 'Incidencia en rastreador' },
    primaryBadge: { en: 'Primary', es: 'Principal' },
    createGithub: { en: 'Create in GitHub', es: 'Crear en GitHub' },
    createLinear: { en: 'Create in Linear', es: 'Crear en Linear' },
    copySummary: { en: 'Copy issue summary', es: 'Copiar resumen de la incidencia' },
    copiedSummary: { en: 'Copied to clipboard', es: 'Copiado al portapapeles' },
    copyFailed: {
        en: 'Clipboard access is unavailable in this browser.',
        es: 'El navegador no permite acceder al portapapeles.',
    },
    privacyNote: {
        en: 'Opens prefilled form in a new tab. Visitor email excluded.',
        es: 'Abre el formulario prellenado en una pestaña nueva. Se excluye el correo del visitante.',
    },
    truncatedNote: {
        en: 'Long report text was truncated in the launch URL. Use Copy issue summary for the complete markdown.',
        es: 'El texto largo se truncó en la URL de apertura. Usa Copiar resumen de la incidencia para obtener el markdown completo.',
    },
    notConfigured: {
        en: 'No default GitHub repository or Linear workspace is configured for this project yet.',
        es: 'Todavía no hay un repositorio de GitHub ni un espacio de Linear configurado para este proyecto.',
    },
    configureLink: { en: 'Configure tracker defaults', es: 'Configurar rastreadores' },
    askOwner: {
        en: 'Ask a workspace owner to configure default issue trackers in project settings.',
        es: 'Pide a un propietario del espacio de trabajo que configure los rastreadores en ajustes del proyecto.',
    },
    pasteLabel: { en: 'Paste created issue URL', es: 'Pega la URL de la incidencia creada' },
    pastePrompt: {
        en: 'After creating the issue in the new tab, paste its URL here to link it to this report.',
        es: 'Después de crear la incidencia en la nueva pestaña, pega su URL aquí para vincularla a este reporte.',
    },
    urlPlaceholder: {
        en: 'https://github.com/owner/repo/issues/...',
        es: 'https://github.com/owner/repo/issues/...',
    },
    errorGithubRepository: {
        en: 'Enter a GitHub repository in owner/repo format without a URL, credentials, or query string.',
        es: 'Escribe un repositorio de GitHub con el formato propietario/repositorio sin URL, credenciales ni parámetros.',
    },
    errorLinearWorkspace: {
        en: 'Enter a Linear workspace slug using only letters, numbers, hyphens, underscores, or dots.',
        es: 'Escribe un slug de espacio de Linear usando solo letras, números, guiones, guiones bajos o puntos.',
    },
    errorLinearWorkspaceRequired: {
        en: 'Enter a Linear workspace slug when specifying a team key.',
        es: 'Escribe un slug de espacio de Linear al indicar una clave de equipo.',
    },
    errorLinearTeamKey: {
        en: 'Enter a Linear team key using only letters, numbers, hyphens, underscores, or dots.',
        es: 'Escribe una clave de equipo de Linear usando solo letras, números, guiones, guiones bajos o puntos.',
    },
} as const;

export type TrackerTranslationKey = `trackers.${keyof typeof trackerMessages}`;
