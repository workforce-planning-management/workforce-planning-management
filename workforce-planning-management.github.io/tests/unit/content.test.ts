import { gzipSync } from "node:zlib";
import { describe, expect, it, vi } from "vitest";
import docs from "../../src/content/docs.json" with { type: "json" };
import {
  DESCRIPTION_MAX,
  alternates,
  allBriefs,
  briefsOf,
  counts,
  findBrief,
  hasBrief,
  homeAlternates,
  joinRepoPath,
  localiseDates,
  privacyAlternates,
  productionAlternates,
  render,
  renderSegments,
  rewriteHref,
  searchDocs,
  searchPacks,
  SITEMAP_LIMITS,
  canonicalRepoPath,
  sectionPath,
  routeAlternates,
  siteRoutes,
  sitemapIndexXml,
  sitemapRoutes,
  sitemapXml,
  slug,
  source,
  splitHero,
  startAlternates,
  titleOf,
} from "../../src/lib/server/content.js";
import { BRIEF_LOCALES, DOC_PAGES, HOME_LOCALES, REPO_URL, canonicalRoute } from "../../src/lib/site.js";
import { SEARCH_BUDGET, SEARCH_LANGUAGES, unpackSearch } from "../../src/lib/search.js";

// The module reads the files under `docs.files`; synthetic documents are added beside the real ones.
const FILES = docs.files as Record<string, string>;
const route = (r: string) => `/base${r}`;
const same = (r: string) => r;
/** Every locale page the site shows, by its file. */
const localePages = [docs.lists, docs.briefs, docs.homes, docs.productions, docs.privacies].flat().map((entry) => entry.path);

// Rendering every document in every locale can exceed the default five seconds (WPM-T854).
// Share the expected documents across assertions. searchPacks still builds its own index.
const fullSite = { timeout: 30_000 };
let expected: ReturnType<typeof searchDocs> | undefined;
const expectedDocs = () => (expected ??= searchDocs());

describe("a page's description (WPM-T795)", () => {
  const of = (path: string, text: string) => {
    FILES[path] = text;
    return render(path, same, "en-001").description;
  };
  it("is the first paragraph that is a sentence, without its marks", () => {
    expect(of("t/d1.md", "# T\n\n**A slogan.**\n\n[Run](a.md) [Read](b.md)\n\n> A notice.\n\nA `code` and [a link](x.md)\nin **bold**.\n\nMore.")).toBe(
      "A code and a link in bold.",
    );
  });
  it("takes a sentence whose last words are in brackets", () => {
    expect(of("t/d5.md", "# T\n\nThis says what is kept. (Updated.)\n\nMore.")).toBe("This says what is kept. (Updated.)");
  });
  it("is cut at a word, or where the limit falls in a language without spaces", () => {
    const long = of("t/d2.md", `# T\n\n${"word ".repeat(60)}end.`);
    expect(long).toMatch(/word…$/);
    expect([...long].length).toBeLessThanOrEqual(DESCRIPTION_MAX);
    expect([...of("t/d3.md", `# T\n\n${"あ".repeat(200)}。`)]).toHaveLength(DESCRIPTION_MAX);
  });
  it("is empty where a page has no sentence", () => {
    expect(of("t/d4.md", "# T\n\n- one\n- two")).toBe("");
  });
  it("is there for every page of the site", fullSite, () => {
    const missing = [...DOC_PAGES.map((d) => d.path), ...localePages].filter((path) => !render(path, same, "en-001").description);
    expect(missing).toEqual([]);
  });
});

describe("source, titleOf", () => {
  it("returns a document and names a missing one", () => {
    expect(source("README.md").length).toBeGreaterThan(0);
    expect(() => source("nope.md")).toThrow(/not in src\/content\/docs.json: nope.md/);
  });
  it("uses the first level-one heading, without its marks, else the path", () => {
    FILES["t/title.md"] = "intro\n\n# A `code` and **bold** title\n\n# Second";
    FILES["t/none.md"] = "no heading here";
    expect(titleOf("t/title.md")).toBe("A code and bold title");
    expect(titleOf("t/none.md")).toBe("t/none.md");
  });
});

describe("briefs", () => {
  // WPM-R131, WPM-R217. A translated slug still identifies the same role in every locale.
  it("has each role exactly once and switches to its peer in every locale", () => {
    const roles = briefsOf("en-001");
    const peers = roles.map((b) => b.peer).sort();
    expect(new Set(peers).size).toBe(roles.length);
    for (const peer of peers) expect(peer).toMatch(/^[a-f0-9]{32}$/);
    for (const locale of BRIEF_LOCALES) {
      const translated = briefsOf(locale);
      expect(translated.map((b) => b.peer).sort(), locale).toEqual(peers);
      for (const brief of translated) {
        const original = roles.find((b) => b.peer === brief.peer)!;
        expect(alternates(locale, brief.slug)["en-001"], brief.path).toBe(`/en-001/for/${original.slug}/`);
      }
    }
  });
  it("finds the briefs of a locale and each by slug", () => {
    const first = docs.briefs[0]!;
    const locale = first.locale as (typeof BRIEF_LOCALES)[number];
    expect(briefsOf(locale).length).toBeGreaterThan(0);
    expect(hasBrief(locale, first.slug)).toBe(true);
    expect(hasBrief(locale, "no-such-brief")).toBe(false);
    expect(findBrief(locale, first.slug)?.path).toBe(first.path);
    expect(findBrief(locale, "no-such-brief")).toBeUndefined();
    expect(allBriefs().length).toBe(docs.briefs.filter((b) => (BRIEF_LOCALES as readonly string[]).includes(b.locale)).length);
  });
  it("links a brief to its peers by peer id, and falls back to a list", () => {
    const first = docs.briefs.find((b) => b.peer)!;
    const locale = first.locale as (typeof BRIEF_LOCALES)[number];
    const alt = alternates(locale, first.slug);
    for (const l of BRIEF_LOCALES) expect(alt[l]).toMatch(new RegExp(`^/${l}/for/`));
    expect(alt[locale]).toBe(`/${locale}/for/${first.slug}/`);
    const missing = alternates(locale, "no-such-brief");
    for (const l of BRIEF_LOCALES) expect(missing[l]).toBe(`/${l}/for/`);
    const lists = alternates(locale, null);
    expect(Object.keys(lists).length).toBe(docs.lists.length);
  });
  // WPM-R231, WPM-R246, WPM-R253. Each address must point to the matching page in that locale.
  it("gives every locale a home, start, production and privacy address", () => {
    expect([...HOME_LOCALES].sort()).toEqual([...BRIEF_LOCALES].sort());
    for (const l of BRIEF_LOCALES) {
      expect(homeAlternates()[l]).toBe(`/${l}/`);
      expect(startAlternates()[l]).toBe(`/${l}/start/`);
      const pages = sitemapRoutes(l);
      for (const path of [homeAlternates()[l], startAlternates()[l], productionAlternates()[l], privacyAlternates()[l]]) {
        expect(pages, l).toContain(path);
      }
      expect(productionAlternates()[l]).toBe(`/${l}/path-to-production/`);
      expect(privacyAlternates()[l]).toBe(`/${l}/privacy/`);
    }
  });
});

describe("slug", () => {
  it("makes a GitHub heading anchor", () => {
    expect(slug("  Hello, World! ")).toBe("hello-world");
    expect(slug("A `code` and **bold**")).toBe("a-code-and-bold");
    expect(slug("[link text](http://x) here")).toBe("link-text-here");
    expect(slug("Ünï côdé 日本語")).toBe("ünï-côdé-日本語");
    expect(slug("snake_case_ word")).toBe("snake_case-word");
  });
});

describe("joinRepoPath, rewriteHref", () => {
  it("joins onto the directory of the document, and refuses to climb out", () => {
    expect(joinRepoPath("a/b/c.md", "../d.md")).toBe("a/d.md");
    expect(joinRepoPath("a/b/c.md", "./e//f.md")).toBe("a/b/e/f.md");
    expect(joinRepoPath("a/b/c.md", "/x/y.md")).toBe("x/y.md");
    expect(joinRepoPath("c.md", "../x")).toBeNull();
  });
  it("keeps anchors and safe external links, and neutralizes unsafe URI schemes", () => {
    for (const h of ["#top", "http://example.com/x", "https://example.com/x", "mailto:a@b.c", "//cdn.example/x"]) {
      expect(rewriteHref("README.md", h, route)).toBe(h);
    }
    for (const bad of ["javascript:alert(1)", "JAVASCRIPT:void(0)", "data:text/html,<script>alert(1)</script>"]) {
      expect(rewriteHref("README.md", bad, route)).toBe("#");
    }
  });
  it("sends a document the site shows to its page, with the fragment", () => {
    expect(rewriteHref("README.md", "INSTALL.md#step", route)).toBe("/base/install/#step");
  });
  it("sends another repository path to GitHub, as a file or a folder", () => {
    expect(rewriteHref("README.md", "src/main.rs", route)).toBe(`${REPO_URL}/blob/main/src/main.rs`);
    expect(rewriteHref("README.md", "src/dir", route)).toBe(`${REPO_URL}/tree/main/src/dir`);
    expect(rewriteHref("README.md", "a%20b/c d.md#x", route)).toBe(`${REPO_URL}/blob/main/a%20b/c%20d.md#x`);
  });
  it("keeps a malformed escape as written, and a link out of the repository goes to its root", () => {
    expect(rewriteHref("README.md", "bad%zz.md", route)).toBe(`${REPO_URL}/blob/main/bad%25zz.md`);
    expect(rewriteHref("README.md", "../../out.md#f", route)).toBe(`${REPO_URL}#f`);
  });
  it("an empty path is the document itself", () => {
    expect(rewriteHref("INSTALL.md", "", route)).toBe("/base/install/");
  });
});

describe("localiseDates", () => {
  it("shows a date, a range and a backwards range in the locale, inside <time>", () => {
    expect(localiseDates("on 2026-10-11 ok", "en-GB")).toBe('on <time datetime="2026-10-11">11 Oct 2026</time> ok');
    expect(localiseDates("2026-10-01 to 2026-10-30", "en-GB")).toMatch(/^<time datetime="2026-10-01\/2026-10-30">.*Oct 2026<\/time>$/);
    expect(localiseDates("2026-10-30 to 2026-10-01", "en-GB")).toBe(
      '<time datetime="2026-10-30">30 Oct 2026</time> to <time datetime="2026-10-01">1 Oct 2026</time>',
    );
  });
  it("leaves timestamps, ids, impossible dates and other text alone, and escapes", () => {
    expect(localiseDates("2026-10-11T10:00", "en")).toBe("2026-10-11T10:00");
    expect(localiseDates("x2026-10-11", "en")).toBe("x2026-10-11");
    expect(localiseDates("2026-02-30", "en")).toBe("2026-02-30");
    expect(localiseDates("2026-10-11 to 2026-02-30", "en")).toContain("2026-02-30");
    expect(localiseDates('a < b & "c"', "en")).toBe("a &lt; b &amp; &quot;c&quot;");
  });
});

describe("splitHero", () => {
  it("divides before the first h2", () => {
    expect(splitHero("<h1>x</h1><p>y</p><h2>s</h2><p>z</p>")).toEqual({ hero: "<h1>x</h1><p>y</p>", rest: "<h2>s</h2><p>z</p>" });
    expect(splitHero("<p>only</p>")).toEqual({ hero: "<p>only</p>", rest: "" });
  });
});

describe("render", () => {
  it("renders headings with unique ids, the title, and escapes raw HTML", () => {
    FILES["t/r.md"] = "---\nfront: matter\n---\n# Title `x`\n\n## Same\n\n## Same\n\n<script>alert(1)</script>\n\ntext <b>raw</b> & 2026-10-11";
    const { title, html } = render("t/r.md", same, "en-GB");
    expect(title).toBe("Title x");
    expect(html).toContain('<h2 id="same">');
    expect(html).toContain('<h2 id="same-1">');
    expect(html).not.toContain("<script>");
    expect(html).toContain("&lt;script&gt;");
    expect(html).not.toContain("front: matter");
    expect(html).toContain('<time datetime="2026-10-11">11 Oct 2026</time>');
  });
  it("turns <Footer> on a line of its own into the standard note in the page's language, and never prints the marker", () => {
    FILES["t/foot.md"] = "# Role\n\nText.\n\n<Footer>\n";
    const en = render("t/foot.md", same, "en-001").html;
    expect(en).not.toContain("Footer");
    expect(en).toContain("<hr>");
    expect(en).toContain("Nothing here is legal advice.");
    // In another language the note is that language's own, and `en-gb` falls back to the English one.
    expect(render("t/foot.md", same, "de-de").html).toContain("Nichts hier ist Rechtsberatung.");
    expect(render("t/foot.md", same, "en-gb").html).toContain("Nothing here is legal advice.");
    // Only a line that is the marker: the word in running text is left alone.
    FILES["t/foot2.md"] = "# R\n\nSee the Footer component.\n";
    expect(render("t/foot2.md", same, "en").html).toContain("See the Footer component.");
  });
  it("uses the path when there is no heading", () => {
    FILES["t/nohead.md"] = "just text";
    expect(render("t/nohead.md", same, "en").title).toBe("t/nohead.md");
  });
  it("marks a row of links as actions, and rewrites links and images through route", () => {
    FILES["zz-a.md"] =
      "[one](INSTALL.md) [two](README.md)\n\n[solo](INSTALL.md) text ![bad](javascript:alert(1)) ![ok](https://example.test/a.png)";
    const { html } = render("zz-a.md", route, "en");
    expect(html).toContain('<p class="actions">');
    expect(html).toContain('href="/base/install/"');
    expect(html).toContain('src="#"');
    expect(html).toContain('src="https://example.test/a.png"');
    expect(html).not.toContain("javascript:");
    expect(html.match(/class="actions"/g)?.length).toBe(1);
  });
  it("renders task boxes, code blocks and tables the way the site needs", () => {
    FILES["t/b.md"] =
      "- [x] done\n- [ ] todo\n\n```rust extra\nlet a = 1 < 2;\n```\n\n```\nplain\n```\n\n| h1 | h2 |\n| --- | --- |\n| a | **b** |\n";
    const { html } = render("t/b.md", same, "en");
    expect(html).toContain('disabled checked aria-label="Done"');
    expect(html).toContain('disabled aria-label="Not done"');
    expect(html).toContain('<pre tabindex="0"><code class="language-rust">let a = 1 &lt; 2;');
    expect(html).toContain('<pre tabindex="0"><code>plain');
    expect(html).toContain('<div class="table-scroll" tabindex="0"><table><thead><tr><th>h1</th><th>h2</th></tr></thead>');
    expect(html).toContain("<td><strong>b</strong></td>");
  });
  it("leaves a list alone unless it is a readiness list on a path-to-production page", () => {
    FILES["t/l.md"] = "- **75%** **Name one.** more\n- plain item\n";
    expect(render("t/l.md", same, "en").html).toContain("<ul>");
    const lists: never[][] = [];
    expect(render("t/l.md", same, "en", lists).html).toContain("<ul>");
    expect(lists.length).toBe(0);
    FILES["t/l-empty.md"] = "-\n";
    expect(render("t/l-empty.md", same, "en", lists).html).toContain("<ul>");
    FILES["t/l-code.md"] = "- ```\n  code\n  ```\n";
    expect(render("t/l-code.md", same, "en", lists).html).toContain("<ul>");
  });
});

describe("renderSegments", () => {
  it("turns a readiness list into sliders' data, between the prose", () => {
    FILES["t/p.md"] = "# P\n\nBefore.\n\n- **75%** **First item.** its detail\n- **0%**  **Second.**\n\nAfter.\n";
    const { title, segments } = renderSegments("t/p.md", same, "en");
    expect(title).toBe("P");
    expect(segments.map((s) => s.kind)).toEqual(["html", "readiness", "html"]);
    const list = segments[1];
    expect(list?.kind === "readiness" && list.items.map((i) => [i.estimate, i.title])).toEqual([
      [75, "First item"],
      [0, "Second"],
    ]);
    // A page containing only a readiness list (no surrounding prose) omits empty HTML segments,
    // and an item whose bold name immediately follows the estimate handles the no-space token path.
    FILES["t/p-only.md"] = "- **50%**__Adjacent.__\n";
    const only = renderSegments("t/p-only.md", same, "en");
    expect(only.segments.map((s) => s.kind)).toEqual(["readiness"]);
    const onlyList = only.segments[0];
    expect(onlyList?.kind === "readiness" && onlyList.items[0]?.title).toBe("Adjacent");
  });
  it("refuses an estimate above 100%, a missing name, and a page with no list", () => {
    FILES["t/q1.md"] = "- **101%** **Too high.**\n";
    FILES["t/q2.md"] = "- **50%** nameless\n";
    FILES["t/q3.md"] = "# nothing\n\ntext\n";
    FILES["t/q4.md"] = "- **50%** extra **After text.**\n";
    expect(() => renderSegments("t/q1.md", same, "en")).toThrow(/above 100%/);
    expect(() => renderSegments("t/q2.md", same, "en")).toThrow(/no name in bold/);
    expect(() => renderSegments("t/q3.md", same, "en")).toThrow(/no readiness list/);
    expect(() => renderSegments("t/q4.md", same, "en")).toThrow(/no name in bold/);
  });
  it("renders the real path-to-production pages", () => {
    const first = docs.productions[0]!;
    expect(renderSegments(first.path, same, first.locale).segments.some((s) => s.kind === "readiness")).toBe(true);
  });
});

describe("sections whose directory is named in the locale's language", () => {
  it("finds a locale's page for a section by peer id, whatever the folder is called", () => {
    expect(sectionPath("en-001", "start")).toBe("locales/en-001/start/index.md");
    expect(sectionPath("de-de", "start")).toBe("locales/de-de/demo-tutorial/index.md");
    expect(sectionPath("ja-jp", "privacy")).toBe("locales/ja-jp/プライバシーに関するお知らせ/index.md");
    expect(sectionPath("xx-000", "for")).toBe("locales/xx-000/for/index.md");
  });
  it("puts a translated section directory back to its English name, so a link resolves to one route", () => {
    expect(canonicalRepoPath("locales/de-de/demo-tutorial/index.md")).toBe("locales/de-de/start/index.md");
    expect(canonicalRepoPath("locales/de-de/dokumentation-für-rollen")).toBe("locales/de-de/for");
    expect(canonicalRepoPath("locales/de-de/index.md")).toBe("locales/de-de/index.md");
    expect(canonicalRepoPath("locales/de-de/nicht-vorhanden/index.md")).toBe("locales/de-de/nicht-vorhanden/index.md");
    expect(canonicalRepoPath("locales/xx-000/start/index.md")).toBe("locales/xx-000/start/index.md");
    expect(canonicalRepoPath("docs/compare/index.md")).toBe("docs/compare/index.md");
    const route = (r: string) => r;
    expect(rewriteHref("locales/de-de/index.md", "demo-tutorial/index.md", route)).toBe("/de-de/start/");
    expect(rewriteHref("locales/ja-jp/index.md", "本番への道筋/index.md", route)).toBe("/ja-jp/path-to-production/");
  });
});

describe("the document pages, the tutorials among them (WPM-T751)", () => {
  const tutorials = DOC_PAGES.filter((d) => d.path.startsWith("docs/tutorials/"));
  it("has every document page in the copy, with a level-one heading for its title", () => {
    expect(tutorials.map((d) => d.slug)).toEqual(["tutorials", "first-hour", "evaluating-for-health-and-government", "family-bridges"]);
    for (const d of DOC_PAGES) {
      const { title, html } = render(d.path, same, "en-001");
      expect(title, d.path).not.toBe(d.path);
      expect(html, d.path).toContain("<h1");
    }
  });
  it("keeps a link between two tutorials on the site, and sends any other repository file to GitHub", () => {
    expect(rewriteHref("docs/tutorials/index.md", "first-hour.md", route)).toBe("/base/first-hour/");
    expect(rewriteHref("docs/tutorials/index.md", "evaluating-for-health-and-government.md", route)).toBe("/base/evaluating-for-health-and-government/");
    expect(rewriteHref("docs/tutorials/first-hour.md", "family-bridges.md", route)).toBe("/base/family-bridges/");
    expect(rewriteHref("index.md", "docs/tutorials/index.md", route)).toBe("/base/tutorials/");
    expect(rewriteHref("docs/tutorials/index.md", "../../locales/en-001/path-to-production/index.md", route)).toBe("/base/en-001/path-to-production/");
    expect(rewriteHref("docs/tutorials/index.md", "../../locales/en-001/start/index.md", route)).toBe("/base/en-001/start/");
    expect(rewriteHref("docs/tutorials/evaluating-for-health-and-government.md", "../../README.md#getting-help", route)).toBe("/base/readme/#getting-help");
    expect(rewriteHref("docs/tutorials/index.md", "../faq/index.md", route)).toBe("/base/faq/");
    expect(rewriteHref("docs/tutorials/index.md", "../uk-nhs/index.md", route)).toBe(`${REPO_URL}/blob/main/docs/uk-nhs/index.md`);
  });
  it("lists every tutorial on the tutorials page, and every link within a tutorial's own page names a heading there", () => {
    const index = render("docs/tutorials/index.md", same, "en-001").html;
    for (const d of tutorials.slice(1)) expect(index, d.slug).toContain(`href="/${d.slug}/"`);
    for (const d of tutorials) {
      const { html } = render(d.path, same, "en-001");
      const ids = new Set([...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]));
      for (const m of html.matchAll(/href="#([^"]+)"/g)) expect(ids.has(m[1]), `${d.path} #${m[1]}`).toBe(true);
    }
  });
  it("indexes each tutorial for the search and lists it in the site's own sitemap", fullSite, () => {
    const indexed = expectedDocs().map((d) => d.route);
    for (const d of tutorials) {
      expect(indexed).toContain(`/${d.slug}/`);
      expect(siteRoutes()).toContain(`/${d.slug}/`);
    }
  });
});

describe("the site's index and sitemaps", () => {
  it("indexes every page with plain text", fullSite, () => {
    const all = expectedDocs();
    expect(all.length).toBeGreaterThan(docs.briefs.length);
    const addresses = [...all.map((d) => d.route), ...BRIEF_LOCALES.map((l) => `/${l}/search/`)];
    expect(sitemapRoutes().sort()).toEqual(addresses.sort());
    expect(all[0]?.route).toBe("/docs/");
    for (const d of all) expect(d.text).not.toMatch(/<\/?(p|h[1-6]|div|pre|table|ul|li|a|code)[ >]/);
  });
  // WPM-T728: the index is served as one file per language with each text once, and has a size budget.
  it("serves the index as one file per language that together hold every page, in order", fullSite, () => {
    const packs = searchPacks();
    expect(searchPacks()).toBe(packs);
    // The page asks for exactly these files, so none may be missing and none may go unasked.
    expect(Object.keys(packs).sort()).toEqual([...SEARCH_LANGUAGES].sort());
    expect(unpackSearch(Object.values(packs))).toEqual(expectedDocs());
  });
  it("keeps the search index within its size budget, as GitHub Pages sends it", fullSite, () => {
    const sizes = Object.entries(searchPacks()).map(([l, pack]) => [l, gzipSync(JSON.stringify(pack)).length] as const);
    for (const [l, bytes] of sizes) expect(bytes, `/search-index/${l}.json`).toBeLessThan(SEARCH_BUDGET.file);
    expect(sizes.reduce((n, [, bytes]) => n + bytes, 0)).toBeLessThan(SEARCH_BUDGET.total);
    // The budget is a bound, not a licence: the single file this replaced was over 900,000 bytes.
    expect(SEARCH_BUDGET.total).toBeLessThan(700_000);
    // A text that several locales share is stored once: the files are well under the size of every page's text.
    const packed = Object.values(searchPacks()).reduce((n, pack) => n + Buffer.byteLength(JSON.stringify(pack)), 0);
    expect(packed).toBeLessThan(Buffer.byteLength(JSON.stringify(expectedDocs())) * 0.6);
  });
  it("lists the whole site, and one locale's pages", () => {
    const everything = sitemapRoutes();
    expect(everything[0]).toBe("/docs/");
    const one = sitemapRoutes("it-001");
    expect(one).toContain("/it-001/");
    expect(one).toContain("/it-001/search/");
    expect(one.every((r) => r.startsWith("/it-001/"))).toBe(true);
  });
  // WPM-T728: `/` shows `/en-001/` and names it as its canonical, so only `/en-001/` is listed; `/search/` likewise.
  it("lists canonical addresses only: not / or /search/, whose canonical pages are en-001's", () => {
    const all = [...siteRoutes(), ...BRIEF_LOCALES.flatMap((l) => sitemapRoutes(l))];
    for (const r of [...all, ...sitemapRoutes()]) expect(canonicalRoute(r), r).toBe(r);
    for (const twin of ["/", "/search/"]) {
      expect(all).not.toContain(twin);
      expect(sitemapRoutes("en-001")).toContain(canonicalRoute(twin));
      expect(all.filter((r) => r === canonicalRoute(twin)).length).toBe(1);
    }
    const xml = sitemapXml(siteRoutes(), "https://s.example");
    expect(xml).not.toContain("<loc>https://s.example/</loc>");
    expect(xml).not.toContain("<loc>https://s.example/search/</loc>");
    expect(xml).toContain("<loc>https://s.example/docs/</loc>");
  });
  it("writes a sitemap with encoded, escaped addresses", () => {
    const xml = sitemapXml(["/a/", "/ü&x/"], "https://s.example");
    expect(xml).toContain("<loc>https://s.example/a/</loc>");
    expect(xml).toContain("<loc>https://s.example/%C3%BC&amp;x/</loc>");
    expect(xml.startsWith('<?xml version="1.0" encoding="UTF-8"?>')).toBe(true);
  });
  // WPM-R310. The combined list must agree with all files in the sitemap index.
  it("indexes the site's own pages and one sitemap per locale", () => {
    const index = sitemapIndexXml("https://s.example");
    expect(index).toContain("<sitemapindex");
    expect(index).toContain("<loc>https://s.example/sitemap-site.xml</loc>");
    for (const l of BRIEF_LOCALES) expect(index).toContain(`<loc>https://s.example/${l}/sitemap.xml</loc>`);
    expect([...index.matchAll(/<sitemap>/g)].length).toBe(BRIEF_LOCALES.length + 1);
    // The site's own file holds no locale's page, and every page is in exactly one file.
    const own = siteRoutes();
    expect(own).toContain("/docs/");
    expect(own.some((r) => BRIEF_LOCALES.some((l) => r.startsWith(`/${l}/`)))).toBe(false);
    const all = [...own, ...BRIEF_LOCALES.flatMap((l) => sitemapRoutes(l))];
    expect(new Set(all).size).toBe(all.length);
    expect(sitemapRoutes().sort()).toEqual(all.sort());
  });
  it("lists each page's translations as hreflang alternates, with x-default, as the page's own head does", () => {
    const xml = sitemapXml(sitemapRoutes("cy-001"), "https://s.example", routeAlternates);
    expect(xml).toContain('xmlns:xhtml="http://www.w3.org/1999/xhtml"');
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="cy" href="https://s.example/cy-001/"/>');
    expect(xml).not.toMatch(/hreflang="[^"]*(?:001|oxendict)"/);
    // The Oxford English pages have no value of their own, so they name no translation, and none names them.
    expect(sitemapXml(sitemapRoutes("en-gb-oxendict"), "https://s.example", routeAlternates)).not.toContain("hreflang");
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="ja-jp" href="https://s.example/ja-jp/"/>');
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="x-default" href="https://s.example/en-001/"/>');
    // A translated role page lists the same page in every locale, by its peer id, and not a page of another name.
    const route = sitemapRoutes("cy-001").find((r) => r.startsWith("/cy-001/for/prif-swyddog-risg"))!;
    const alt = routeAlternates(route)!;
    expect(alt["ja-jp"]).toContain("/ja-jp/for/");
    expect(alt["ja-jp"]).not.toBe(route);
    // Every locale appears for every page that has a translation, so the set is complete.
    for (const r of ["/cy-001/", "/cy-001/start/", "/cy-001/path-to-production/", "/cy-001/privacy/", "/cy-001/search/"]) {
      expect(Object.keys(routeAlternates(r) ?? {}).sort()).toEqual([...BRIEF_LOCALES].sort());
    }
    expect(routeAlternates("/docs/")).toBeNull();
    expect(routeAlternates("/xx-001/start/")).toBeNull();
    expect(routeAlternates("/cy-001/not-a-page/")).toBeNull();
  });
  it("keeps every sitemap under the protocol's limits", () => {
    for (const l of BRIEF_LOCALES) {
      const routes = sitemapRoutes(l);
      const xml = sitemapXml(routes, "https://workforce-planning-management.github.io", routeAlternates);
      expect(routes.length, l).toBeLessThan(SITEMAP_LIMITS.urls);
      expect(Buffer.byteLength(xml), l).toBeLessThan(SITEMAP_LIMITS.bytes);
    }
    const site = sitemapXml(siteRoutes(), "https://workforce-planning-management.github.io");
    expect(siteRoutes().length).toBeLessThan(SITEMAP_LIMITS.urls);
    expect(Buffer.byteLength(site)).toBeLessThan(SITEMAP_LIMITS.bytes);
  });
  it("counts the documents, briefs and locales", () => {
    const c = counts();
    expect(c.briefs).toBe(docs.briefs.length);
    expect(c.locales).toBe(docs.lists.length);
    expect(c.documents).toBe(Object.keys(FILES).length);
  });
});

describe("a copy that disagrees with the site's locales fails at load", () => {
  for (const [field, message] of [
    ["lists", /has locales/],
    ["productions", /path to production/],
    ["privacies", /privacy notice/],
    ["homes", /has homes/],
  ] as const) {
    it(`${field}`, async () => {
      vi.resetModules();
      vi.doMock("../../src/content/docs.json", () => ({
        default: { ...docs, [field]: (docs[field] as unknown[]).slice(1) },
      }));
      await expect(import("../../src/lib/server/content.js")).rejects.toThrow(message);
      vi.doUnmock("../../src/content/docs.json");
      vi.resetModules();
    });
  }
});
