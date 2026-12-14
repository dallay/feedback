# Social previews

| Shared URL | Card |
| --- | --- |
| `https://feedback.profiletailors.com/` | Public product page with a fictional feedback example |
| `https://margindrop.profiletailors.com/` or `/login` | Generic sign-in card with no workspace data |

Both sites emit the Open Graph and large-image social card metadata in the initial HTML.
The assets are 1200×630 PNGs, not loaded by regular page rendering. The landing uses
the canonical Astro site; the app only advertises the hosted artwork when its trusted
`APP_URL` matches the address printed on the image. Self-hosted instances do not
advertise the official hosted link. The app sets `noindex, nofollow`, which is not an
access control; login and existing workspace authorization still guard private pages.
Invitation, widget and signed-in page responses don't supply social image metadata.

When changing the artwork, increment the filename suffix so social crawlers can fetch
the new image instead of reusing cached bytes. Update the HTML sources, corresponding
tests, and the Pages or container smoke check together. Keep the two deploys separate:
the landing ships with Cloudflare Pages; the app card ships with the next promoted
container release. The repository profile image is configured independently on GitHub.
