<script lang="ts">
  import "../app.css";
  import type { Snippet } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import type { ComponentProps } from "svelte";
  import PickerBar from "@lilydesignsystem/svelte-picker-bar";
  import { href } from "#lib/href.js";
  import { THEMES, THEME_LABELS } from "#lib/themes.js";
  import { formatInteger } from "#lib/locale-format.js";
  import { fill, ui } from "#lib/i18n.js";
  import { buildPageJsonLd, serializeJsonLdScript } from "#lib/jsonld.js";
  import {
    DEFAULT_BRIEF_LOCALE,
    DOC_PAGES,
    LOCALE_LABELS,
    REPO_URL,
    ROOT_HOME_LOCALE,
    SITE_LOCALE,
    SITE_URL,
    canonicalRoute,
    hasHome,
    isBriefLocale,
    localeLanding,
    isRtl,
    pickerLocales,
  } from "#lib/site.js";
  import type { LayoutProps } from "./$types";

  // The WPM UI's storage keys, so the choices read the same way (each origin keeps its own). The theme is kept twice:
  // in localStorage and in a first-party cookie, so either one alone brings it back (WPM-R253). Both are written only
  // when the reader chooses, never on a first visit; the privacy notice (/<locale>/privacy/) names each one.
  const THEME_KEY = "mxi.wpm.theme";
  const THEME_COOKIE = "wpm-theme";
  const TEXT_SIZE_KEY = "mxi.wpm.text-size";

  // TextSizePicker 0.3.2 writes its storage key when it first applies a size as well as when the reader picks one, so
  // a first visit would keep "normal". The site keeps a text size only when the reader chooses (WPM-R253), so it
  // reads the key itself as the picker's starting size (which the picker reads once) and writes it on every apply
  // after the first, which is the start, not a choice.
  function keptTextSize(sizes: Record<string, string>): string {
    if (typeof window === "undefined") return "normal";
    try {
      const kept = localStorage.getItem(TEXT_SIZE_KEY) ?? "";
      return Object.hasOwn(sizes, kept) ? kept : "normal";
    } catch {
      return "normal";
    }
  }
  let textSizeStarted = false;
  function keepTextSize(size: string) {
    if (!textSizeStarted) {
      textSizeStarted = true;
      return;
    }
    try {
      localStorage.setItem(TEXT_SIZE_KEY, size);
    } catch {
      // A browser that refuses storage keeps the size for this page only.
    }
  }

  let { data, children }: LayoutProps & { children: Snippet } = $props();

  // The role-brief locale of this page (null on the English documents).
  const locale = $derived(page.data.locale ?? null);
  const dir = $derived(locale && isRtl(locale) ? "rtl" : "ltr");
  const alternates = $derived(page.data.alternates ?? {});
  const pickable = $derived(pickerLocales(locale));
  // The site's own words, in the language of the page's locale (`ui`, English where there is no catalogue yet).
  const s = $derived(ui(locale));

  // Keep <html lang dir> in step on client-side navigation; the prerendered HTML already carries them
  // (hooks.server.ts).
  $effect(() => {
    document.documentElement.lang = locale ?? "en";
    document.documentElement.dir = dir;
  });

  // The locale switcher opens the same page in the chosen locale: the brief with the same `.locale-peer-id`, or the
  // locale's list. A page with no translation of itself (the English documents) opens the locale's home, or its list
  // where it has no home yet. The search page keeps the query. The picker also reports the locale it starts on, which
  // is this page's own: nothing to do then.
  function switchLocale(code: string) {
    if (!isBriefLocale(code) || code === (locale ?? SITE_LOCALE)) return;
    void goto(`${href(alternates[code] ?? localeLanding(code))}${page.url.search}`);
  }

  const home = $derived(locale && hasHome(locale) ? `/${locale}/` : "/");
  // The privacy notice in the page's locale, or in English on the English documents (WPM-R253).
  const privacyRoute = $derived(`/${locale ?? ROOT_HOME_LOCALE}/privacy/`);
  const nav = $derived([
    { label: s.nav.start, route: `/${locale && hasHome(locale) ? locale : ROOT_HOME_LOCALE}/start/` },
    { label: s.nav.tutorials, route: "/tutorials/" },
    { label: s.nav.briefs, route: `/${locale ?? DEFAULT_BRIEF_LOCALE}/for/` },
    { label: s.nav.compare, route: "/compare/" },
    { label: s.nav.docs, route: "/docs/" },
  ]);
  // The header names only the few places a newcomer wants (the tutorials among them, WPM-T751); the pages picker lists them all.
  const allPages = $derived([
    ...nav,
    { label: s.nav.production, route: `/${locale ?? ROOT_HOME_LOCALE}/path-to-production/` },
    { label: s.nav.privacy, route: privacyRoute },
    ...DOC_PAGES.filter((d) => d.key !== "docs" && d.key !== "tutorials").map((d) => ({ label: s.nav[d.key], route: `/${d.slug}/` })),
  ]);
  function current(route: string): boolean {
    if (route.endsWith("/for/")) return /\/for\//.test(page.url.pathname);
    if (route === "/compare/") return /\/compare\//.test(page.url.pathname);
    if (route.endsWith("/start/")) return /\/start\/$/.test(page.url.pathname);
    if (route.endsWith("/path-to-production/")) return /\/path-to-production\/$/.test(page.url.pathname);
    if (route.endsWith("/privacy/")) return /\/privacy\/$/.test(page.url.pathname);
    return page.url.pathname === new URL(href(route), page.url.href).pathname;
  }

  const links = $derived(
    allPages.map((item) => ({ id: item.route, label: item.label, href: href(item.route), current: current(item.route) })),
  );

  // The bar sends `<action>?<query>`; /search/ reads `?q=`, so a result page has an address worth sharing.
  function searchTo(destination: string) {
    const query = decodeURIComponent(destination.split("?")[1] ?? "");
    void goto(`${href(locale ? `/${locale}/search/` : "/search/")}?q=${encodeURIComponent(query)}`);
  }

  // The destinations the picker bar spec names, as the WPM UI builds them; Lily ships no third-party URLs. SharePicker
  // uses the browser's share sheet instead wherever there is one.
  type ShareTarget = NonNullable<ComponentProps<typeof PickerBar>["shareTargets"]>[number];
  const shareTargets: ShareTarget[] = $derived([
    {
      id: "email",
      label: s.share.email,
      href: (url, title) => `mailto:?subject=${encodeURIComponent(title)}&body=${encodeURIComponent(url)}`,
      newTab: false,
    },
    {
      id: "linkedin",
      label: s.share.linkedin,
      href: (url) => `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(url)}`,
    },
    {
      id: "reddit",
      label: s.share.reddit,
      href: (url, title) =>
        `https://www.reddit.com/submit?url=${encodeURIComponent(url)}&title=${encodeURIComponent(title)}`,
    },
    {
      id: "bluesky",
      label: s.share.bluesky,
      href: (url, title) => `https://bsky.app/intent/compose?text=${encodeURIComponent(`${title} ${url}`)}`,
    },
    {
      id: "mastodon",
      label: s.share.mastodon,
      href: (url, title) =>
        `https://mastodonshare.com/?text=${encodeURIComponent(title)}&url=${encodeURIComponent(url)}`,
    },
  ]);
  const pageTitle = $derived(page.data.title ?? s.brand);

  // Isolated, because in a right-to-left sentence the closing slash would otherwise jump to the far end of the name.
  const SITE_DIRECTORY = `${String.fromCodePoint(0x2066)}workforce-planning-management.github.io/${String.fromCodePoint(0x2069)}`;

  const themesUrl = $derived(`${href("/")}assets/themes/`.replace(/\/{2,}assets/, "/assets"));
  // The canonical address (`canonicalRoute`, WPM-T728). The not-found page has none: GitHub Pages serves it at
  // whatever address was asked for. An address in a link is percent-encoded, as the canonical and the sitemaps are.
  const canonicalPath = $derived(
    !page.route.id || page.route.id === "/404" || page.url.pathname.endsWith("/404.html")
      ? null
      : canonicalRoute(page.url.pathname),
  );
  const jsonLdScript = $derived(
    canonicalPath
      ? serializeJsonLdScript(
          buildPageJsonLd({
            canonicalPath,
            title: pageTitle,
            lang: locale ?? "en",
            brand: s.brand,
            faq: page.data.faq,
          }),
        )
      : null,
  );
</script>

<svelte:head>
  {#if canonicalPath}
    <link rel="canonical" href={`${SITE_URL}${canonicalPath}`} />
  {/if}
  {#if jsonLdScript}
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    {@html jsonLdScript}
  {/if}
  {#each Object.entries(alternates) as [l, route] (l)}
    {#if route}
      <link rel="alternate" hreflang={l} href={`${SITE_URL}${encodeURI(route)}`} />
    {/if}
  {/each}
  {#if alternates[ROOT_HOME_LOCALE]}
    <link rel="alternate" hreflang="x-default" href={`${SITE_URL}${encodeURI(alternates[ROOT_HOME_LOCALE])}`} />
  {/if}
</svelte:head>

<a class="skip" href="#main" lang={s.locale}>{s.skip}</a>
<header class="site-header" lang={s.locale} {dir}>
  <a class="brand" href={href(home)}>{s.brand}</a>
  <nav aria-label={s.siteNav}>
    <ul>
      {#each nav as item (item.route)}
        <li>
          <a href={href(item.route)} aria-current={current(item.route) ? "page" : undefined}>{item.label}</a>
        </li>
      {/each}
    </ul>
  </nav>
  <div class="pickers">
    <PickerBar
      {links}
      linkProps={{ navigate: (to: string) => void goto(to) }}
      searchProps={{ navigate: searchTo }}
      messages={{
        link: s.pickers.pages,
        search: s.pickers.search,
        searchInput: s.pickers.searchInput,
        searchSubmit: s.pickers.searchSubmit,
        theme: s.pickers.theme,
        locale: s.pickers.language,
        textSize: s.pickers.textSize,
        share: s.pickers.share,
      }}
      {themesUrl}
      themes={THEMES}
      themeProps={{ themeLabels: THEME_LABELS, sortThemes: false, storageKey: THEME_KEY, cookieName: THEME_COOKIE, detectFromSystem: true, defaultValue: "light" }}
      locales={pickable}
      localeProps={{
        value: locale ?? SITE_LOCALE,
        localeLabels: LOCALE_LABELS,
        applyDir: false,
        onChange: switchLocale,
      }}
      textSizeProps={{ defaultValue: keptTextSize(s.textSizes), sizeLabels: s.textSizes, onChange: keepTextSize }}
      {shareTargets}
      shareProps={{
        title: pageTitle,
        copyLabel: s.share.copy,
        copiedLabel: s.share.copied,
        copyFailedLabel: s.share.copyFailed,
      }}
    />
  </div>
</header>

<main id="main" tabindex="-1">{@render children()}</main>

<footer class="site-footer" lang={s.locale} dir={isRtl(s.locale) ? "rtl" : "ltr"}>
  <p>
    {s.footer.builtFrom} <a href={REPO_URL}>{s.footer.repository}</a>:
    <span data-testid="site-counts"
      >{fill(s.footer.counts, {
        documents: formatInteger(data.counts.documents, s.locale),
        briefs: formatInteger(data.counts.briefs, s.locale),
        locales: formatInteger(data.counts.locales, s.locale),
      })}</span
    >{s.footer.countsEnd}
    {s.footer.notice}
    {fill(s.footer.export, { directory: SITE_DIRECTORY, tool: "git subtree" })}
    <a href={href(privacyRoute)} data-testid="privacy-link">{s.nav.privacy}</a>
  </p>
</footer>

<style>
  /* The wrapper div in app.html: a class, not an inline style, for the CSP. */
  :global(.app-root) {
    display: contents;
  }
  .skip {
    position: absolute;
    inset-inline-start: 0.5rem;
    inset-block-start: -3rem;
    padding: 0.5rem 0.75rem;
    background: var(--accent-fill);
    color: var(--accent-fg);
    border-radius: var(--radius);
    z-index: 50;
  }
  .skip:focus {
    inset-block-start: 0.5rem;
  }
  .site-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.25rem;
    padding: 0.75rem 1.25rem;
    border-block-end: 1px solid var(--line);
    background: var(--panel);
  }
  .brand {
    font-weight: 700;
    color: var(--ink);
  }
  nav ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1rem;
    list-style: none;
    margin: 0;
    padding: 0;
  }
  nav a {
    display: inline-block;
    min-height: 24px;
    padding-block: 0.125rem;
  }
  nav a[aria-current="page"] {
    font-weight: 700;
    text-decoration: underline;
  }
  /* The Lily picker bar: the theme stylesheet styles the buttons and places each popup; as in the WPM UI, this only
     lines the buttons up and sizes the popups so they stay inside the screen. */
  .pickers {
    margin-inline-start: auto;
    position: relative;
  }
  .pickers :global(.picker-bar) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.375rem;
  }
  .pickers :global(:is(.link-picker, .search-picker, .theme-picker, .locale-picker, .text-size-picker, .share-picker)) {
    display: inline-flex;
    align-items: center;
  }
  .pickers
    :global(
      :is(
        .link-picker-button,
        .search-picker-button,
        .theme-picker-button,
        .locale-picker-button,
        .text-size-picker-button,
        .share-picker-button
      )
    ) {
    box-sizing: border-box;
    width: 2.5rem;
    height: 2.5rem;
    margin: 0;
  }
  /* Hover inverts the button, from the theme's own text and panel colours, so it reads in every theme. */
  .pickers
    :global(
      :is(
        .link-picker-button,
        .search-picker-button,
        .theme-picker-button,
        .locale-picker-button,
        .text-size-picker-button,
        .share-picker-button
      ):hover
    ) {
    background: var(--ink);
    color: var(--panel);
  }
  .pickers
    :global(
      :is(
        .link-picker-list,
        .search-picker-panel,
        .theme-picker-list,
        .locale-picker-list,
        .text-size-picker-list,
        .share-picker-list
      )
    ) {
    z-index: 40;
    box-sizing: border-box;
    min-width: 0;
    width: max-content;
    max-width: calc(100vw - 2rem);
    max-height: 70vh;
    overflow-y: auto;
  }
  /* A long name (the NHS themes) wraps inside a popup at phone width instead of running out of it. */
  .pickers :global(:is(.theme-picker-option, .locale-picker-option, .text-size-picker-option)) {
    overflow-wrap: anywhere;
  }
  /* The share button's icon is an arrow pointing forward (Lily draws it pointing right); on a right-to-left page
     forward is to the left, as in the WPM UI (WPM-T377). */
  :global(:root[dir="rtl"] .share-picker-icon) {
    transform: scaleX(-1);
  }
  /* SharePicker always renders its live region: visually hidden, not display: none, which would silence it. Left in
     flow, it knocks the share button out of line with the others. */
  .pickers :global(.share-picker-status) {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
  /* The pickers' hover tooltips, as in the WPM UI: out of flow under the bar, so a hover never widens a picker's box
     and moves the button from under the pointer; never a click target. */
  .pickers :global([class$="-picker-tooltip"]) {
    position: absolute;
    inset-inline-end: 0;
    inset-block-start: 100%;
    z-index: 50;
    pointer-events: none;
    white-space: normal;
    padding: 0.25rem 0.75rem;
    font-size: 0.875rem;
    border-radius: 0.25rem;
    background: var(--ink);
    color: var(--panel);
    min-width: fit-content;
    overflow: visible;
  }
  main {
    max-width: 60rem;
    margin-inline: auto;
    padding: 1.5rem 1.25rem 3rem;
  }
  main:focus {
    outline: none;
  }
  .site-footer {
    max-width: 60rem;
    margin-inline: auto;
    padding: 1rem 1.25rem 2rem;
    border-block-start: 1px solid var(--line);
    color: var(--muted);
    font-size: 0.875rem;
  }
</style>
