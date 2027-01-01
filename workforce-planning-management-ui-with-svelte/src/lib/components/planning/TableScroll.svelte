<!-- A wide planning table scrolls within the page. Give the region a tab stop when the arrow keys can reveal more. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { label, children }: { label: string; children: Snippet } = $props();
  let viewport = $state(0);
  let content = $state(0);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (WCAG 2.1.1, tested with the arrow keys) -->
<div class="scroll" role="region" aria-label={label} bind:clientWidth={viewport} tabindex={content > viewport ? 0 : undefined}>
  <div class="content" bind:offsetWidth={content}>{@render children()}</div>
</div>

<style>
  .scroll {
    overflow-x: auto;
  }
  .content {
    width: fit-content;
    min-width: 100%;
  }
  .content :global(td),
  .content :global(th),
  .content :global(button) {
    overflow-wrap: normal;
    word-break: normal;
  }
  .content :global(button) {
    white-space: nowrap;
  }
</style>
