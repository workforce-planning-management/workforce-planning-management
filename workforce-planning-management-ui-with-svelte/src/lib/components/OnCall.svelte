<!--
  My on-call: the stretches this person is on call across the on-call
  rotas they can read, over the next four weeks.
-->
<script lang="ts">
  import { formatDateRange } from "#lib/locale-format.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { ApiError } from "#lib/api/client.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { decideSwap, workerOnCall, workerSwapRequests } from "#lib/api/wpm.js";
  import type { SwapRequest } from "#lib/api/types.js";
  import { t, l } from "#lib/i18n.svelte.js";

  /** `mine`: the signed-in person's own record, written by `/me` (WPM-T760). */
  let { workerPid, mine: own = false }: { workerPid: string; mine?: boolean } = $props();

  let stretches = $state<Awaited<ReturnType<typeof workerOnCall>> | null>(null);
  let incoming = $state<SwapRequest[]>([]);
  let outgoing = $state<SwapRequest[]>([]);
  let error = $state<string | null>(null);

  const load = guardedLoad(
    () => Promise.all([workerOnCall(workerPid), workerSwapRequests(workerPid)]),
    ([mine, swaps]) => {
      stretches = mine;
      incoming = swaps.incoming;
      outgoing = swaps.outgoing;
    },
    (cause) => {
      // A person without rota access has no on-call panel. Any other failure is said: "not on call" would be a guess.
      stretches = null;
      const status = cause instanceof ApiError ? cause.status : 0;
      error = [401, 403, 404].includes(status) ? null : errorText(cause);
    },
  );

  $effect(() => {
    void workerPid;
    void load();
  });

  async function decide(pid: string, decision: "accept" | "decline" | "cancel") {
    error = null;
    try {
      await decideSwap(pid, decision, own);
      await load();
    } catch (cause) {
      error = errorText(cause);
    }
  }
</script>

{#if !stretches && error}
  <ErrorNote testid="on-call-error" prefixed message={error} />
{/if}
{#if stretches}
  <section class="panel" data-testid="my-on-call">
    <h2>{t("rota.mine")}</h2>
    {#if stretches.length === 0}
      <p class="muted">{t("rota.mineNone")}</p>
    {:else}
      <ul>
        {#each stretches as s (s.rota_pid + s.from)}
          <li>
            <a href={l("/rota")}>{s.rota_name}</a>: {formatDateRange(s.from, s.to)}
          </li>
        {/each}
      </ul>
    {/if}
    {#if error}<ErrorNote testid="error" message={error} />{/if}
    {#if incoming.length > 0}
      <h3>{t("rota.swapIncoming")}</h3>
      <ul data-testid="swap-incoming">
        {#each incoming as r (r.pid)}
          <li>
            <strong>{r.requester_name ?? r.requester_pid}</strong>
            {t("rota.asks")} — {r.rota_name}: {formatDateRange(r.starts_on, r.ends_on)}
            {#if r.note}<span class="muted">— {r.note}</span>{/if}
            <button type="button" onclick={() => void decide(r.pid, "accept")}>{t("rota.accept")}</button>
            <button type="button" onclick={() => void decide(r.pid, "decline")}>{t("rota.decline")}</button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if outgoing.length > 0}
      <h3>{t("rota.swapOutgoing")}</h3>
      <ul data-testid="swap-outgoing">
        {#each outgoing as r (r.pid)}
          <li>
            {r.taker_name ?? r.taker_pid} — {r.rota_name}: {formatDateRange(r.starts_on, r.ends_on)}
            <button type="button" onclick={() => void decide(r.pid, "cancel")}>{t("rota.cancel")}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}
