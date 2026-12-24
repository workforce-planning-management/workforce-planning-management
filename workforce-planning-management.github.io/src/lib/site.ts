// The site's pages and how a repository path maps to one. Safe for the browser: the document text itself is read
// only on the server side, during prerendering (`#lib/server/content.ts`).

export const REPO_URL = "https://github.com/workforce-planning-management/workforce-planning-management";

/** A page made from one repository document. `slug` is the route under the site root; `key` names its label in the catalogue (`#lib/i18n.ts`). */
export type DocPage = { slug: string; path: string; key: "docs" | "readme" | "install" | "tutorials" | "firstHour" | "evaluating" | "familyBridges" | "faq" | "spec" | "worldwide" };

export const DOC_PAGES: readonly DocPage[] = [
  { slug: "docs", path: "index.md", key: "docs" },
  { slug: "readme", path: "README.md", key: "readme" },
  { slug: "install", path: "INSTALL.md", key: "install" },
  { slug: "tutorials", path: "docs/tutorials/index.md", key: "tutorials" },
  { slug: "first-hour", path: "docs/tutorials/first-hour.md", key: "firstHour" },
  { slug: "evaluating-for-health-and-government", path: "docs/tutorials/evaluating-for-health-and-government.md", key: "evaluating" },
  { slug: "family-bridges", path: "docs/tutorials/family-bridges.md", key: "familyBridges" },
  { slug: "faq", path: "docs/faq/index.md", key: "faq" },
  { slug: "spec", path: "spec/index.md", key: "spec" },
  { slug: "worldwide", path: "spec/worldwide.md", key: "worldwide" },
];

/**
 * The locales that have role briefs (`locales/<locale>/for/`), in the repository's spelling, sorted by code (the
 * Lily LocalePicker contract). `#lib/server/content.ts` fails the build if `src/content/docs.json` holds another set.
 */
export const BRIEF_LOCALES = [
  "ar-001",
  "ar-dz",
  "ar-eg",
  "bn-001",
  "bn-bd",
  "bn-in",
  "cy-001",
  "cy-ar",
  "cy-gb",
  "da-001",
  "de-001",
  "de-at",
  "de-de",
  "en-001",
  "en-gb",
  "en-gb-oxendict",
  "en-us",
  "es-001",
  "es-es",
  "es-mx",
  "fr-001",
  "fr-ca",
  "fr-fr",
  "hi-001",
  "hi-in",
  "hi-np",
  "id-001",
  "id-id",
  "id-my",
  "it-001",
  "it-it",
  "ja-001",
  "ja-jp",
  "ko-001",
  "ko-kr",
  "nl-001",
  "nl-nl",
  "pt-001",
  "pt-br",
  "pt-pt",
  "ru-001",
  "ru-by",
  "ru-ru",
  "sv-001",
  "sv-se",
  "sw-001",
  "sw-tz",
  "ur-001",
  "vi-001",
  "vi-vn",
  "zh-001",
  "zh-cn",
  "zh-tw",
] as const;
export type BriefLocale = (typeof BRIEF_LOCALES)[number];

/**
 * The locales with a translated home (`locales/<locale>/index.md`), at `/<locale>/`, sorted by code like the briefs:
 * the first languages of the locale rule, with `cy-gb`, `zh-cn` and `hi-in` each copied to its `-001`.
 * `#lib/server/content.ts` fails the build if `src/content/docs.json` holds another set.
 */
export const HOME_LOCALES = [
  "ar-001",
  "ar-dz",
  "ar-eg",
  "bn-001",
  "bn-bd",
  "bn-in",
  "cy-001",
  "cy-ar",
  "cy-gb",
  "da-001",
  "de-001",
  "de-at",
  "de-de",
  "en-001",
  "en-gb",
  "en-gb-oxendict",
  "en-us",
  "es-001",
  "es-es",
  "es-mx",
  "fr-001",
  "fr-ca",
  "fr-fr",
  "hi-001",
  "hi-in",
  "hi-np",
  "id-001",
  "id-id",
  "id-my",
  "it-001",
  "it-it",
  "ja-001",
  "ja-jp",
  "ko-001",
  "ko-kr",
  "nl-001",
  "nl-nl",
  "pt-001",
  "pt-br",
  "pt-pt",
  "ru-001",
  "ru-by",
  "ru-ru",
  "sv-001",
  "sv-se",
  "sw-001",
  "sw-tz",
  "ur-001",
  "vi-001",
  "vi-vn",
  "zh-001",
  "zh-cn",
  "zh-tw",
] as const satisfies readonly BriefLocale[];

/** The home the site's own root (`/`) shows: the world English landing page. */
export const ROOT_HOME_LOCALE = "en-001";

/**
 * The canonical route of a page (WPM-T728). Two pages are a locale-less twin of an `en-001` page: `/` shows
 * `/en-001/`, and `/search/` is `/en-001/search/`. The `en-001` page is the canonical one, because it is the one
 * every translation names as its alternate and its `x-default`. Every other page is its own canonical. A page's
 * `<link rel="canonical">` and the sitemaps both follow this, so a sitemap lists canonical addresses only.
 */
export function canonicalRoute(route: string): string {
  if (route === "/") return `/${ROOT_HOME_LOCALE}/`;
  if (route === "/search/") return `/${ROOT_HOME_LOCALE}/search/`;
  return route;
}

/**
 * A locale as a search engine reads it in `hreflang` (WPM-T795): a language, with a two-letter region where there is one. A
 * language's `-001` pages are for the whole world, which is the language alone (`fr-001` is `fr`); a number for a region is not a value search
 * engines take (Google's guidance on localized versions, read 2026-12-24, allows ISO 639-1, ISO 15924 and ISO 3166-1 alpha-2). `null`
 * for a variant (`en-gb-oxendict`): it has no value of its own, and another page already is `en-gb`.
 */
export function hreflangOf(locale: BriefLocale): string | null {
  const [language = "", region = "", variant] = locale.split("-");
  if (variant) return null;
  return region === "001" ? language : `${language}-${region}`;
}

/**
 * The `hreflang` links of a page: [value, route] for each translation that has a value, then `x-default`. A page's `<head>` and the sitemaps
 * both use this. None on a page that has no value itself: it could not name itself, and the others would not name it back.
 */
export function hreflangLinks(alternates: Partial<Record<BriefLocale, string>>, own: BriefLocale | null): [string, string][] {
  if (own && hreflangOf(own) === null) return [];
  const links: [string, string][] = [];
  for (const [locale, route] of Object.entries(alternates)) {
    const value = hreflangOf(locale as BriefLocale);
    if (value && route) links.push([value, route]);
  }
  const root = alternates[ROOT_HOME_LOCALE];
  if (root) links.push(["x-default", root]);
  return links;
}

/** The address of the site, for sitemaps. */
export const SITE_URL = "https://workforce-planning-management.github.io";

/** The comparison pages, `/compare/<slug>/`, from `docs/compare/<slug>/index.md`. English only for now. */
export const COMPARE_SLUGS = [
  "adp",
  "bamboohr",
  "frappe-hrms",
  "greenhouse",
  "gusto",
  "horilla",
  "lever",
  "odoo-hr",
  "orangehrm",
  "sap-successfactors",
  "workday",
] as const;

/** The locale the navigation's "Role briefs" link opens: the English source the translations defer to. */
export const DEFAULT_BRIEF_LOCALE: BriefLocale = "en-gb-oxendict";

/** The locale of the site's own English pages (the documents and the navigation), for dates and numbers. */
export const SITE_LOCALE = "en-001";

/**
 * Each locale's name for the locale switcher, written in that locale: the WPM UI's `LOCALE_LABELS`
 * (`workforce-planning-management-ui-with-svelte/src/lib/locales.ts`) for its 17, and the same pattern for the four
 * regional brief locales the UI does not have.
 */
export const LOCALE_LABELS: Record<BriefLocale, string> = {
  "ar-001": "العربية",
  "ar-dz": "العربية - الجزائر",
  "ar-eg": "العربية - مصر",
  "bn-001": "বাংলা",
  "bn-bd": "বাংলা - বাংলাদেশ",
  "bn-in": "বাংলা - ভারত",
  "cy-001": "Cymraeg",
  "cy-ar": "Cymraeg - Ariannin",
  "cy-gb": "Cymraeg - Prydain Fawr",
  "da-001": "Dansk",
  "de-001": "Deutsch",
  "de-at": "Deutsch - Österreich",
  "de-de": "Deutsch - Deutschland",
  "en-001": "English",
  "en-gb": "English - Great Britain",
  "en-gb-oxendict": "English - Great Britain - Oxford",
  "en-us": "English - United States",
  "es-001": "Español",
  "es-es": "Español - España",
  "es-mx": "Español - México",
  "fr-001": "Français",
  "fr-ca": "Français - Canada",
  "fr-fr": "Français - France",
  "hi-001": "हिन्दी",
  "hi-in": "हिन्दी - भारत",
  "hi-np": "हिन्दी - नेपाल",
  "id-001": "Bahasa Indonesia",
  "id-id": "Bahasa Indonesia - Indonesia",
  "id-my": "Bahasa Indonesia - Malaysia",
  "it-001": "Italiano",
  "it-it": "Italiano - Italia",
  "ja-001": "日本語",
  "ja-jp": "日本語 - 日本",
  "ko-001": "한국어",
  "ko-kr": "한국어 - 대한민국",
  "nl-001": "Nederlands",
  "nl-nl": "Nederlands - Nederland",
  "pt-001": "Português",
  "pt-br": "Português - Brasil",
  "pt-pt": "Português - Portugal",
  "ru-001": "Русский",
  "ru-by": "Русский - Беларусь",
  "ru-ru": "Русский - Россия",
  "sv-001": "Svenska",
  "sv-se": "Svenska - Sverige",
  "sw-001": "Kiswahili",
  "sw-tz": "Kiswahili - Tanzania",
  "ur-001": "اردو",
  "vi-001": "Tiếng Việt",
  "vi-vn": "Tiếng Việt - Việt Nam",
  "zh-001": "中文",
  "zh-cn": "中文 - 中国",
  "zh-tw": "中文 - 台灣",
};

/**
 * The locales the language picker offers on a page. `cy-gb` is left out in favour of `cy-001` (the picker bar spec), but
 * stays on its own pages: a picker must be able to show the locale it is on.
 */
export function pickerLocales(pageLocale: BriefLocale | null): BriefLocale[] {
  return BRIEF_LOCALES.filter((l) => l !== "cy-gb" || l === pageLocale);
}

/** Whether `locale` has a translated home. */
export function hasHome(locale: string): boolean {
  return (HOME_LOCALES as readonly string[]).includes(locale);
}

/** The best page of `locale` for a page that has no peer there: its home, else its list of briefs. */
export function localeLanding(locale: BriefLocale): string {
  return hasHome(locale) ? `/${locale}/` : `/${locale}/for/`;
}

/** The tutorial page of `locale`, or its landing page where it has none yet. */
export function startRoute(locale: BriefLocale): string {
  return hasHome(locale) ? `/${locale}/start/` : localeLanding(locale);
}

/** The search page in each locale, for the language picker. */
export function searchAlternates(): Partial<Record<BriefLocale, string>> {
  return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, `/${l}/search/`]));
}

export function isBriefLocale(s: string): s is BriefLocale {
  return (BRIEF_LOCALES as readonly string[]).includes(s);
}

/** Right-to-left languages (primary subtag): the WPM UI's list. A page in one of them is laid out from the right. */
const RTL_LANGUAGES = ["ar", "ur"];

/** Whether `locale` is written right to left (`ar-001`, `ur-001`). */
export function isRtl(locale: string): boolean {
  const primary = locale.replace(/[-_].*/, "").toLowerCase();
  return RTL_LANGUAGES.includes(primary);
}

/** The locale named by a site pathname's first segment, if it is one. */
export function localeOfPath(pathname: string, base = ""): BriefLocale | null {
  const rest = pathname.startsWith(base) ? pathname.slice(base.length) : pathname;
  const first = rest.split("/").filter(Boolean)[0] ?? "";
  return isBriefLocale(first) ? first : null;
}

/** The route of a role brief, or of a locale's list of briefs when `slug` is null. */
export function briefRoute(locale: BriefLocale, slug: string | null): string {
  return slug ? `/${locale}/for/${slug}/` : `/${locale}/for/`;
}

/**
 * The site route ("/install/", "/cy-001/for/prif-swyddog-risg/") of a repository path, or null if it has none.
 * `hasBrief` says whether a locale has a brief under that directory name.
 */
export function routeOfRepoPath(path: string, hasBrief: (locale: BriefLocale, slug: string) => boolean): string | null {
  const clean = path.replace(/\/+$/, "");
  for (const d of DOC_PAGES) if (clean === d.path) return `/${d.slug}/`;
  if (clean === "spec") return "/spec/";
  if (clean === "docs/compare" || clean === "docs/compare/index.md") return "/compare/";
  const compare = /^docs\/compare\/([^/]+)(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (compare?.[1] && (COMPARE_SLUGS as readonly string[]).includes(compare[1])) return `/compare/${compare[1]}/`;
  const start = /^locales\/([^/]+)\/start(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (start?.[1] && hasHome(start[1])) return `/${start[1]}/start/`;
  const production = /^locales\/([^/]+)\/path-to-production(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (production?.[1] && isBriefLocale(production[1])) return `/${production[1]}/path-to-production/`;
  const privacy = /^locales\/([^/]+)\/privacy(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (privacy?.[1] && isBriefLocale(privacy[1])) return `/${privacy[1]}/privacy/`;
  const home = /^locales\/([^/]+)(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (home?.[1] && hasHome(home[1])) return `/${home[1]}/`;
  const m = /^locales\/([^/]+)\/for(?:\/([^/]+))?(?:\/(?:index|README)\.md)?$/.exec(clean);
  if (m && m[1] && isBriefLocale(m[1])) {
    if (!m[2] || m[2] === "index.md" || m[2] === "README.md") return briefRoute(m[1], null);
    if (hasBrief(m[1], m[2])) return briefRoute(m[1], m[2]);
  }
  return null;
}

/**
 * One item of a readiness list on `/<locale>/path-to-production/`: the author's estimate (0 to 100), the item's name
 * (its first bold phrase, for the slider's accessible name) and the rest of the item as HTML.
 */
export type ReadinessItem = { estimate: number; title: string; html: string };

/** A path-to-production page divided into its prose and its readiness lists, in document order. */
export type Segment = { kind: "html"; html: string } | { kind: "readiness"; items: ReadinessItem[] };
