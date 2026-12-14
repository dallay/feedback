import { getCollection } from "astro:content";

export type ChangelogLocale = "en" | "es";

export function changelogPath(locale: ChangelogLocale): string {
  return locale === "es" ? "/es/changelog/" : "/changelog/";
}

export function changelogFeedPath(locale: ChangelogLocale): string {
  return locale === "es" ? "/es/changelog.json" : "/changelog.json";
}

export function releaseFragment(entryId: string): string {
  return `release-${entryId}`;
}

export function releaseHeadingId(entryId: string): string {
  return `title-${entryId}`;
}

export async function publishedChangelog(locale: ChangelogLocale) {
  const entries = await getCollection("changelog");
  const groups = new Map<string, Set<ChangelogLocale>>();
  for (const { data } of entries) {
    const locales = groups.get(data.entryId) ?? new Set<ChangelogLocale>();
    if (locales.has(data.locale))
      throw new Error(
        `Duplicate changelog entry: ${data.entryId}/${data.locale}`,
      );
    const match = entries.find(
      (entry) =>
        entry.data.entryId === data.entryId &&
        entry.data.locale !== data.locale,
    );
    if (
      !match ||
      match.data.date !== data.date ||
      match.data.version !== data.version ||
      match.data.category !== data.category
    ) {
      throw new Error(
        `Unmatched changelog translation: ${data.entryId}/${data.locale}`,
      );
    }
    locales.add(data.locale);
    groups.set(data.entryId, locales);
  }
  return entries
    .filter(({ data }) => data.locale === locale)
    .sort(
      (a, b) =>
        b.data.date.localeCompare(a.data.date) ||
        b.data.version.localeCompare(a.data.version, "en", { numeric: true }) ||
        a.data.entryId.localeCompare(b.data.entryId),
    );
}

export async function changelogFeed(
  locale: ChangelogLocale,
  site: URL,
): Promise<Response> {
  const entries = (await publishedChangelog(locale)).map(({ data }) => ({
    id: releaseFragment(data.entryId),
    version: data.version,
    date: data.date,
    title: data.title,
    summary: data.summary,
    category: data.category,
    url: new URL(
      `${changelogPath(locale)}#${releaseFragment(data.entryId)}`,
      site,
    ).href,
  }));
  return Response.json({ schemaVersion: 1, locale, entries });
}
