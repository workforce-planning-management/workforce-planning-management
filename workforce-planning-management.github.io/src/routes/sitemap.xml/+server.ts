import type { RequestHandler } from "./$types";
import { sitemapIndexXml } from "#lib/server/content.js";
import { SITE_URL } from "#lib/site.js";

export const prerender = true;
export const trailingSlash = "never";

// The index (WPM-R309's sibling for search engines): the site's own pages, then one sitemap per locale.
export const GET: RequestHandler = () =>
  new Response(sitemapIndexXml(SITE_URL), { headers: { "content-type": "application/xml" } });
