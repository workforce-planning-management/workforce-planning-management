<!--
  How the service worked something out, in its own words (WPM-T781). Those words are English in every language, so the
  note says whose they are and is marked as English: a screen reader then reads it with an English voice, and a
  right-to-left page keeps its order.
-->
<script lang="ts">
  import { t } from "#lib/i18n.svelte.js";

  let { text, testid }: { text: string; testid?: string } = $props();
</script>

<p class="muted small" data-testid={testid}>
  {t("common.fromService")}: <span lang="en" dir="ltr">{text}</span>
</p>

<style>
  .small {
    font-size: 0.85rem;
  }
</style>
