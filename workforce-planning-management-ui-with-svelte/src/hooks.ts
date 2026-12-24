import type { Reroute } from "@sveltejs/kit/hooks";
import { browser } from "$app/env";
import { i18n, loadLocale } from "#lib/i18n.svelte.js";
import { splitLocale } from "#lib/locales.js";

// Locale content routes: `/en-001/workers`, `/cy-001/workers` resolve to the
// one route tree under `/workers`. A bare language (`/en/…`) is not a locale
// prefix and is not forwarded.
// Only route resolution is rewritten — `url` still carries the prefix,
// which is how the root layout learns the locale.
//
// The browser waits here for the page's language (WPM-D273): this runs before any page's own load, on the first visit, on a
// link and on the back button, so no title and no text is shown in English first. A language that cannot be fetched does not
// stop the page: it shows in English, and the next page asks for the language again.
export const reroute: Reroute = async ({ url }) => {
  const { locale, rest } = splitLocale(url.pathname);
  if (browser) await loadLocale(locale ?? i18n.locale).catch(() => {});
  return locale ? rest : undefined;
};
