// Page titles for the `page.data.title` convention (see `routes/+layout.svelte`),
// translated for the locale in the URL. A route's `load` runs before the layout has set the
// current locale, and an endpoint runs on the server, where there is none, so the locale is read
// from the address. In the browser its catalogue is here already (`hooks.ts`); an endpoint first
// uses `endpointTitle`, which fetches it.

import {
  DEFAULT_LOCALE,
  loadLocale,
  splitLocale,
  translate,
  type StringKey,
} from "./i18n.svelte";

/** The catalogue string `key` in the locale the address carries. */
export function pageTitle(key: StringKey, url: URL): string {
  const locale = splitLocale(url.pathname).locale ?? DEFAULT_LOCALE;
  return translate(key, locale);
}

/** {@link pageTitle} for a `+server.ts` or `+page.server.ts`, where nothing has fetched the page's language yet (WPM-D273). */
export async function endpointTitle(key: StringKey, url: URL): Promise<string> {
  await loadLocale(splitLocale(url.pathname).locale ?? DEFAULT_LOCALE);
  return pageTitle(key, url);
}

/** A page whose title is its navigation name: "Workers — WPM", in the locale the address carries. */
export function navTitle(key: StringKey, url: URL): string {
  return `${pageTitle(key, url)} — WPM`;
}
