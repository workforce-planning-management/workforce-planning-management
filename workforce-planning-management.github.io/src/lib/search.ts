// The site's search: GitHub Pages has no server, so the prerendered page /search/ fetches a static index and matches in
// the browser. The index is one file per language, /search-index/<language>.json (WPM-T728): the page asks for none
// until there is a query, then for its own language's file first and the others after it. Pure and safe for the
// browser; the index itself is built only on the server side, during prerendering (`#lib/server/content.ts`).
import { BRIEF_LOCALES } from "./site.js";

/** One page in the index: its route, title and locale ("en" for the English documents) and its text. */
export type SearchDoc = { route: string; title: string; locale: string; text: string };

export type SearchHit = { route: string; title: string; locale: string; snippet: string };

/**
 * One language's file of the index. A text is stored once, with every page that shows it: a regional locale's page is
 * often word for word its language's `-001` page (502 of 975 pages on 2026-12-11). Each page is its route, its locale
 * and its position in the whole index, which keeps the order of ties whichever files have arrived.
 */
export type SearchPack = [title: string, text: string, pages: [route: string, locale: string, position: number][]][];

/** The index file a locale's pages are in: its language. The English documents ("en", or no locale) are in English's. */
export function searchLanguage(locale: string | null): string {
  return (locale ?? "en").replace(/-.*/, "").toLowerCase();
}

/** Every index file, by language: English first, then each language that has a locale. */
export const SEARCH_LANGUAGES: readonly string[] = [...new Set(["en", ...BRIEF_LOCALES.map(searchLanguage)])];

/**
 * What a search may cost a reader, in bytes as GitHub Pages sends them (gzip): the largest single file, which is what
 * a reader waits for before the first results, and every file together. A test fails the build above either.
 * On 2026-12-11 the largest was 103,798 (English, with the documents), the others 19,308 to 37,600, and the total
 * 567,300 (2,360,153 before compression); the single file this replaced was 918,502 (4,741,160).
 */
export const SEARCH_BUDGET = { file: 125_000, total: 650_000 } as const;

/** The index as one file per language, each text once. */
export function packSearch(docs: readonly SearchDoc[]): Record<string, SearchPack> {
  const packs: Record<string, SearchPack> = {};
  const seen = new Map<string, SearchPack[number]>();
  docs.forEach((doc, position) => {
    const language = searchLanguage(doc.locale);
    const key = JSON.stringify([language, doc.title, doc.text]);
    let entry = seen.get(key);
    if (!entry) {
      entry = [doc.title, doc.text, []];
      seen.set(key, entry);
      (packs[language] ??= []).push(entry);
    }
    entry[2].push([doc.route, doc.locale, position]);
  });
  return packs;
}

/** The pages of some index files, in the index's order. */
export function unpackSearch(packs: readonly SearchPack[]): SearchDoc[] {
  return packs
    .flatMap((pack) => pack.flatMap(([title, text, pages]) => pages.map(([route, locale, at]) => ({ at, doc: { route, title, locale, text } }))))
    .sort((a, b) => a.at - b.at)
    .map((e) => e.doc);
}

const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase();

/** The words of a query, folded for matching; a query of spaces has none. */
export function searchTerms(query: string): string[] {
  return fold(query).split(/\s+/).filter(Boolean);
}

/** The text around a word's first match, with an ellipsis on each side that was cut. */
function snippetOf(text: string, at: number, radius = 90): string {
  const start = Math.max(0, at - radius);
  const end = Math.min(text.length, at + radius);
  return `${start > 0 ? "… " : ""}${text.slice(start, end).trim()}${end < text.length ? " …" : ""}`;
}

/**
 * The pages holding every word of the query (in the title or the text), a page with more of them in its title first,
 * then the page with the most matches. Ties keep the index's order, which is documents first.
 */
export function search(docs: readonly SearchDoc[], query: string): SearchHit[] {
  const words = searchTerms(query);
  if (words.length === 0) return [];
  const hits: { hit: SearchHit; inTitle: number; matches: number }[] = [];
  for (const doc of docs) {
    const title = fold(doc.title);
    const text = fold(doc.text);
    if (!words.every((w) => title.includes(w) || text.includes(w))) continue;
    const first = words.map((w) => text.indexOf(w)).find((i) => i >= 0) ?? 0;
    hits.push({
      // Folding can change a string's length, rarely; the snippet is then a little off, never wrong.
      hit: { route: doc.route, title: doc.title, locale: doc.locale, snippet: snippetOf(doc.text, first) },
      inTitle: words.filter((w) => title.includes(w)).length,
      matches: words.reduce((n, w) => n + text.split(w).length - 1, 0),
    });
  }
  return hits.sort((a, b) => b.inTitle - a.inTitle || b.matches - a.matches).map((h) => h.hit);
}

/**
 * The hits in the files that have arrived: the reader's own language first, then every other language, each ranked as
 * `search` ranks. A reader's own language is the first file asked for, so its hits never move when the rest arrive.
 */
export function searchLoaded(packs: Readonly<Record<string, SearchPack>>, language: string, query: string): SearchHit[] {
  const own = packs[language];
  const others = Object.keys(packs)
    .filter((l) => l !== language)
    .map((l) => packs[l] as SearchPack);
  return [...search(unpackSearch(own ? [own] : []), query), ...search(unpackSearch(others), query)];
}
