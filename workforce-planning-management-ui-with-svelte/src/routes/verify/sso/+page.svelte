<!--
  SSO callback page (BFF, Keycloak via the authentication service). The
  exchange happens entirely in the server `load`, which sets the
  httpOnly session cookie and redirects home on success — so this
  renders ONLY on a missing/invalid code. Mirrors `../+page.svelte`.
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
      ? t("pages.verifySso.missing")
      : error === "serviceUnavailable"
        ? t("pages.verifySso.unavailable")
        : t("pages.verifySso.invalid"),
  );
</script>

<svelte:head
  ><title>{t("pages.verifySso.page_title")}</title></svelte:head
>

<h1>{t("pages.verifySso.sign_in_link")}</h1>
<div class="panel">
  {#if error}
    <ErrorNote message={message} />
    <p><a href={l("/signin")}>{t("pages.verifySso.request_a_new_link")}</a></p>
  {:else}
    <p>{t("pages.verifySso.confirm")}</p>
    <form method="POST">
      <button class="primary" type="submit">{t("pages.signin.sign_in")}</button>
    </form>
  {/if}
</div>
