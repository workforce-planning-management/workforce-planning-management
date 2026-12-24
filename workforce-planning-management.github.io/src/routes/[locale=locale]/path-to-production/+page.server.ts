import { error } from "@sveltejs/kit";
import type { EntryGenerator, PageServerLoad } from "./$types";
import { BRIEF_LOCALES, isBriefLocale, type BriefLocale } from "#lib/site.js";
import { productionAlternates, renderSegments, sectionPath } from "#lib/server/content.js";
import { href } from "#lib/href.js";

export const entries: EntryGenerator = () => BRIEF_LOCALES.map((locale) => ({ locale }));

// What production use would mean and an honest list of what stands between WPM and it,
// `locales/<locale>/path-to-production/index.md`, each item with the author's readiness estimate on a slider.
export const load: PageServerLoad = ({ params }) => {
  const locale = params.locale as BriefLocale;
  if (!isBriefLocale(locale)) error(404, "Not found");
  const path = sectionPath(locale, "path-to-production");
  const { title, segments, description } = renderSegments(path, href, locale);
  return { title, description, segments, path, locale, alternates: productionAlternates() };
};
