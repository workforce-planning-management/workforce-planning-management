// Pure Schema.org JSON-LD generator for the documentation site (WPM-R319, WPM-D265).
// Safe for both server prerendering and browser use; imports no `$app` or `$env` modules.
import { lexer } from "marked";
import { REPO_URL, SITE_URL } from "#lib/site.js";

export type FaqItem = { question: string; answer: string };

const AUTHOR_ID = "https://orcid.org/0009-0000-4681-282X";
const SOURCE_ID = `${SITE_URL}/#source`;
const SOFTWARE_ID = `${SITE_URL}/#software`;
const WEBSITE_ID = `${SITE_URL}/#website`;

const SOFTWARE_LICENSES = [
  "https://spdx.org/licenses/MIT.html",
  "https://spdx.org/licenses/Apache-2.0.html",
  "https://spdx.org/licenses/GPL-2.0-only.html",
  "https://spdx.org/licenses/GPL-3.0-only.html",
] as const;

const DOCS_LICENSE = "https://spdx.org/licenses/CC-BY-SA-4.0.html";

/** Convert a Markdown fragment (links, emphasis, code spans) into compact plain text. */
function plainText(markdown: string): string {
  return markdown
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/\*([^*]+)\*/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Extract Q&A items from FAQ Markdown (`### Question` headings followed by answer paragraphs).
 * Sections without `### ` headings (such as methodology notes) produce no items.
 */
export function extractFaqItems(markdown: string): FaqItem[] {
  const tokens = lexer(markdown);
  const items: FaqItem[] = [];
  let question: string | null = null;
  let answers: string[] = [];

  const flush = () => {
    if (question && answers.length > 0) {
      items.push({ question, answer: answers.join(" ") });
    }
    question = null;
    answers = [];
  };

  for (const token of tokens) {
    if (token.type === "heading" && token.depth === 3) {
      flush();
      question = plainText(token.text);
    } else if (token.type === "heading" && token.depth <= 2) {
      flush();
    } else if (question && token.type === "paragraph") {
      const text = plainText(token.text);
      if (text) answers.push(text);
    }
  }
  flush();
  return items;
}

export type PageJsonLdOptions = {
  canonicalPath: string;
  title: string;
  lang: string;
  brand: string;
  faq?: readonly FaqItem[];
};

/** Build the Schema.org JSON-LD `@graph` for one canonical page of the documentation site. */
export function buildPageJsonLd(opts: PageJsonLdOptions): Record<string, unknown> {
  const pageUrl = `${SITE_URL}${encodeURI(opts.canonicalPath)}`;
  const faq = opts.faq ?? [];
  const isFaq = faq.length > 0;

  const pageNode: Record<string, unknown> = {
    "@type": isFaq ? "FAQPage" : "WebPage",
    "@id": `${pageUrl}#webpage`,
    url: pageUrl,
    name: opts.title,
    inLanguage: opts.lang,
    isPartOf: { "@id": WEBSITE_ID },
    about: { "@id": SOFTWARE_ID },
  };

  if (isFaq) {
    pageNode.mainEntity = faq.map((item) => ({
      "@type": "Question",
      name: item.question,
      acceptedAnswer: {
        "@type": "Answer",
        text: item.answer,
      },
    }));
  }

  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "Person",
        "@id": AUTHOR_ID,
        name: "Joel Parker Henderson",
        url: "https://joelparkerhenderson.com",
      },
      {
        "@type": "SoftwareSourceCode",
        "@id": SOURCE_ID,
        name: "Workforce Planning Management",
        codeRepository: REPO_URL,
        programmingLanguage: ["Rust", "TypeScript", "Svelte", "SQL", "Swift", "Kotlin"],
        license: [...SOFTWARE_LICENSES],
        author: { "@id": AUTHOR_ID },
      },
      {
        "@type": "SoftwareApplication",
        "@id": SOFTWARE_ID,
        name: "Workforce Planning Management",
        applicationCategory: "BusinessApplication",
        operatingSystem: "Linux, macOS, Web, iOS, Android",
        isAccessibleForFree: true,
        description:
          "Open-source workforce planning and human-resources demonstration software using synthetic data only; not yet ready for production use.",
        url: `${SITE_URL}/en-001/`,
        downloadUrl: REPO_URL,
        author: { "@id": AUTHOR_ID },
      },
      {
        "@type": "WebSite",
        "@id": WEBSITE_ID,
        url: `${SITE_URL}/`,
        name: opts.brand,
        license: DOCS_LICENSE,
        about: [{ "@id": SOFTWARE_ID }, { "@id": SOURCE_ID }],
        potentialAction: {
          "@type": "SearchAction",
          target: {
            "@type": "EntryPoint",
            urlTemplate: `${SITE_URL}/search/?q={search_term_string}`,
          },
          "query-input": "required name=search_term_string",
        },
      },
      pageNode,
    ],
  };
}

/** Serialize JSON-LD as a `<script type="application/ld+json">` element, escaping `<` so text cannot close the tag. */
export function serializeJsonLdScript(doc: Record<string, unknown>): string {
  const json = JSON.stringify(doc).replace(/</g, "\\u003c");
  return `<script type="application/ld+json">${json}</script>`;
}
