<!--
  Beside a picker of people (WPM-T721): when the service says more people follow than the picker holds, this says the
  list is cut, with how many it holds (never a total: the service gives none), and offers the next page. Nothing shows
  when the picker holds everyone. Phrasing content only, so it can sit in a paragraph, a table cell or a form row.
-->
<script lang="ts">
  import { t, tf } from "#lib/i18n.svelte.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import type { People } from "#lib/people.svelte.js";
  import type { Worker } from "#lib/api/types.js";

  let {
    people,
    onadded,
  }: {
    people: People;
    /** Called with everyone read so far once a further page has arrived. */
    onadded?: (all: Worker[]) => void;
  } = $props();

  async function more() {
    const all = await people.showMore();
    if (!people.moreError) onadded?.(all);
  }
</script>

{#if people.more}
  <span class="muted" data-testid="people-cut" role="status">
    {tf("paging.peopleCut", { count: people.items.length })}
    <button type="button" data-testid="people-more" disabled={people.loadingMore} onclick={() => void more()}
      >{t("paging.morePeople")}</button
    >
  </span>
{/if}
{#if people.moreError}<ErrorNote testid="people-more-error" message={people.moreError} />{/if}
