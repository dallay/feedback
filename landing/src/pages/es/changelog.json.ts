import type { APIRoute } from "astro";
import { changelogFeed } from "../../lib/changelog";

export const GET: APIRoute = ({ site }) => {
  if (!site) throw new Error("Missing changelog site URL.");
  return changelogFeed("es", site);
};
