import type { RequestHandler } from "./$types";
import { siteRoutes, sitemapXml } from "#lib/server/content.js";
import { SITE_URL } from "#lib/site.js";

export const prerender = true;
export const trailingSlash = "never";

// The pages that belong to no locale: the site's own documents and comparisons.
export const GET: RequestHandler = () =>
  new Response(sitemapXml(siteRoutes(), SITE_URL), { headers: { "content-type": "application/xml" } });
