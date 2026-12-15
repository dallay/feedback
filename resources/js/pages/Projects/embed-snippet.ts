export function projectEmbedSnippet(origin: string, projectId: number): string {
    return '<script src="' + origin + '/feedback-loader.js" data-project-id="' + projectId + '" async></script>';
}
