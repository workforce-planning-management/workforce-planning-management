<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { goto, invalidateAll } from "$app/navigation";
  import {
    i18n,
    isRtl,
    l,
    t,
    tf,
    splitLocale,
    localePath,
    normaliseLocale,
    LOCALES,
    LOCALE_LABELS,
  } from "#lib/i18n.svelte.js";
  import PickerBar from "@lilydesignsystem/svelte-picker-bar";
  import { THEMES, THEME_LABELS } from "#lib/themes.js";
  import type { ComponentProps } from "svelte";
  import { stepAt } from "#lib/demoTour.js";
  import { Drawer } from "@lilydesignsystem/svelte-headless";
  import { privacyNoticeUrl } from "#lib/help.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { actions } from "#lib/api/client.js";

  let { children } = $props();

  // A change that takes more than a moment says so, whichever form sent it; pressing again meanwhile sends nothing (WPM-T778).
  const SAYS_AFTER_MS = 400;
  let slow = $state(false);
  $effect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = actions.watch((running) => {
      if (running === 0) {
        clearTimeout(timer);
        timer = undefined;
        slow = false;
      } else timer ??= setTimeout(() => (slow = true), SAYS_AFTER_MS);
    });
    return () => {
      stop();
      clearTimeout(timer);
    };
  });

  // Left nav drawer (hamburger menu): the section links used to sit in
  // the header itself; moved into a drawer to keep the header from
  // wrapping to a second line at anything narrower than a wide desktop.
  let navOpen = $state(false);
  let hamburgerButton: HTMLButtonElement | undefined = $state();
  let drawerNav: HTMLElement | undefined = $state();
  let mainElement: HTMLElement | undefined = $state();

  // The skip link (WPM-T724, WCAG 2.4.1): the first thing the Tab key reaches on every page. It moves focus to the main
  // landmark itself, past the header and its pickers, without adding a fragment to the address.
  function skipToMain(event: MouseEvent) {
    event.preventDefault();
    mainElement?.focus();
    mainElement?.scrollIntoView();
  }

  const NAV_LINKS = [
    ["/workers", "nav.workers"],
    ["/movements", "nav.movements"],
    ["/ceo", "nav.ceo"],
    ["/announcements", "nav.announcements"],
    ["/directory", "nav.directory"],
    ["/pay-scales", "nav.payScales"],
    ["/pay-range", "nav.payRange"],
    ["/pay-gap", "nav.payGap"],
    ["/pay-information", "nav.payInformation"],
    ["/ai-register", "nav.aiRegister"],
    ["/statutory-defaults", "nav.statutoryDefaults"],
    ["/mandatory-learning", "nav.mandatoryLearning"],
    ["/coverage-evidence", "nav.coverageEvidence"],
    ["/injury-records", "nav.injuryRecords"],
    ["/qualifications", "nav.qualifications"],
    ["/bargaining", "nav.bargaining"],
    ["/consultations", "nav.consultations"],
    ["/decision-gates", "nav.decisionGates"],
    ["/job-levels", "nav.jobLevels"],
    ["/expenses", "nav.expenseQueue"],
    ["/policies", "nav.policies"],
    ["/org-chart", "nav.orgChart"],
    ["/groups", "nav.groups"],
    ["/requisitions", "nav.requisitions"],
    ["/positions", "nav.positions"],
    ["/allocations", "nav.allocations"],
    ["/workforce", "nav.workforce"],
    ["/analysis", "nav.analysis"],
    ["/contingent", "nav.contingent"],
    ["/capacity", "nav.capacity"],
    ["/resilience", "nav.resilience"],
    ["/oversight", "nav.oversight"],
    ["/cutover", "nav.cutover"],
    ["/warnings", "nav.warnings"],
    ["/rota", "nav.rota"],
    ["/development", "nav.development"],
    ["/learning", "nav.learning"],
    ["/me", "nav.me"],
    ["/kanban", "nav.kanban"],
    ["/roles", "nav.roles"],
    ["/skills", "nav.skills"],
    ["/skill-gaps", "nav.skillGaps"],
    ["/cpd", "nav.cpd"],
    ["/planning", "nav.planning"],
    ["/planning-overview", "nav.planningOverview"],
    ["/change", "nav.change"],
    ["/mentorship", "nav.mentorship"],
    ["/wellbeing", "nav.wellbeing"],
    ["/privacy", "nav.privacy"],
    ["/webhooks", "nav.webhooks"],
    ["/payroll", "nav.payroll"],
    ["/payroll-compliance", "nav.payrollCompliance"],
    ["/benchmarks", "nav.benchmarks"],
    ["/metrics", "nav.metrics"],
  ] as const;

  function closeNav() {
    navOpen = false;
    hamburgerButton?.focus();
  }

  // Move focus into the drawer on open (APG dialog pattern); the Lily
  // Drawer primitive only sets tabindex="-1" on its own root and leaves
  // focus management to the consumer.
  $effect(() => {
    if (navOpen) drawerNav?.querySelector<HTMLAnchorElement>("a")?.focus();
  });

  // Share destinations for the Lily SharePicker. Lily ships no
  // third-party URLs — each `href` builder is ours. `url`/`title` are
  // supplied by SharePicker at share time (current page URL; the leaf
  // page's title, sourced from `page.data.title` below — the
  // `page.data.title` convention, set per-route by each route's load
  // function so it stays in sync with that page's own <svelte:head>
  // <title> without SharePicker having to read the DOM).
  // The pages the link picker offers: the same list as the menu drawer, in the reader's language, with
  // the current page marked.
  const PAGE_LINKS = $derived(
    NAV_LINKS.map(([href, key]) => ({
      id: href,
      label: t(key),
      href: l(href),
      current: page.url.pathname === l(href),
    })),
  );

  // The type comes from the bar that uses it, so the two cannot drift apart.
  type ShareTarget = NonNullable<
    ComponentProps<typeof PickerBar>["shareTargets"]
  >[number];
  const SHARE_TARGETS: ShareTarget[] = [
    {
      id: "email",
      get label() {
        return t("pages.layout.share_email");
      },
      href: (url, title) =>
        `mailto:?subject=${encodeURIComponent(title)}&body=${encodeURIComponent(url)}`,
      newTab: false,
    },
    {
      id: "linkedin",
      label: "LinkedIn",
      href: (url) =>
        `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(url)}`,
    },
    {
      id: "reddit",
      label: "Reddit",
      href: (url, title) =>
        `https://www.reddit.com/submit?url=${encodeURIComponent(url)}&title=${encodeURIComponent(title)}`,
    },
    {
      id: "bluesky",
      label: "Bluesky",
      href: (url, title) =>
        `https://bsky.app/intent/compose?text=${encodeURIComponent(`${title} ${url}`)}`,
    },
    {
      id: "mastodon",
      label: "Mastodon",
      href: (url, title) =>
        `https://mastodonshare.com/?text=${encodeURIComponent(title)}&url=${encodeURIComponent(url)}`,
    },
  ];

  // The `page.data.title` convention: each route's own load function
  // (`+page.ts`/`+page.server.ts`) returns a plain `title` string that
  // mirrors what that route's `<svelte:head><title>` renders, so the
  // layout — which does not know which leaf page is active — can read
  // it here for SharePicker without scraping `document.title`. Falls
  // back to the brand name for the rare route that sets none.
  const pageTitle = $derived(page.data?.title ?? t("brand.name"));

  // localStorage key ThemePicker persists the chosen theme under, and
  // its pre-rename spelling (2026-07-23, `HCM` -> `WPM`).
  // NOTE to a future renamer: THEME_KEY_LEGACY is deliberately the OLD
  // name — a blanket search-and-replace must not "fix" it.
  const THEME_KEY = "mxi.wpm.theme";
  const THEME_KEY_LEGACY = "mxi.hcm.theme";

  // Adopt a returning user's saved theme once, before ThemePicker reads
  // the key: without this the rename silently resets everyone to the
  // default theme. Runs at module scope (not `onMount`) so it lands
  // before the component initialises; guarded for SSR and for a blocked
  // or full store, neither of which may stop the app rendering.
  if (typeof localStorage !== "undefined") {
    try {
      const legacy = localStorage.getItem(THEME_KEY_LEGACY);
      if (legacy !== null && localStorage.getItem(THEME_KEY) === null) {
        localStorage.setItem(THEME_KEY, legacy);
        localStorage.removeItem(THEME_KEY_LEGACY);
      }
    } catch {
      // Ignore: a missing theme preference is cosmetic.
    }
  }

  // The URL's locale prefix is the source of truth: follow it, so a
  // direct visit to `/cy-001/workers` (or back/forward between locales)
  // retranslates the chrome. Followed once here, before anything is drawn:
  // the language picker reports the locale it starts with, and a stale one
  // would send a first visit back to English.
  function followAddress() {
    const { locale } = splitLocale(page.url.pathname);
    if (locale) i18n.set(locale);
  }
  followAddress();
  $effect(followAddress);

  // Switching language navigates to the same page under the new prefix;
  // the effect above then applies it, so the URL stays the source of truth.
  function switchLocale(code: string) {
    const next = normaliseLocale(code);
    const { locale, rest } = splitLocale(page.url.pathname);
    // The picker also reports the language that the address already has.
    if (!next || next === locale) return;
    void goto(`${localePath(next, rest)}${page.url.search}${page.url.hash}`);
  }

  $effect(() => {
    document.documentElement.lang = i18n.locale;
    document.documentElement.dir = isRtl(i18n.locale) ? "rtl" : "ltr";
  });
</script>

<a class="skip-link" href="#main" data-testid="skip-link" onclick={skipToMain}
  >{t("chrome.skipToContent")}</a
>
<nav class="top" aria-label={t("brand.name")}>
  <button
    bind:this={hamburgerButton}
    type="button"
    class="hamburger-menu hamburger-menu-button"
    aria-label={t("nav.menu")}
    aria-haspopup="dialog"
    aria-expanded={navOpen}
    onclick={() => (navOpen = true)}
  >
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      width="1.05rem"
      height="1.05rem"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="M2 4h12M2 8h12M2 12h12" />
    </svg>
  </button>
  <a class="brand" href={l("/")}>{t("brand.name")}</a>
  <span class="spacer"></span>
  <a href={l("/tour")}>{t("nav.tour")}</a>
  <a href={l("/help")} class="help-link" data-testid="help-link"
    >{t("nav.help")}</a
  >
  {#if page.data.signedIn}
    <!-- A form, not a link: signing out changes state, so it is a POST (the route is not locale-prefixed). -->
    <form method="POST" action="/signout" class="signout">
      <button type="submit" class="linklike" data-testid="signout"
        >{t("nav.signout")}</button
      >
    </form>
  {:else}
    <a href={l("/signin")} data-testid="signin-link">{t("nav.signin")}</a>
  {/if}
  <div class="chrome">
    <PickerBar
      links={PAGE_LINKS}
      linkProps={{ navigate: (href: string) => void goto(href) }}
      searchProps={{
        // The bar sends `<action>?<query>`; the directory reads `?q=`, so the query is re-addressed.
        navigate: (href: string) => {
          const query = decodeURIComponent(href.split("?")[1] ?? "");
          void goto(`${l("/directory")}?q=${encodeURIComponent(query)}`);
        },
      }}
      messages={{
        link: t("chrome.pages"),
        search: t("chrome.search"),
        searchInput: t("chrome.searchInput"),
        searchSubmit: t("chrome.searchSubmit"),
        theme: t("chrome.theme"),
        locale: t("chrome.language"),
        textSize: t("nav.text_size"),
        share: t("nav.share"),
      }}
      themesUrl="/assets/themes/"
      themes={THEMES}
      themeProps={{
        themeLabels: THEME_LABELS, sortThemes: false,
        storageKey: THEME_KEY,
        detectFromSystem: true,
        defaultValue: "light",
      }}
      locales={[...LOCALES]}
      localeProps={{
        value: i18n.locale,
        localeLabels: LOCALE_LABELS,
        applyDir: false,
        onChange: switchLocale,
      }}
      textSizeProps={{
        storageKey: "mxi.wpm.text-size",
      }}
      shareTargets={SHARE_TARGETS}
      shareProps={{
        title: pageTitle,
        copyLabel: t("share.copy_link"),
        copiedLabel: t("share.copied"),
        copyFailedLabel: t("share.copy_failed"),
      }}
    />
  </div>
</nav>

{#if page.data.demo && !page.url.pathname.includes("/signin")}
  {const here = $derived(stepAt(splitLocale(page.url.pathname).rest))}
  <aside
    class="demo-banner"
    aria-label={t("demo.label")}
    data-testid="demo-banner"
  >
    <strong>{t("demo.banner")}</strong>
    {#if here}
      <span class="demo-step" data-testid="demo-step">
        {tf("demo.step", { n: here.index + 1, total: here.total })}
      </span>
      {#if here.previous}
        <a href={l(here.previous.path)} data-testid="demo-previous"
          >{t("demo.previous")}</a
        >
      {/if}
      {#if here.next}
        <a class="demo-next" href={l(here.next.path)} data-testid="demo-next"
          >{t("demo.next")}</a
        >
      {:else}
        <a class="demo-next" href={l("/demo")} data-testid="demo-finish"
          >{t("demo.finish")}</a
        >
      {/if}
    {/if}
    <a href={l("/demo")} data-testid="demo-tour-link">{t("demo.tour")}</a>
  </aside>
{/if}

{#if navOpen}
  <div class="overlay-container" aria-hidden="true" onclick={closeNav}></div>
{/if}
<Drawer label={t("nav.menu")} side="left" bind:open={navOpen}>
  <div class="drawer-head">
    <span class="brand">{t("brand.name")}</span>
    <button
      type="button"
      class="hamburger-menu hamburger-menu-button"
      aria-label={t("nav.closeMenu")}
      onclick={closeNav}
    >
      <svg
        viewBox="0 0 16 16"
        aria-hidden="true"
        width="1.05rem"
        height="1.05rem"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M3 3l10 10M13 3L3 13" />
      </svg>
    </button>
  </div>
  <nav
    class="menu drawer-links"
    aria-label={t("nav.menu")}
    bind:this={drawerNav}
  >
    {#each NAV_LINKS as [href, key] (href)}
      <a class="menu-item" href={l(href)} onclick={closeNav}>
        {t(key)}
      </a>
    {/each}
  </nav>
</Drawer>

<div class={["saving", { shown: slow }]} aria-live="polite" data-testid="saving">{slow ? t("common.saving") : ""}</div>

<main id="main" tabindex="-1" bind:this={mainElement}>
  {#if page.data.organizationsUnread}
    <!-- Which organizations the reader belongs to is not known: said once here, and no page says "none" (WPM-T779). -->
    <div data-testid="organizations-unread">
      <ErrorNote
        testid="organizations-error"
        message={`${t("org.unread")} ${t(page.data.organizationsUnread)}`}
      />
      <button type="button" data-testid="organizations-retry" onclick={() => void invalidateAll()}>{t("common.retry")}</button>
    </div>
  {/if}
  {@render children()}
</main>

<footer class="app-footer">
  <a
    href={privacyNoticeUrl(i18n.locale)}
    rel="noopener"
    data-testid="privacy-notice">{t("footer.privacyNotice")}</a
  >
</footer>

<style>
  .spacer {
    flex: 1;
  }

  /* The skip link is off the top of the page until the keyboard reaches it, then sits over the header's start corner
     in the theme's reading colours (WPM-T724). Logical insets, so it is at the start edge in a right-to-left locale. */
  .skip-link {
    position: absolute;
    inset-block-start: 0.5rem;
    inset-inline-start: 0.5rem;
    z-index: 100;
    padding: 0.5rem 0.9rem;
    border: 2px solid var(--ink);
    border-radius: 0.25rem;
    background: var(--panel);
    color: var(--ink);
    font-weight: 600;
    text-decoration: underline;
    transform: translateY(-300%);
  }
  .skip-link:focus {
    transform: none;
    outline: 3px solid var(--accent);
    outline-offset: 2px;
  }
  /* The main landmark takes focus only from the skip link (tabindex="-1"); it is not a control, so it draws no ring. */
  main:focus {
    outline: none;
  }

  /* One line under every page: the privacy notice (WPM-R253). */
  .app-footer {
    padding-block: 1rem 2rem;
    padding-inline: 1rem;
    border-block-start: 1px solid var(--line);
    font-size: 0.875rem;
  }

  /* The active Lily theme styles .hamburger-menu/-button and .drawer/
     .overlay-container/.menu/.menu-item already (colours, borders,
     shadow, hover). Two gaps it leaves for the consumer: .drawer
     defaults to the inline-end edge (a right-hand filters/settings
     panel is its assumed use), and it has no slide transition at all. */
  :global(.drawer[data-side="left"]) {
    inset-inline-end: auto;
    inset-inline-start: 0;
    border-inline-start: 0;
    border-inline-end: var(--border, 1px) solid var(--lily-border, var(--line));
  }
  :global(.drawer) {
    transition: transform 0.15s ease-out;
  }
  /* The share button's icon is an arrow pointing forward (Lily's SharePicker draws it pointing right);
     on a right-to-left page forward is to the left, so it is mirrored there (WPM-T377). */
  :global(:root[dir="rtl"] .share-picker-icon) {
    transform: scaleX(-1);
  }
  .drawer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    margin-bottom: 1rem;
  }
  .drawer-links {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .chrome {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .chrome :global(.picker-bar) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .chrome :global(.theme-picker-button),
  .chrome :global(.locale-picker-button),
  .chrome :global(.text-size-picker-button),
  .chrome :global(.share-picker-button) {
    font: inherit;
    padding: 0.15rem 0.3rem;
    max-width: 11rem;
  }

  /* The active Lily theme (static/assets/themes/*.css) already styles
     every *-picker-list: position: absolute, min-width: max-content,
     max-height, colours, [hidden] handling — all of it. Its one default
     we override is the anchor side: it anchors inset-inline-start: 0 on
     each *-picker's own (button-sized) root, which is fine for a picker
     with room to its right, but this bar sits flush against the nav's
     right edge, so ThemePicker's list — wide enough to hold the longest
     NHS theme name — has nowhere to grow and overflows the viewport,
     dragging the whole page into a horizontal scroll via
     scroll-into-view-on-focus (the very "page jump" every Lily
     *-picker's styling guide warns about).
     Anchoring inset-inline-end instead fixes the direction, but only if
     the containing block is wide enough to solve `start: auto` against —
     tried against each *-picker's own ~40px icon-button box, Chromium's
     abspos solver collapses back to the start edge instead of growing
     left (verified empirically: explicit width/min-width overrides on
     the list were silently ignored while anchored to that box). Routing
     the containing block up to nav.top — hundreds of px wide, comfortably
     wider than any list's content — avoids that edge case entirely, and
     doesn't need `top` set: the list's static position (right below its
     own button, in normal flow) is unaffected by which ancestor governs
     the inline axis. inset-inline-* (not left/right) keeps the anchor
     flipping correctly under the app's RTL locales. */
  nav.top {
    position: relative;
  }
  .signout {
    display: inline;
    margin: 0;
  }
  /* The sign-out button reads like the links beside it. */
  .linklike {
    background: none;
    border: 0;
    padding: 0;
    font: inherit;
    color: var(--link);
    cursor: pointer;
  }
  /* Help is in every header, signed in or not, and reads a little stronger than its neighbours (WPM-R243). */
  .help-link {
    font-weight: 600;
  }
  .linklike:hover {
    text-decoration: underline;
  }
  .saving.shown {
    position: fixed;
    inset-block-end: 1rem;
    inset-inline-end: 1rem;
    z-index: 60;
    padding: 0.4rem 0.9rem;
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    background: var(--panel);
    color: var(--ink);
  }
  .demo-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1rem;
    padding: 0.4rem 1rem;
    border-bottom: 1px solid var(--line);
    background: color-mix(in srgb, var(--state-reserved) 18%, var(--panel));
    color: var(--ink);
    font-size: 0.9rem;
  }
  .demo-next {
    font-weight: 600;
  }
  .chrome :global(.theme-picker-list),
  .chrome :global(.locale-picker-list),
  .chrome :global(.text-size-picker-list),
  .chrome :global(.share-picker-list) {
    inset-inline-start: auto;
    inset-inline-end: 0;
  }

  /* The pickers' hover tooltips (new in the 0.2 pickers) carry the same words as the button's aria-label.
     Headless and unstyled, one is a block in normal flow: it widened its picker's box on hover, which moved
     the button out from under the pointer (the click then landed on the empty box and did nothing). Taken
     out of flow, anchored to nav.top's end edge under the bar like the lists, and never a click target. */
  .chrome :global([class$="-picker-tooltip"]) {
    position: absolute;
    inset-inline-end: 0;
    top: 100%;
    z-index: 50;
    pointer-events: none;
    white-space: nowrap;
    padding: 0.15rem 0.5rem;
    font-size: 0.75rem;
    border-radius: 0.25rem;
    background: var(--ink);
    color: var(--panel);
  }

  /* Every other *-picker leaves its status line to the consumer, so
     nothing else is rendered here; SharePicker always renders its own
     <p class="share-picker-status">, which — unhidden — adds invisible
     block-height to .share-picker alone and knocks the SharePicker
     button a couple of pixels out of vertical alignment with its three
     siblings under .chrome's align-items: center. Visually hidden
     (not display: none, which would silence the live region) removes
     it from layout entirely. */
  .chrome :global(.share-picker-status) {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
