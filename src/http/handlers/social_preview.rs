/// The bundled card includes the hosted app's address in the artwork.
/// A self-hosted instance must not advertise that address as its own.
pub(super) fn origin() -> Option<&'static str> {
    const HOSTED: &str = "https://margindrop.profiletailors.com";
    (laravel::config().app.url.trim_end_matches('/') == HOSTED).then_some(HOSTED)
}
