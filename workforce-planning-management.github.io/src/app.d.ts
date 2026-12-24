// See https://svelte.dev/docs/kit/types#app
declare global {
  namespace App {
    interface PageData {
      /** The page title, also used in <title>. */
      title?: string;
      /** What the page is about, in its own language, for `<meta name="description">`. */
      description?: string;
      /** The role-brief locale of the page, when it has one. */
      locale?: import("#lib/site.js").BriefLocale;
      /** The same page in each brief locale (locale → site route), for the locale switcher. */
      alternates?: Partial<Record<import("#lib/site.js").BriefLocale, string>>;
      /** Extracted FAQ Q&A pairs for `FAQPage` JSON-LD on `/faq/`. */
      faq?: readonly import("#lib/jsonld.js").FaqItem[];
    }
  }
}

export {};
