<!--
  "You belong to no organization", said only when that was read. When the memberships could not be read the layout says
  so, with a button to try again, and this says nothing: a failed read is never shown as none (WPM-R326, WPM-T779).
-->
<script lang="ts">
  import { page } from "$app/state";
  import { t } from "#lib/i18n.svelte.js";

  let { memberships = false }: { memberships?: boolean } = $props();
</script>

{#if !page.data.organizationsUnread}
  <p class="muted" data-testid="no-organization">
    {memberships ? t("org.noOrganizations") : t("common.noOrganization")}
  </p>
{/if}
