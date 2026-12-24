import { error } from "@sveltejs/kit";
import type { EntryGenerator, PageServerLoad } from "./$types";
import { DOC_PAGES, SITE_LOCALE } from "#lib/site.js";
import { render, source } from "#lib/server/content.js";
import { extractFaqItems } from "#lib/jsonld.js";
import { href } from "#lib/href.js";

export const entries: EntryGenerator = () =>
  DOC_PAGES.map((d) => ({ slug: d.slug }));

export const load: PageServerLoad = ({ params }) => {
  const doc = DOC_PAGES.find((d) => d.slug === params.slug);
  if (!doc) error(404, "Not found");
  const { title, html, description } = render(doc.path, href, SITE_LOCALE);
  if (doc.path === "docs/faq/index.md") {
    return { title, description, html, path: doc.path, faq: extractFaqItems(source(doc.path)) };
  }
  return { title, description, html, path: doc.path };
};
