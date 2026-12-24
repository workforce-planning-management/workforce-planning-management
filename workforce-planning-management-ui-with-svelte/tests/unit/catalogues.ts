// Every language's catalogue at once, for the tests that compare them. The app never does this: it fetches one (WPM-D273).

import {
  flatten,
  loadLocale,
  LOCALES,
  type Locale,
} from "../../src/lib/i18n.svelte";

type File = Parameters<typeof flatten>[0];

const files = import.meta.glob<File>("../../content/locales/*/ui.json", {
  eager: true,
  import: "default",
});

/** The strings of each locale as its own file holds them, with no fallback. */
export const STRINGS_BY_LOCALE = Object.fromEntries(
  LOCALES.map((locale) => [
    locale,
    flatten(files[`../../content/locales/${locale}/ui.json`] ?? {}),
  ]),
) as Record<Locale, Record<string, string>>;

/** Fetch every language, as if each had been opened. */
export const loadEveryLocale = () => Promise.all(LOCALES.map(loadLocale));
