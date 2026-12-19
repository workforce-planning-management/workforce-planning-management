import { describe, expect, it } from "vitest";
import { SEARCH_LANGUAGES, packSearch, search, searchLanguage, searchLoaded, searchTerms, unpackSearch, type SearchDoc } from "../../src/lib/search.js";
import { BRIEF_LOCALES } from "../../src/lib/site.js";

const doc = (route: string, title: string, text: string, locale = "en"): SearchDoc => ({ route, title, text, locale });

describe("searchTerms", () => {
  it("folds case and compatibility forms, and splits on any whitespace", () => {
    expect(searchTerms("  Ｆoo\tBAR\nbaz ")).toEqual(["foo", "bar", "baz"]);
  });
  it("has no words for a query of spaces", () => {
    expect(searchTerms("   ")).toEqual([]);
  });
});

describe("search", () => {
  const docs = [
    doc("/a/", "Install", "Run the installer. The installer needs a database."),
    doc("/b/", "Database", "A database holds the data. Install it first."),
    doc("/c/", "Other", "Nothing relevant here."),
  ];

  it("returns nothing for an empty query", () => {
    expect(search(docs, "  ")).toEqual([]);
  });

  it("requires every word, in the title or the text", () => {
    expect(search(docs, "install database").map((h) => h.route)).toEqual(["/a/", "/b/"]);
    expect(search(docs, "install zebra")).toEqual([]);
  });

  it("ranks a title match first, then the page with more matches", () => {
    expect(search(docs, "install").map((h) => h.route)).toEqual(["/a/", "/b/"]);
    const more = [doc("/x/", "X", "cat"), doc("/y/", "Y", "cat cat cat")];
    expect(search(more, "cat").map((h) => h.route)).toEqual(["/y/", "/x/"]);
  });

  it("keeps the index order for ties", () => {
    const tie = [doc("/1/", "T", "word"), doc("/2/", "T", "word")];
    expect(search(tie, "word").map((h) => h.route)).toEqual(["/1/", "/2/"]);
  });

  it("matches a title-only word and gives a snippet from the start", () => {
    const [hit] = search([doc("/t/", "Zebra", "plain text")], "zebra");
    expect(hit).toEqual({ route: "/t/", title: "Zebra", locale: "en", snippet: "plain text" });
  });

  it("cuts the snippet with an ellipsis on each side that was cut", () => {
    const text = `${"a ".repeat(100)}needle${" b".repeat(100)}`;
    const [hit] = search([doc("/s/", "S", text)], "needle");
    expect(hit?.snippet.startsWith("… ")).toBe(true);
    expect(hit?.snippet.endsWith(" …")).toBe(true);
    expect(hit?.snippet).toContain("needle");
  });

  it("cuts only the end when the match is near the start", () => {
    const [hit] = search([doc("/s/", "S", `needle ${"b ".repeat(200)}`)], "needle");
    expect(hit?.snippet.startsWith("…")).toBe(false);
    expect(hit?.snippet.endsWith(" …")).toBe(true);
  });
});

// WPM-T728: the index is one file per language, each text once.
describe("the index files", () => {
  const docs = [
    doc("/install/", "Install", "Run the installer."),
    doc("/cy-001/", "Hafan", "risg a chynllun", "cy-001"),
    doc("/en-001/", "Home", "risk and plan", "en-001"),
    doc("/cy-gb/", "Hafan", "risg a chynllun", "cy-gb"),
    doc("/en-us/", "Home", "risk and plan, in color", "en-us"),
    doc("/cy-001/for/", "Risg", "rhestr", "cy-001"),
  ];

  it("names a locale's file by its language, and the English documents' as English", () => {
    expect(searchLanguage("cy-001")).toBe("cy");
    expect(searchLanguage("en-gb-oxendict")).toBe("en");
    expect(searchLanguage("ZH-tw")).toBe("zh");
    expect(searchLanguage("en")).toBe("en");
    expect(searchLanguage(null)).toBe("en");
  });

  it("has English first and one file for each language of the locales", () => {
    expect(SEARCH_LANGUAGES[0]).toBe("en");
    expect(new Set(SEARCH_LANGUAGES).size).toBe(SEARCH_LANGUAGES.length);
    for (const l of BRIEF_LOCALES) expect(SEARCH_LANGUAGES).toContain(searchLanguage(l));
  });

  it("stores a text once, with every page that shows it", () => {
    const packs = packSearch(docs);
    expect(Object.keys(packs)).toEqual(["en", "cy"]);
    expect(packs.cy).toEqual([
      ["Hafan", "risg a chynllun", [["/cy-001/", "cy-001", 1], ["/cy-gb/", "cy-gb", 3]]],
      ["Risg", "rhestr", [["/cy-001/for/", "cy-001", 5]]],
    ]);
    // Two English pages with different words are two entries.
    expect(packs.en?.length).toBe(3);
  });

  it("gives back every page, in the index's order, whatever the order of the files", () => {
    const packs = packSearch(docs);
    expect(unpackSearch([packs.cy!, packs.en!])).toEqual(docs);
    expect(unpackSearch([packs.en!])).toEqual(docs.filter((d) => d.locale.startsWith("en")));
    expect(unpackSearch([])).toEqual([]);
  });

  it("lists the reader's own language first, then the others, and waits for neither", () => {
    const packs = packSearch(docs);
    // "risg" is in a Welsh title and two Welsh texts; nothing English holds it.
    expect(searchLoaded(packs, "cy", "risg").map((h) => h.route)).toEqual(["/cy-001/for/", "/cy-001/", "/cy-gb/"]);
    expect(searchLoaded(packs, "en", "risg").map((h) => h.route)).toEqual(["/cy-001/for/", "/cy-001/", "/cy-gb/"]);
    // No Welsh page holds "risk": from a Welsh page the English pages follow an empty Welsh list.
    expect(searchLoaded(packs, "cy", "risk").map((h) => h.route)).toEqual(["/en-001/", "/en-us/"]);
    // Only the reader's file has arrived: its hits are there already.
    expect(searchLoaded({ cy: packs.cy! }, "cy", "risg").length).toBe(3);
    // Only another language's file has arrived, or none.
    expect(searchLoaded({ en: packs.en! }, "cy", "risk").map((h) => h.route)).toEqual(["/en-001/", "/en-us/"]);
    expect(searchLoaded({}, "cy", "risg")).toEqual([]);
  });

  it("puts the reader's language above a better match in another", () => {
    const mixed = packSearch([doc("/en-001/", "Risk", "risk risk risk", "en-001"), doc("/de-001/", "Start", "risk", "de-001")]);
    expect(searchLoaded(mixed, "de", "risk").map((h) => h.route)).toEqual(["/de-001/", "/en-001/"]);
    expect(searchLoaded(mixed, "en", "risk").map((h) => h.route)).toEqual(["/en-001/", "/de-001/"]);
  });
});
