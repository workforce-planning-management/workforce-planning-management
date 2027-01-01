<!--
  Verify page (BFF, WPM-T18). The magic-link exchange happens entirely
  in the server `load`, which sets the httpOnly session cookie and
  redirects home on success — so this renders ONLY on a
  missing/invalid link.
-->
<script lang="ts">
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { l, t } from "#lib/i18n.svelte.js";
  import type { ActionData, PageData } from "./$types";

  let { data, form }: { data: PageData; form?: ActionData } = $props();

  // What the button answered wins over the question the page was loaded with.
  const error = $derived(form?.error ?? ("error" in data ? data.error : null));
  const message = $derived(
    error === "missingToken"
      ? t("pages.verify.missing")
      : error === "serviceUnavailable"
        ? t("pages.verify.unavailable")
        : t("pages.verify.invalid"),
  );
</script>

<svelte:head
  ><title>{t("pages.verify.page_title")}</title></svelte:head
>

<h1>{t("pages.verify.sign_in_link")}</h1>
<div class="panel">
  {#if error}
    <ErrorNote message={message} />
    <p><a href={l("/signin")}>{t("pages.verify.request_a_new_link")}</a></p>
  {:else}
    <p>{t("pages.verify.confirm")}</p>
    <form method="POST">
      <button class="primary" type="submit">{t("pages.signin.sign_in")}</button>
    </form>
  {/if}
</div>
