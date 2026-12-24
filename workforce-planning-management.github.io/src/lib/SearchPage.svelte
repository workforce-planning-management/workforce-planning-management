<script lang="ts">
  import { tick, untrack } from "svelte";
  import { page } from "$app/state";
  import { href } from "#lib/href.js";
  import { formatInteger } from "#lib/locale-format.js";
  import { SEARCH_LANGUAGES, searchLanguage, searchLoaded, type SearchPack } from "#lib/search.js";
  import { fill, ui } from "#lib/i18n.js";
  import { LOCALE_LABELS, isBriefLocale, isRtl } from "#lib/site.js";

  let { locale = null }: { locale?: string | null } = $props();
  const s = $derived(ui(locale));

  // The page is prerendered with no query, so the query is read in the browser, after hydration.
  let query = $state("");
  $effect(() => {
    query = page.url.searchParams.get("q")?.trim() ?? "";
  });

  // The index is one file per language (WPM-T728). Nothing is fetched until there is a query; then the reader's own
  // language first, whose hits are shown as soon as it arrives, and the other languages after it, listed below.
  const language = $derived(searchLanguage(locale));
  let packs = $state.raw<Record<string, SearchPack>>({});
  // One language that cannot be fetched hides no other (WPM-T795): its name is kept here, and the next search asks again.
  let missing = $state.raw<readonly string[]>([]);
  let settled = $state(false);
  let busy = false;
  const load = (l: string): Promise<[string, SearchPack]> =>
    fetch(href(`/search-index/${l}.json`))
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))))
      .then((pack: SearchPack) => [l, pack]);
  /** Fetch some languages together, keep what came, and answer with those that did not. */
  async function fetchAll(languages: readonly string[]): Promise<string[]> {
    const results = await Promise.allSettled(languages.map(load));
    const came = results.flatMap((r) => (r.status === "fulfilled" ? [r.value] : []));
    if (came.length > 0) packs = { ...packs, ...Object.fromEntries(came) };
    return languages.filter((_, i) => results[i]?.status === "rejected");
  }
  $effect(() => {
    // Every search, the same words again included, asks for what is still missing.
    void page.url;
    if (!query || busy) return;
    const wanted = SEARCH_LANGUAGES.filter((l) => !(l in untrack(() => packs)));
    if (wanted.length === 0) return;
    busy = true;
    settled = false;
    const own = wanted.filter((l) => l === language);
    void (async () => {
      const first = await fetchAll(own);
      missing = [...first, ...(await fetchAll(wanted.filter((l) => l !== language)))];
      settled = true;
      busy = false;
    })();
  });

  const failed = $derived(settled && missing.length === SEARCH_LANGUAGES.length);
  const hits = $derived(searchLoaded(packs, language, query));

  // A common word is on hundreds of pages: a screenful is drawn, and more when asked for (WPM-T795).
  const STEP = 20;
  let limit = $state(STEP);
  $effect(() => {
    void query;
    limit = STEP;
  });
  let list = $state<HTMLOListElement>();
  async function more() {
    const next = limit;
    limit += STEP;
    await tick();
    // The first of the new results takes the focus, since the button may be gone.
    list?.children[next]?.querySelector("a")?.focus();
  }
  const languageOf = (locale: string) => (isBriefLocale(locale) ? LOCALE_LABELS[locale] : "English");
</script>

<svelte:head><title>{s.search.title} · {s.brand}</title></svelte:head>

<div lang={s.locale}>
<h1>{s.search.title}</h1>
<form role="search" action={href(locale ? `/${locale}/search/` : "/search/")} class="search-form">
  <label for="search-query">{s.search.label}</label>
  <input id="search-query" name="q" type="search" value={query} />
  <button type="submit">{s.search.submit}</button>
</form>
<noscript><p>{s.search.noscript}</p></noscript>

<div aria-live="polite">
  {#if failed}
    <p data-testid="search-failed">{s.search.failed}</p>
  {:else if query && settled}
    <p data-testid="search-count">
      {fill(s.search.count, { query, count: formatInteger(hits.length, s.locale) })}
    </p>
    {#if missing.length > 0}<p data-testid="search-partial">{s.search.partial}</p>{/if}
  {/if}
</div>
</div>

{#if hits.length > 0}
  <ol class="hits" bind:this={list}>
    {#each hits.slice(0, limit) as hit (hit.route)}
      <li>
        <a href={href(hit.route)} lang={hit.locale} dir={isRtl(hit.locale) ? "rtl" : "ltr"}>{hit.title}</a>
        <span class="hit-language">{languageOf(hit.locale)}</span>
        <p lang={hit.locale} dir={isRtl(hit.locale) ? "rtl" : "ltr"}>{hit.snippet}</p>
      </li>
    {/each}
  </ol>
  {#if hits.length > limit}
    <button type="button" class="more" lang={s.locale} data-testid="search-more" onclick={() => void more()}>{s.search.more}</button>
  {/if}
{/if}

<style>
  .search-form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-block-end: 1rem;
  }
  .search-form input {
    flex: 1 1 12rem;
    min-height: 2.5rem;
    padding-inline: 0.5rem;
    font: inherit;
    color: var(--ink);
    background: var(--panel);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
  }
  .search-form button,
  .more {
    min-height: 2.5rem;
    padding-inline: 0.75rem;
    font: inherit;
    color: var(--accent-fg);
    background: var(--accent-fill);
    border: 0;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .more {
    margin-block-start: 1rem;
  }
  .hits {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .hits li {
    padding-block: 0.75rem;
    border-block-end: 1px solid var(--line);
  }
  .hits a {
    font-weight: 600;
    text-decoration: underline;
  }
  .hit-language {
    margin-inline-start: 0.5rem;
    color: var(--muted);
    font-size: 0.875rem;
  }
  .hits p {
    margin-block: 0.25rem 0;
    overflow-wrap: anywhere;
  }
</style>
