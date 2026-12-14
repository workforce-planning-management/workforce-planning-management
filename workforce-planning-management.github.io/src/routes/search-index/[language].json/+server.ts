import { error, json } from "@sveltejs/kit";
import type { EntryGenerator, RequestHandler } from "./$types";
import { searchPacks } from "#lib/server/content.js";

// Files, not pages: /search/ fetches them, and only when someone searches, the reader's own language first
// (WPM-T728). No page links to them, so `entries` names each one for the prerender.
export const prerender = true;
export const trailingSlash = "never";

export const entries: EntryGenerator = () => Object.keys(searchPacks()).map((language) => ({ language }));

export const GET: RequestHandler = ({ params }) => {
  const pack = searchPacks()[params.language];
  if (!pack) error(404, "no such search index");
  return json(pack);
};
