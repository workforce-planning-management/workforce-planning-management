import type { EntryGenerator, PageServerLoad } from "./$types";
import { BRIEF_LOCALES, type BriefLocale } from "#lib/site.js";
import { alternates, briefsOf, render, sectionPath } from "#lib/server/content.js";
import { href } from "#lib/href.js";

export const entries: EntryGenerator = () => BRIEF_LOCALES.map((locale) => ({ locale }));

// A locale's list of briefs is its own `locales/<locale>/for/index.md`, in its language.
export const load: PageServerLoad = ({ params }) => {
  const locale = params.locale as BriefLocale;
  const path = sectionPath(locale, "for");
  const { title, html, description } = render(path, href, locale);
  return { title, description, html, path, locale, count: briefsOf(locale).length, alternates: alternates(locale, null) };
};
