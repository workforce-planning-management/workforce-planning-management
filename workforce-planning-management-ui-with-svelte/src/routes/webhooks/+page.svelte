<script lang="ts">
  // Outbound webhook delivery outcomes and administrator-chosen batch replay
  // (WPM-R151, WPM-R249, WPM-R250, WPM-D197, WPM-D198).
  // Shows status, attempt count, last HTTP status, reason and replay id — never payloads or signing secrets.
  import { page } from "$app/state";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    listWebhookDeliveries,
    listWebhookSubscriptions,
    replayWebhookDeliveries,
    type WebhookDelivery,
    type WebhookDeliveryStatus,
    type WebhookReplayResult,
    type WebhookSubscription,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import { DASH, formatDateTime, formatNumber } from "#lib/locale-format.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";

  type StatusFilter = "" | WebhookDeliveryStatus;

  /** The most the service gives in one answer; the log has no further page. */
  const LOG_LIMIT = 500;

  const STATUS_OPTIONS: readonly StatusFilter[] = [
    "",
    "given_up",
    "rejected",
    "pending",
    "delivered",
  ];

  const subscriptionsLoader = createLoader(() => listWebhookSubscriptions());
  const subscriptionsData = $derived(subscriptionsLoader.data);
  const subscriptions = $derived<WebhookSubscription[]>(
    subscriptionsData?.subscriptions ?? [],
  );
  const loadError = $derived(subscriptionsLoader.error);

  let selectedSubscriptionPid = $state<string | null>(null);
  let statusFilter = $state<StatusFilter>("");
  let deliveries = $state<WebhookDelivery[] | null>(null);
  let deliveriesError = $state<string | null>(null);
  let deliveriesLoading = $state(false);
  let selectedDeliveryPids = $state<string[]>([]);
  let replaying = $state(false);
  let replayError = $state<string | null>(null);
  let replayResult = $state<WebhookReplayResult | null>(null);
  let deliveryLoadSeq = 0;
  // Whose log `deliveries` holds, so one subscription's rows are never shown, or chosen, under another's name.
  let deliveriesOf: string | null = null;

  const selectedSubscription = $derived(
    subscriptions.find((s) => s.pid === selectedSubscriptionPid) ?? null,
  );

  const eligibleDeliveryPids = $derived(
    (deliveries ?? []).filter((d) => d.status === "given_up").map((d) => d.pid),
  );

  $effect(() => {
    void subscriptionsLoader.load();
  });

  $effect(() => {
    if (subscriptions.length === 0) {
      selectedSubscriptionPid = null;
      return;
    }
    if (
      selectedSubscriptionPid === null ||
      !subscriptions.some((s) => s.pid === selectedSubscriptionPid)
    ) {
      const withGivenUp = subscriptions.find((s) => s.deliveries.given_up > 0);
      selectedSubscriptionPid = (withGivenUp ?? subscriptions[0]!).pid;
    }
  });

  async function refreshDeliveries(pid: string, status: StatusFilter) {
    const seq = ++deliveryLoadSeq;
    deliveriesLoading = true;
    deliveriesError = null;
    try {
      const rows = await listWebhookDeliveries(pid, {
        ...(status ? { status } : {}),
        limit: LOG_LIMIT,
      });
      if (seq !== deliveryLoadSeq) return;
      deliveries = rows;
      const valid = new Set(
        rows.filter((r) => r.status === "given_up").map((r) => r.pid),
      );
      selectedDeliveryPids = selectedDeliveryPids.filter((id) => valid.has(id));
    } catch (cause) {
      if (seq !== deliveryLoadSeq) return;
      deliveries = null;
      deliveriesError = errorText(cause);
    } finally {
      if (seq === deliveryLoadSeq) deliveriesLoading = false;
    }
  }

  $effect(() => {
    const pid = selectedSubscriptionPid;
    const filter = statusFilter;
    if (pid !== deliveriesOf) {
      deliveriesOf = pid;
      deliveries = null;
      selectedDeliveryPids = [];
    }
    if (!pid) {
      deliveries = null;
      return;
    }
    void refreshDeliveries(pid, filter);
  });

  function chooseSubscription(pid: string) {
    selectedSubscriptionPid = pid;
    selectedDeliveryPids = [];
    replayResult = null;
    replayError = null;
  }

  function toggleDelivery(pid: string) {
    if (selectedDeliveryPids.includes(pid)) {
      selectedDeliveryPids = selectedDeliveryPids.filter((id) => id !== pid);
    } else {
      selectedDeliveryPids = [...selectedDeliveryPids, pid];
    }
  }

  function selectAllEligible() {
    selectedDeliveryPids = [...eligibleDeliveryPids];
  }

  function clearSelection() {
    selectedDeliveryPids = [];
  }

  async function replaySelected() {
    if (!selectedSubscriptionPid || selectedDeliveryPids.length === 0 || replaying) {
      return;
    }
    replaying = true;
    replayError = null;
    replayResult = null;
    try {
      replayResult = await replayWebhookDeliveries(
        selectedSubscriptionPid,
        selectedDeliveryPids,
      );
      selectedDeliveryPids = [];
      await subscriptionsLoader.load();
      await refreshDeliveries(selectedSubscriptionPid, statusFilter);
    } catch (cause) {
      replayError = errorText(cause);
    } finally {
      replaying = false;
    }
  }

  function statusLabel(status: StatusFilter): string {
    if (!status) return t("webhooks.filterAll");
    return t(`webhooks.status.${status}`);
  }
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

<h1>{t("nav.webhooks")}</h1>
<p class="muted">{t("webhooks.lead")}</p>

{#if loadError}
  <ErrorNote testid="error" prefixed message={loadError} />
{:else if subscriptionsData === null}
  <p>{t("common.loading")}</p>
{:else if subscriptions.length === 0}
  <p class="muted" data-testid="no-subscriptions">{t("webhooks.noSubscriptions")}</p>
{:else}
  <section class="panel" aria-labelledby="webhooks-subs-heading">
    <h2 id="webhooks-subs-heading">{t("webhooks.subscriptions")}</h2>
    <div class="table-wrap">
      <table data-testid="subscriptions-table">
        <thead>
          <tr>
            <th scope="col">{t("webhooks.colName")}</th>
            <th scope="col">{t("webhooks.colEndpoint")}</th>
            <th scope="col">{t("webhooks.colState")}</th>
            <th scope="col">{t("webhooks.colSecret")}</th>
            <th scope="col" class="num">{t("webhooks.status.pending")}</th>
            <th scope="col" class="num">{t("webhooks.status.delivered")}</th>
            <th scope="col" class="num">{t("webhooks.status.rejected")}</th>
            <th scope="col" class="num">{t("webhooks.status.given_up")}</th>
            <th scope="col">{t("webhooks.colAction")}</th>
          </tr>
        </thead>
        <tbody>
          {#each subscriptions as sub (sub.pid)}
            <tr data-testid={`subscription-${sub.pid}`}>
              <td><strong>{sub.name}</strong></td>
              <td><code>{sub.url}</code></td>
              <td>{sub.active ? t("webhooks.active") : t("webhooks.inactive")}</td>
              <td>
                {sub.secret_set
                  ? t("webhooks.secretSet")
                  : t("webhooks.secretMissing")}
              </td>
              <td class="num">{formatNumber(sub.deliveries.pending)}</td>
              <td class="num">{formatNumber(sub.deliveries.delivered)}</td>
              <td class="num">{formatNumber(sub.deliveries.rejected)}</td>
              <td class="num">{formatNumber(sub.deliveries.given_up)}</td>
              <td>
                <button
                  type="button"
                  aria-pressed={selectedSubscriptionPid === sub.pid}
                  data-testid={`inspect-${sub.pid}`}
                  onclick={() => chooseSubscription(sub.pid)}
                >
                  {t("webhooks.inspect")}
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  {#if selectedSubscription}
    <section class="panel" aria-labelledby="webhooks-deliveries-heading">
      <h2 id="webhooks-deliveries-heading">
        {tf("webhooks.deliveriesFor", { name: selectedSubscription.name })}
      </h2>

      <div class="controls">
        <label class="field" for="webhook-status-filter">
          <span>{t("webhooks.filterStatus")}</span>
          <select
            id="webhook-status-filter"
            data-testid="status-filter"
            bind:value={statusFilter}
          >
            {#each STATUS_OPTIONS as opt (opt)}
              <option value={opt}>{statusLabel(opt)}</option>
            {/each}
          </select>
        </label>

        <div class="actions">
          <button
            type="button"
            disabled={eligibleDeliveryPids.length === 0}
            data-testid="select-all-given-up"
            onclick={selectAllEligible}
          >
            {t("webhooks.selectAllGivenUp")}
          </button>
          <button
            type="button"
            disabled={selectedDeliveryPids.length === 0}
            data-testid="clear-selection"
            onclick={clearSelection}
          >
            {t("webhooks.clearSelection")}
          </button>
          <button
            type="button"
            disabled={selectedDeliveryPids.length === 0 ||
              replaying ||
              !selectedSubscription.active}
            data-testid="replay-selected"
            onclick={() => void replaySelected()}
          >
            {tf("webhooks.replaySelected", {
              count: formatNumber(selectedDeliveryPids.length),
            })}
          </button>
        </div>
      </div>

      {#if !selectedSubscription.active}
        <p class="muted" data-testid="replay-paused">
          {t("webhooks.pausedReplay")}
        </p>
      {/if}

      {#if replayError}
        <ErrorNote testid="replay-error" message={replayError} />
      {/if}

      {#if replayResult}
        <div class="notice" role="status" data-testid="replay-result">
          <p>
            <strong>{t("webhooks.replayDone")}</strong>
            {" · "}
            {t("webhooks.replayId")}: <code>{replayResult.replay_id}</code>
          </p>
          <p>
            {tf("webhooks.replaySummary", {
              queued: formatNumber(replayResult.queued.length),
              delivered: formatNumber(replayResult.already_delivered.length),
              pending: formatNumber(replayResult.already_pending.length),
              ineligible: formatNumber(replayResult.not_eligible.length),
            })}
          </p>
        </div>
      {/if}

      {#if deliveriesError}
        <ErrorNote testid="deliveries-error" prefixed message={deliveriesError} />
      {:else if deliveriesLoading && deliveries === null}
        <p>{t("common.loading")}</p>
      {:else if deliveries !== null && deliveries.length === 0}
        <p class="muted" data-testid="no-deliveries">{t("webhooks.noDeliveries")}</p>
      {:else if deliveries !== null}
        {#if deliveries.length >= LOG_LIMIT}
          <p class="muted" data-testid="deliveries-cut">
            {tf("webhooks.newestOnly", { count: formatNumber(LOG_LIMIT) })}
          </p>
        {/if}
        <div class="table-wrap">
          <table data-testid="deliveries-table">
            <thead>
              <tr>
                <th scope="col">{t("webhooks.colSelect")}</th>
                <th scope="col">{t("webhooks.colKind")}</th>
                <th scope="col">{t("webhooks.colSubject")}</th>
                <th scope="col">{t("webhooks.colStatus")}</th>
                <th scope="col" class="num">{t("webhooks.colAttempts")}</th>
                <th scope="col" class="num">{t("webhooks.colHttpStatus")}</th>
                <th scope="col">{t("webhooks.colReason")}</th>
                <th scope="col">{t("webhooks.colOccurredAt")}</th>
                <th scope="col">{t("webhooks.colReplayId")}</th>
              </tr>
            </thead>
            <tbody>
              {#each deliveries as row (row.pid)}
                <tr data-testid={`delivery-${row.pid}`}>
                  <td>
                    {#if row.status === "given_up"}
                      <input
                        type="checkbox"
                        checked={selectedDeliveryPids.includes(row.pid)}
                        aria-label={tf("webhooks.selectDelivery", {
                          id: row.event_id,
                        })}
                        data-testid={`select-${row.pid}`}
                        onchange={() => toggleDelivery(row.pid)}
                      />
                    {:else}
                      <span class="muted">{DASH}</span>
                    {/if}
                  </td>
                  <td><code>{row.kind}</code></td>
                  <td><code>{row.subject}</code></td>
                  <td>{t(`webhooks.status.${row.status}`)}</td>
                  <td class="num">{formatNumber(row.attempts)}</td>
                  <td class="num">
                    {row.last_status !== null
                      ? formatNumber(row.last_status)
                      : DASH}
                  </td>
                  <td>{row.last_error ?? DASH}</td>
                  <td>{formatDateTime(row.occurred_at)}</td>
                  <td>
                    {#if row.replay_id}
                      <code>{row.replay_id}</code>
                    {:else}
                      <span class="muted">{DASH}</span>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/if}
{/if}

<style>
  .table-wrap {
    overflow-x: auto;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
    align-items: end;
    justify-content: space-between;
    margin-block-end: 1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .notice {
    border: 1px solid var(--border, currentColor);
    border-radius: 0.375rem;
    padding-block: 0.75rem;
    padding-inline: 1rem;
    margin-block-end: 1rem;
  }
</style>
