import { describe, expect, it } from "vitest";
import { buildPageJsonLd, extractFaqItems, serializeJsonLdScript } from "../../src/lib/jsonld.js";
import { source } from "../../src/lib/server/content.js";
import { REPO_URL, SITE_URL } from "../../src/lib/site.js";

describe("extractFaqItems", () => {
  it("extracts Q&A pairs from level-three headings and strips Markdown formatting", () => {
    const md = [
      "# Sample FAQ",
      "",
      "Intro paragraph ignored.",
      "",
      "## Section one",
      "",
      "### First question?",
      "",
      "See [the guide](../guide.md), `cmd`, **bold**, and *italic*.",
      "",
      "Second paragraph of the answer.",
      "",
      "### Empty question ignored",
      "",
      "## Trailing section without questions",
      "",
      "Methodology note ignored.",
    ].join("\n");

    expect(extractFaqItems(md)).toEqual([
      {
        question: "First question?",
        answer: "See the guide, cmd, bold, and italic. Second paragraph of the answer.",
      },
    ]);
  });

  it("extracts all 22 Q&A pairs from docs/faq/index.md", () => {
    const items = extractFaqItems(source("docs/faq/index.md"));
    expect(items).toHaveLength(22);
    expect(items[0]?.question).toBe("Where do I sign in to try WPM?");
    expect(items[0]?.answer).toContain("make run-demo-service");
    expect(items[21]?.question).toBe("A page refuses access or a figure looks wrong. Where do I go?");
    for (const item of items) {
      expect(item.question.length).toBeGreaterThan(0);
      expect(item.answer.length).toBeGreaterThan(0);
    }
  });
});

describe("buildPageJsonLd", () => {
  it("builds a WebPage graph with honest demo metadata, licenses, SearchAction, and author ORCID", () => {
    const doc = buildPageJsonLd({
      canonicalPath: "/en-001/",
      title: "Workforce Planning Management",
      lang: "en-001",
      brand: "Workforce Planning Management",
    });
    expect(doc["@context"]).toBe("https://schema.org");
    const graph = doc["@graph"] as Record<string, unknown>[];
    expect(graph).toHaveLength(5);

    const person = graph.find((n) => n["@type"] === "Person")!;
    expect(person["@id"]).toBe("https://orcid.org/0009-0000-4681-282X");
    expect(person.name).toBe("Joel Parker Henderson");

    const sourceNode = graph.find((n) => n["@type"] === "SoftwareSourceCode")!;
    expect(sourceNode.codeRepository).toBe(REPO_URL);
    expect(sourceNode.license).toEqual([
      "https://spdx.org/licenses/MIT.html",
      "https://spdx.org/licenses/Apache-2.0.html",
      "https://spdx.org/licenses/GPL-2.0-only.html",
      "https://spdx.org/licenses/GPL-3.0-only.html",
    ]);

    const app = graph.find((n) => n["@type"] === "SoftwareApplication")!;
    expect(app.description).toContain("demonstration software");
    expect(app.description).toContain("not yet ready for production use");

    const site = graph.find((n) => n["@type"] === "WebSite")!;
    expect(site.license).toBe("https://spdx.org/licenses/CC-BY-SA-4.0.html");
    const action = site.potentialAction as Record<string, unknown>;
    expect(action["@type"]).toBe("SearchAction");
    expect((action.target as Record<string, unknown>).urlTemplate).toBe(`${SITE_URL}/search/?q={search_term_string}`);

    const page = graph.find((n) => n["@type"] === "WebPage")!;
    expect(page.url).toBe(`${SITE_URL}/en-001/`);
    expect(page.inLanguage).toBe("en-001");
    expect(page.mainEntity).toBeUndefined();
  });

  it("builds an FAQPage graph with mainEntity questions when FAQ items are provided", () => {
    const doc = buildPageJsonLd({
      canonicalPath: "/faq/",
      title: "Workforce Planning Management FAQ",
      lang: "en",
      brand: "Workforce Planning Management",
      faq: [{ question: "Is this production software?", answer: "No, it is demonstration software." }],
    });
    const graph = doc["@graph"] as Record<string, unknown>[];
    const page = graph.find((n) => n["@type"] === "FAQPage")!;
    expect(page.url).toBe(`${SITE_URL}/faq/`);
    expect(page.mainEntity).toEqual([
      {
        "@type": "Question",
        name: "Is this production software?",
        acceptedAnswer: {
          "@type": "Answer",
          text: "No, it is demonstration software.",
        },
      },
    ]);
  });
});

describe("serializeJsonLdScript", () => {
  it("wraps JSON-LD in a data script block and escapes '<' so text cannot close the tag", () => {
    const html = serializeJsonLdScript({ "@context": "https://schema.org", name: "</script><script>alert(1)" });
    expect(html.startsWith('<script type="application/ld+json">')).toBe(true);
    expect(html.endsWith("</script>")).toBe(true);
    expect(html).not.toContain("</script><script>");
    expect(html).toContain("\\u003c/script>");
    const inner = html.slice('<script type="application/ld+json">'.length, -"</script>".length);
    expect(JSON.parse(inner).name).toBe("</script><script>alert(1)");
  });
});
