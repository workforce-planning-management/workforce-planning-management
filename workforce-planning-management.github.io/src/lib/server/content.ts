// Server-only (prerender time): the repository documents and their Markdown, rendered to HTML.
import { Marked, type Token, type Tokens } from "marked";
import docs from "../../content/docs.json" with { type: "json" };
import {
  BRIEF_LOCALES,
  COMPARE_SLUGS,
  DOC_PAGES,
  HOME_LOCALES,
  REPO_URL,
  SITE_LOCALE,
  briefRoute,
  canonicalRoute,
  hasHome,
  hreflangLinks,
  isBriefLocale,
  localeLanding,
  routeOfRepoPath,
  searchAlternates,
  startRoute,
  type BriefLocale,
  type ReadinessItem,
  type Segment,
} from "#lib/site.js";
import { packSearch, type SearchDoc, type SearchPack } from "#lib/search.js";
import { formatDate, formatDateRange, isCivilDate } from "#lib/locale-format.js";
import { ui } from "#lib/i18n.js";

type Entry = { locale: string; path: string; peer: string | null };
type Brief = Entry & { slug: string };

const FILES: Record<string, string> = docs.files;
const LISTS: Entry[] = docs.lists;
const BRIEFS: Brief[] = docs.briefs;
const HOMES: (Entry & { start: string })[] = docs.homes;
/** Each locale's directory for each section: the names are translated, the peer ids are not (`scripts/sync-content.mjs`). */
const SECTIONS: Record<string, Record<string, string>> = docs.sections;

/** The sections of a locale that have a translated directory name. */
export type Section = "for" | "start" | "path-to-production" | "privacy" | "evaluate";

/** The repository path of a section's page in a locale, whatever the directory is called in that locale's language. */
export function sectionPath(locale: string, section: Section): string {
  return `locales/${locale}/${SECTIONS[locale]?.[section] ?? section}/index.md`;
}

/**
 * A repository path with a locale's translated section directory put back to its English name (`locales/de-de/demo-tutorial/index.md`
 * becomes `locales/de-de/start/index.md`), so a link between two locale pages resolves to the same route whatever the language.
 */
export function canonicalRepoPath(path: string): string {
  const match = /^locales\/([^/]+)\/([^/]+)(\/.*)?$/.exec(path);
  const row = match ? SECTIONS[match[1]!] : undefined;
  if (!match || !row) return path;
  const dir = match[2]!.normalize("NFC");
  const section = Object.keys(row).find((name) => row[name]!.normalize("NFC") === dir);
  return section ? `locales/${match[1]}/${section}${match[3] ?? ""}` : path;
}
const PRODUCTIONS: Entry[] = docs.productions;
const PRIVACIES: Entry[] = docs.privacies;

// The copy and the site must name the same locales: a locale added to `locales/` without a line in
// `BRIEF_LOCALES` (or the reverse) fails the build here instead of silently missing from the switcher.
{
  const copied = LISTS.map((l) => l.locale).join(",");
  if (copied !== BRIEF_LOCALES.join(","))
    throw new Error(`src/content/docs.json has locales ${copied}; src/lib/site.ts BRIEF_LOCALES has ${BRIEF_LOCALES.join(",")}`);
  const productions = PRODUCTIONS.map((p) => p.locale).join(",");
  if (productions !== BRIEF_LOCALES.join(","))
    throw new Error(`src/content/docs.json has a path to production for ${productions}; every locale in BRIEF_LOCALES needs one`);
  const privacies = PRIVACIES.map((p) => p.locale).join(",");
  if (privacies !== BRIEF_LOCALES.join(","))
    throw new Error(`src/content/docs.json has a privacy notice for ${privacies}; every locale in BRIEF_LOCALES needs one`);
  const homes = HOMES.map((h) => h.locale).join(",");
  if (homes !== HOME_LOCALES.join(","))
    throw new Error(`src/content/docs.json has homes ${homes}; src/lib/site.ts HOME_LOCALES has ${HOME_LOCALES.join(",")}`);
}

export function source(path: string): string {
  const text = FILES[path];
  if (text === undefined) throw new Error(`not in src/content/docs.json: ${path} (run pnpm run sync)`);
  return text;
}

/** The briefs of one locale, in directory order. */
export function briefsOf(locale: BriefLocale): Brief[] {
  return BRIEFS.filter((b) => b.locale === locale);
}

/** Every (locale, slug) pair, for prerendering. */
export function allBriefs(): { locale: BriefLocale; role: string }[] {
  return BRIEFS.filter((b) => isBriefLocale(b.locale)).map((b) => ({ locale: b.locale as BriefLocale, role: b.slug }));
}

export function hasBrief(locale: BriefLocale, slug: string): boolean {
  return BRIEFS.some((b) => b.locale === locale && b.slug === slug);
}

export function findBrief(locale: BriefLocale, slug: string): Brief | undefined {
  return BRIEFS.find((b) => b.locale === locale && b.slug === slug);
}

/**
 * The same page in every locale that has it, by `.locale-peer-id` (a brief's directory name is translated, its peer
 * id is not): locale → route. For a locale's list, `slug` is null.
 */
export function alternates(locale: BriefLocale, slug: string | null): Partial<Record<BriefLocale, string>> {
  if (slug === null) {
    return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, briefRoute(l, null)]));
  }
  const out: Partial<Record<BriefLocale, string>> = {};
  const peer = findBrief(locale, slug)?.peer;
  for (const l of BRIEF_LOCALES) {
    const match = peer ? BRIEFS.find((b) => b.locale === l && b.peer === peer) : undefined;
    // A locale without this brief falls back to its list, so the switcher never leads to a missing page.
    out[l] = match ? briefRoute(l, match.slug) : briefRoute(l, null);
  }
  return out;
}

/** The home page in every locale: its translated home, or its list of briefs where it has none yet. */
export function homeAlternates(): Partial<Record<BriefLocale, string>> {
  return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, localeLanding(l)]));
}

/** The tutorial in every locale: its own, or the locale's landing page where it has none yet. */
export function startAlternates(): Partial<Record<BriefLocale, string>> {
  return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, startRoute(l)]));
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/** A heading anchor in the way GitHub makes one (lower case; letters, marks, digits, `_` and `-`; spaces to `-`). */
export function slug(text: string): string {
  let h = text.trim().toLowerCase();
  h = h.replace(/`|\*|_(?=\W|$)/g, "");
  h = h.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1");
  h = h.replace(/[^\p{L}\p{N}\p{M}_\- ]/gu, "");
  return h.replace(/ /g, "-");
}

/** Join a relative link onto the directory of `from` (a repository path); null if it climbs out of the repository. */
export function joinRepoPath(from: string, href: string): string | null {
  const parts = href.startsWith("/") ? [] : from.split("/").slice(0, -1);
  for (const seg of href.split("/")) {
    if (seg === "" || seg === ".") continue;
    if (seg === "..") {
      if (parts.length === 0) return null;
      parts.pop();
    } else parts.push(seg);
  }
  return parts.join("/");
}

/**
 * Where a link in the document at `from` should go on the site. A link to another document the site shows goes to
 * its page; any other repository path goes to the file on GitHub; external links and in-page anchors are kept.
 * `route` turns a site route ("/install/") into an href that honours the base path.
 */
export function rewriteHref(from: string, href: string, route: (r: string) => string): string {
  if (href.startsWith("#") || href.startsWith("//")) return href;
  const scheme = /^([a-zA-Z][a-zA-Z0-9+.-]*):/.exec(href);
  if (scheme) {
    const lower = scheme[1]!.toLowerCase();
    return lower === "http" || lower === "https" || lower === "mailto" ? href : "#";
  }
  const [rawPath = "", frag] = href.split("#", 2);
  let decoded = rawPath;
  try {
    decoded = decodeURIComponent(rawPath);
  } catch {
    // A malformed escape is kept as written.
  }
  const target = rawPath === "" ? from : joinRepoPath(from, decoded);
  const hash = frag ? `#${frag}` : "";
  if (target === null) return `${REPO_URL}${hash}`;
  const page = routeOfRepoPath(canonicalRepoPath(target), hasBrief);
  if (page) return route(page) + hash;
  const kind = /\.[^/]+$/.test(target) ? "blob" : "tree";
  return `${REPO_URL}/${kind}/main/${target.split("/").map(encodeURIComponent).join("/")}${hash}`;
}

// An ISO date in running text ("Written on 2026-10-11 from …"), or a range of two ("2026-10-01 to 2026-10-30",
// "2026-10-01–2026-10-30"). Dates inside code are not text tokens and are left alone; so is a date that is part of a
// timestamp, an id or a longer number.
const DATE = String.raw`\d{4}-\d{2}-\d{2}`;
const DATES = new RegExp(
  String.raw`(?<![\w-])(${DATE})(?:(\s*[–—]\s*|\s+to\s+)(${DATE}))?(?![\w:-])`,
  "g",
);

/**
 * Plain text, escaped, with each ISO date shown in the page's locale the way the WPM UI shows one (`formatDate`,
 * a range as `formatDateRange`), inside `<time datetime>` so the ISO value is still there for a machine.
 */
export function localiseDates(text: string, locale: string): string {
  let out = "";
  let at = 0;
  const re = new RegExp(DATES.source, "g");
  for (let m = re.exec(text); m !== null; m = re.exec(text)) {
    const [whole, start = "", , end] = m;
    const i = m.index;
    if (!isCivilDate(start) || (end !== undefined && !isCivilDate(end))) continue;
    out += escapeHtml(text.slice(at, i));
    if (end !== undefined && start <= end) {
      out += `<time datetime="${start}/${end}">${escapeHtml(formatDateRange(start, end, locale))}</time>`;
    } else if (end !== undefined) {
      // A "range" that runs backwards is two dates, each shown as one, with the text between them as written.
      const between = whole.slice(start.length, whole.length - end.length);
      out += `<time datetime="${start}">${escapeHtml(formatDate(start, locale))}</time>${escapeHtml(between)}`;
      out += `<time datetime="${end}">${escapeHtml(formatDate(end, locale))}</time>`;
    } else {
      out += `<time datetime="${start}">${escapeHtml(formatDate(start, locale))}</time>`;
    }
    at = i + whole.length;
  }
  return out + escapeHtml(text.slice(at));
}

export type Rendered = { title: string; html: string; description: string };

/** The words of some Markdown, as a reader sees them: no marks, no addresses. */
function plainText(tokens: Token[]): string {
  return tokens
    .map((t) => ("tokens" in t && t.tokens ? plainText(t.tokens) : t.type === "br" ? " " : t.type === "escape" || t.type === "text" || t.type === "codespan" ? t.text : ""))
    .join("");
}

/** At most this many characters of a description: more is cut by whoever shows it. */
export const DESCRIPTION_MAX = 160;

/**
 * What a page is about, in its own language, for its `<meta name="description">` (WPM-T795): its first paragraph that is a sentence. A line
 * wholly in bold or italics is a slogan or a note, a row of links or languages does not end as a sentence, and a quotation is the demo
 * notice every page has. Cut at a word, with an ellipsis, where it is longer than `DESCRIPTION_MAX`. Empty when a page has no such paragraph.
 */
export function describe(tokens: Token[]): string {
  for (const token of tokens) {
    if (token.type !== "paragraph" || !token.tokens) continue;
    const parts = token.tokens.filter((t) => t.raw.trim());
    if (parts.length === 1 && (parts[0]!.type === "strong" || parts[0]!.type === "em")) continue;
    const text = plainText(token.tokens).replace(/\s+/g, " ").trim();
    if (!/[.!?。！？।۔؟:：][)\]）」』"”»]*$/u.test(text)) continue;
    const letters = [...text];
    if (letters.length <= DESCRIPTION_MAX) return text;
    const cut = letters.slice(0, DESCRIPTION_MAX - 1).join("");
    // Languages written without spaces are cut where the limit falls.
    const space = cut.lastIndexOf(" ");
    return `${(space > DESCRIPTION_MAX / 2 ? cut.slice(0, space) : cut).replace(/[\s,;:.،、，–—-]+$/u, "")}…`;
  }
  return "";
}

// A readiness item begins with its estimate in bold, ASCII digits and a per cent sign, then its name in bold:
// `- **75%** **Sign-in and need-to-know access.** …`. The form reads the same on GitHub as on the site.
const ESTIMATE = /^(\d{1,3})%$/;
const SEGMENT = /<!--readiness:(\d+)-->/;

/** A home page divided before its first section, so the "Translations:" line can close the hero. */
export function splitHero(html: string): { hero: string; rest: string } {
  const at = html.indexOf("<h2");
  return at < 0 ? { hero: html, rest: "" } : { hero: html.slice(0, at), rest: html.slice(at) };
}

/**
 * Render one repository document. Raw HTML in the Markdown is shown as text, never passed through. `locale` is the
 * page's locale: the dates in its text are shown in that locale's form.
 */
export function render(
  path: string,
  route: (r: string) => string,
  locale: string,
  readiness?: ReadinessItem[][],
): Rendered {
  let text = source(path);
  text = text.replace(/^---\n[\s\S]*?\n---\n/, "");
  // `<Footer>` on a line of its own stands for the standard note at the foot of a role page, in the page's language (a catalogue string),
  // so the marker never reaches a reader as text and the note is written once.
  text = text.replace(/^<Footer>[ \t]*$/m, () => `---\n\n*${ui(locale).roleFooter}*`);
  const seen = new Map<string, number>();
  let title = "";
  const md = new Marked({
    gfm: true,
    walkTokens(token) {
      if (token.type === "link" || token.type === "image") {
        (token as Tokens.Link | Tokens.Image).href = rewriteHref(
          path,
          (token as Tokens.Link | Tokens.Image).href,
          route,
        );
      }
    },
    renderer: {
      html(token) {
        return escapeHtml(token.text);
      },
      text(token) {
        if ("tokens" in token && token.tokens) return this.parser.parseInline(token.tokens);
        // Always escaped here: marked marks text inside raw HTML as `escaped` and would pass it through as HTML.
        return localiseDates(token.text, locale);
      },
      heading(token) {
        const inner = this.parser.parseInline(token.tokens);
        const base = slug(token.text);
        const n = seen.get(base) ?? 0;
        seen.set(base, n + 1);
        const id = n === 0 ? base : `${base}-${n}`;
        if (token.depth === 1 && !title) title = token.text.replace(/[`*_]/g, "");
        return `<h${token.depth} id="${escapeHtml(id)}">${inner}</h${token.depth}>\n`;
      },
      paragraph(token) {
        // A paragraph that is only two or more links is a row of buttons (the landing and comparison pages).
        const parts = token.tokens.filter((t) => t.type !== "space" && !(t.type === "text" && !t.raw.trim()));
        const actions = parts.length > 1 && parts.every((t) => t.type === "link");
        return `<p${actions ? ' class="actions"' : ""}>${this.parser.parseInline(token.tokens)}</p>\n`;
      },
      list(token) {
        // Only on the path-to-production page, and only a list whose every item carries an estimate: it becomes a
        // marker that `renderSegments` replaces with sliders. Any other list is rendered as usual.
        if (!readiness) return false;
        const items: ReadinessItem[] = [];
        for (const item of token.items) {
          const first = item.tokens[0];
          const inline = first && "tokens" in first ? first.tokens : undefined;
          const mark = inline?.[0];
          const m = mark?.type === "strong" ? ESTIMATE.exec((mark as Tokens.Strong).text) : null;
          if (!m || !inline) return false;
          const estimate = Number(m[1]);
          if (estimate > 100) throw new Error(`${path}: an estimate of ${estimate}% is above 100%`);
          inline.shift();
          const next = inline[0];
          if (next?.type === "text") {
            (next as Tokens.Text).text = (next as Tokens.Text).text.replace(/^\s+/, "");
            (next as Tokens.Text).raw = (next as Tokens.Text).raw.replace(/^\s+/, "");
            if (!(next as Tokens.Text).text) inline.shift();
          }
          const name = inline[0];
          if (name?.type !== "strong") throw new Error(`${path}: a readiness item has no name in bold after its estimate`);
          const title = (name as Tokens.Strong).text.replace(/[`*_]/g, "").replace(/[\s.:。۔।]+$/u, "").trim();
          items.push({ estimate, title, html: this.parser.parse(item.tokens) });
        }
        readiness.push(items);
        return `<!--readiness:${readiness.length - 1}-->\n`;
      },
      checkbox(token) {
        // A task list's box is a record, not a control: disabled, with a name so it is not an unlabelled input (axe).
        const state = token.checked ? "checked " : "";
        return `<input type="checkbox" disabled ${state}aria-label="${token.checked ? "Done" : "Not done"}"> `;
      },
      code(token) {
        // tabindex: a block that scrolls sideways must be reachable from the keyboard (axe scrollable-region-focusable).
        const lang = token.lang ? ` class="language-${escapeHtml(token.lang.replace(/\s.*/, ""))}"` : "";
        return `<pre tabindex="0"><code${lang}>${escapeHtml(token.text)}</code></pre>\n`;
      },
      table(token) {
        // A wide table scrolls inside its own region instead of widening the page (phones, long paths).
        const head = token.header.map((c) => `<th>${this.parser.parseInline(c.tokens)}</th>`).join("");
        const body = token.rows
          .map((row) => `<tr>${row.map((c) => `<td>${this.parser.parseInline(c.tokens)}</td>`).join("")}</tr>`)
          .join("\n");
        return `<div class="table-scroll" tabindex="0"><table><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table></div>\n`;
      },
    },
  });
  const description = describe(new Marked({ gfm: true }).lexer(text));
  const html = md.parse(text, { async: false });
  return { title: title || path, html, description };
}

/**
 * Render a path-to-production page as prose and readiness lists. The markers are HTML comments, which a document
 * cannot write itself because its raw HTML is escaped.
 */
export function renderSegments(path: string, route: (r: string) => string, locale: string): { title: string; segments: Segment[]; description: string } {
  const lists: ReadinessItem[][] = [];
  const { title, html, description } = render(path, route, locale, lists);
  const segments: Segment[] = [];
  const parts = html.split(SEGMENT);
  parts.forEach((part, i) => {
    if (i % 2 === 1) segments.push({ kind: "readiness", items: lists[Number(part)]! });
    else if (part.trim()) segments.push({ kind: "html", html: part });
  });
  if (lists.length === 0) throw new Error(`${path}: no readiness list (every item of one begins **NN%** **Name.**)`);
  return { title, segments, description };
}

/** The path to production in every locale: every locale has one. */
export function productionAlternates(): Partial<Record<BriefLocale, string>> {
  return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, `/${l}/path-to-production/`]));
}

/** The privacy notice in every locale: every locale has one (WPM-R253). */
export function privacyAlternates(): Partial<Record<BriefLocale, string>> {
  return Object.fromEntries(BRIEF_LOCALES.map((l) => [l, `/${l}/privacy/`]));
}

const ENTITIES = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'" } as const;

/** The index /search/ reads: every page's title and plain text, as a reader sees them, documents first. */
export function searchDocs(): SearchDoc[] {
  const entry = (route: string, path: string, locale: string, shown: string): SearchDoc => {
    const { title, html } = render(path, (r) => r, shown);
    const text = html
      .replace(/<[^>]+>/g, " ")
      .replace(/&(?:amp|lt|gt|quot|#39);/g, (e) => ENTITIES[e as keyof typeof ENTITIES])
      .replace(/\s+/g, " ")
      .trim();
    return { route, title, locale, text };
  };
  return [
    ...DOC_PAGES.map((d) => entry(`/${d.slug}/`, d.path, "en", SITE_LOCALE)),
    entry("/compare/", "docs/compare/index.md", "en", SITE_LOCALE),
    ...COMPARE_SLUGS.map((c) => entry(`/compare/${c}/`, `docs/compare/${c}/index.md`, "en", SITE_LOCALE)),
    ...HOMES.map((h) => entry(`/${h.locale}/`, h.path, h.locale, h.locale)),
    ...HOMES.map((h) => entry(`/${h.locale}/start/`, h.start, h.locale, h.locale)),
    ...PRODUCTIONS.map((p) => entry(`/${p.locale}/path-to-production/`, p.path, p.locale, p.locale)),
    ...PRIVACIES.map((p) => entry(`/${p.locale}/privacy/`, p.path, p.locale, p.locale)),
    ...LISTS.map((l) => entry(briefRoute(l.locale as BriefLocale, null), l.path, l.locale, l.locale)),
    ...BRIEFS.map((b) => entry(briefRoute(b.locale as BriefLocale, b.slug), b.path, b.locale, b.locale)),
  ];
}

let packs: Record<string, SearchPack> | undefined;

/** The index as the site serves it: one file per language, each text once (`/search-index/<language>.json`, WPM-T728). */
export function searchPacks(): Record<string, SearchPack> {
  return (packs ??= packSearch(searchDocs()));
}

/**
 * Every page's route for a sitemap: the whole site, or one locale's pages. Canonical addresses only (`canonicalRoute`):
 * `/` and `/search/` are left out, because `/en-001/` and `/en-001/search/` are their canonical pages and are in
 * `en-001`'s file.
 */
export function sitemapRoutes(locale?: BriefLocale): string[] {
  const homes = HOME_LOCALES.filter((l) => !locale || l === locale);
  const routes = [
    ...homes.map((l) => `/${l}/`),
    ...homes.map((l) => `/${l}/start/`),
    ...BRIEF_LOCALES.filter((l) => !locale || l === locale).map((l) => `/${l}/path-to-production/`),
    ...BRIEF_LOCALES.filter((l) => !locale || l === locale).map((l) => `/${l}/privacy/`),
  ];
  routes.push(...LISTS.filter((l) => !locale || l.locale === locale).map((l) => briefRoute(l.locale as BriefLocale, null)));
  routes.push(...BRIEFS.filter((b) => !locale || b.locale === locale).map((b) => briefRoute(b.locale as BriefLocale, b.slug)));
  if (locale) return [...routes, `/${locale}/search/`];
  const compare = ["/compare/", ...COMPARE_SLUGS.map((c) => `/compare/${c}/`)];
  return ["/", ...DOC_PAGES.map((d) => `/${d.slug}/`), ...compare, ...routes, "/search/"].filter((r) => canonicalRoute(r) === r);
}

/**
 * A route's translations, for a sitemap: the same alternates the page's own `<head>` carries (locale → route), so a sitemap and a page never
 * disagree. `null` for a route that is not a locale's page, and for one with no other translation.
 */
export function routeAlternates(route: string): Partial<Record<BriefLocale, string>> | null {
  const match = /^\/([^/]+)\/(.*)$/.exec(route);
  if (!match || !isBriefLocale(match[1]!)) return null;
  const locale = match[1] as BriefLocale;
  const rest = match[2]!;
  let found: Partial<Record<BriefLocale, string>>;
  if (rest === "") found = homeAlternates();
  else if (rest === "start/") found = startAlternates();
  else if (rest === "path-to-production/") found = productionAlternates();
  else if (rest === "privacy/") found = privacyAlternates();
  else if (rest === "search/") found = searchAlternates();
  else if (rest === "for/") found = alternates(locale, null);
  else if (rest.startsWith("for/")) found = alternates(locale, rest.slice(4).replace(/\/$/, ""));
  else return null;
  return Object.keys(found).length > 1 ? found : null;
}

/**
 * A sitemap's XML. Each path segment may be in any script, so the address is percent-encoded. With `translations`, each URL lists every
 * translation of its page as an `xhtml:link` alternate (itself included) and `x-default`, as a page's `<head>` does.
 */
export function sitemapXml(
  routes: string[],
  site: string,
  translations?: (route: string) => Partial<Record<BriefLocale, string>> | null,
): string {
  const url = (route: string): string => `${site}${encodeURI(route)}`;
  const entries = routes.map((route) => {
    const found = translations?.(route) ?? null;
    const links = found
      ? hreflangLinks(found, route.split("/")[1] as BriefLocale).map(
          ([value, r]) => `    <xhtml:link rel="alternate" hreflang="${escapeHtml(value)}" href="${escapeHtml(url(r))}"/>`,
        )
      : [];
    return links.length
      ? `  <url>\n    <loc>${escapeHtml(url(route))}</loc>\n${links.join("\n")}\n  </url>`
      : `  <url><loc>${escapeHtml(url(route))}</loc></url>`;
  });
  const namespaces = translations ? ' xmlns:xhtml="http://www.w3.org/1999/xhtml"' : "";
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"${namespaces}>\n${entries.join("\n")}\n</urlset>\n`;
}

/** The pages that belong to no locale: the site's own documents and comparisons. */
export function siteRoutes(): string[] {
  return sitemapRoutes().filter((route) => !isBriefLocale(route.split("/")[1] ?? ""));
}

/** The sitemap index: the site's own pages, then one sitemap per locale (`/<locale>/sitemap.xml`), each far under the protocol's limits. */
export function sitemapIndexXml(site: string): string {
  const files = ["/sitemap-site.xml", ...BRIEF_LOCALES.map((l) => `/${l}/sitemap.xml`)];
  const entries = files.map((f) => `  <sitemap><loc>${escapeHtml(site + encodeURI(f))}</loc></sitemap>`).join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries}\n</sitemapindex>\n`;
}

/** The sitemap protocol's limits for one file: 50,000 URLs and 50 MB uncompressed. */
export const SITEMAP_LIMITS = { urls: 50_000, bytes: 50 * 1024 * 1024 } as const;

/** How much the site shows: the documents, the role briefs and their locales. */
export function counts(): { documents: number; briefs: number; locales: number } {
  return { documents: Object.keys(FILES).length, briefs: BRIEFS.length, locales: LISTS.length };
}

/** A document's title: its first level-one heading, or its path. */
export function titleOf(path: string): string {
  return /^# (.+)$/m.exec(source(path))?.[1]?.replace(/[`*_]/g, "").trim() ?? path;
}
