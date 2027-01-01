<script lang="ts">
  // Internal-first evidence panel for partner requests and contractor requisitions
  // (WPM-R259, WPM-D210, WPM-T563). Shows matching internal slack; proceeding despite slack
  // requires a recorded reason but is never blocked.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import {
    checkInternalFirst,
    listInternalFirstDecisions,
    recordInternalFirstDecision,
    type ExternalRequestKind,
    type InternalFirstDecisionRow,
    type InternalFirstReport,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    DASH,
    formatCentiFte,
    formatDateTime,
    formatMonth,
    numberToInput,
    parseScaled,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { attempt, type Failure } from "#lib/write.js";

  interface Props {
    org: string;
    defaultKind?: ExternalRequestKind;
    pools?: ReadonlyArray<{ pid: string; name: string }>;
    roleProfiles?: ReadonlyArray<{ pid: string; job_title: string }>;
    reload?: number;
  }

  let {
    org,
    defaultKind = "partner_request",
    pools = [],
    roleProfiles = [],
    reload = 0,
  }: Props = $props();

  let kind = $derived<ExternalRequestKind>(defaultKind);
  let poolPid = $state("");
  let roleProfilePid = $state("");
  let month = $state("");
  let requestedFte = $state("1");
  let requestRef = $state("");
  let decision = $state<"proceed" | "use_internal">("proceed");
  let reason = $state("");

  let checkReport = $state<InternalFirstReport | null>(null);
  let decisions = $state<InternalFirstDecisionRow[]>([]);
  let loadError = $state<string | null>(null);
  let validationError = $state<string | null>(null);
  let failed = $state<Failure | null>(null);
  let localReload = $state(0);

  const guard = latestOnly();

  // Another organization's history and half-typed request are never carried over.
  $effect.pre(() => {
    void org;
    decisions = [];
    loadError = null;
    poolPid = requestRef = reason = "";
  });

  // The evidence is for exactly what was asked: change any of it and it is no longer evidence (WPM-T885).
  const asked = $derived(
    [org, kind, poolPid, roleProfilePid, month, requestedFte].join("\n"),
  );
  $effect.pre(() => {
    void asked;
    checkReport = null;
    validationError = null;
    failed = null;
  });

  const firstOfMonth = () => `${month.slice(0, 7)}-01`;

  $effect(() => {
    const chosen = org;
    void reload;
    void localReload;
    if (!chosen) {
      decisions = [];
      loadError = null;
      return;
    }
    const current = guard.begin();
    void (async () => {
      try {
        const loaded = await listInternalFirstDecisions(chosen);
        if (!current()) return;
        decisions = loaded;
        loadError = null;
      } catch (cause) {
        if (!current()) return;
        decisions = [];
        loadError = unreadText(cause);
      }
    })();
  });

  function parsedRequestedFte(): number | null {
    const fteCenti = parseScaled(requestedFte, 2);
    if (fteCenti === null || fteCenti < 1) {
      validationError = tf("common.badNumberAtLeast", {
        field: t("cap.internalFirst.requestedFte"),
        min: 0.01,
        example: numberToInput(1),
      });
      return null;
    }
    validationError = null;
    return fteCenti;
  }

  async function runCheck(event: SubmitEvent) {
    event.preventDefault();
    const fteCenti = parsedRequestedFte();
    if (fteCenti === null) return;
    const request = asked;
    failed = await attempt(async () => {
      const answer = await checkInternalFirst({
        organization: org,
        kind,
        month: firstOfMonth(),
        requested_fte_centi: fteCenti,
        ...(kind === "partner_request" && poolPid ? { pool_pid: poolPid } : {}),
        ...(kind === "contractor_requisition" && roleProfilePid
          ? { role_profile_pid: roleProfilePid }
          : {}),
      });
      if (request === asked) checkReport = answer;
    });
  }

  async function saveDecision(event: SubmitEvent) {
    event.preventDefault();
    const fteCenti = parsedRequestedFte();
    if (fteCenti === null) return;
    if (
      decision === "proceed" &&
      checkReport?.check.reason_required &&
      !reason.trim()
    ) {
      validationError = t("cap.internalFirst.reasonRequiredError");
      return;
    }
    validationError = null;
    failed = await attempt(async () => {
      await recordInternalFirstDecision({
        organization_ref: org,
        kind,
        ...(requestRef.trim() ? { request_ref: requestRef.trim() } : {}),
        ...(kind === "partner_request" && poolPid ? { pool_pid: poolPid } : {}),
        ...(kind === "contractor_requisition" && roleProfilePid
          ? { role_profile_pid: roleProfilePid }
          : {}),
        month: firstOfMonth(),
        requested_fte_centi: fteCenti,
        decision,
        ...(reason.trim() ? { reason: reason.trim() } : {}),
      });
      reason = "";
      localReload += 1;
    });
  }
</script>

<section
  class="panel"
  data-testid="internal-first-panel"
  aria-labelledby="internal-first-heading"
>
  <h2 id="internal-first-heading">{t("cap.internalFirst.title")}</h2>
  <p class="muted small">{t("cap.internalFirst.lead")}</p>

  <form
    class="form"
    data-testid="internal-first-check-form"
    onsubmit={(e) => void runCheck(e)}
  >
    <label>
      {t("cap.internalFirst.kind")}
      <select bind:value={kind} data-testid="if-kind">
        <option value="partner_request">
          {t("cap.internalFirst.kindPartner")}
        </option>
        <option value="contractor_requisition">
          {t("cap.internalFirst.kindContractor")}
        </option>
      </select>
    </label>
    {#if kind === "partner_request"}
      <label>
        {t("cap.pool")}
        <select bind:value={poolPid} required data-testid="if-pool">
          <option value="" disabled></option>
          {#each pools as p (p.pid)}
            <option value={p.pid}>{p.name}</option>
          {/each}
        </select>
      </label>
    {:else}
      <label>
        {t("cut.roleProfile")}
        <select bind:value={roleProfilePid} required data-testid="if-role">
          <option value="" disabled></option>
          {#each roleProfiles as rp (rp.pid)}
            <option value={rp.pid}>{rp.job_title}</option>
          {/each}
        </select>
      </label>
    {/if}
    <label>
      {t("common.month")}
      <input
        type="month"
        pattern="[0-9]{4}-[0-9]{2}"
        bind:value={month}
        required
        data-testid="if-month"
      />
    </label>
    <label>
      {t("cap.internalFirst.requestedFte")}
      <input
        inputmode="decimal"
        bind:value={requestedFte}
        required
        data-testid="if-fte"
      />
    </label>
    <button type="submit" data-testid="if-check-submit">
      {t("cap.internalFirst.checkButton")}
    </button>
  </form>

  {#if validationError}
    <ErrorNote testid="if-validation-error" message={validationError} />
  {/if}

  {#if checkReport !== null}
    <div class="result" data-testid="if-check-result">
      <p>
        <strong>
          {checkReport.check.total_matching_slack_centi === null
            ? t("cap.internalFirst.matchedUnknown")
            : tf("cap.internalFirst.matchedTotal", {
                fte: formatCentiFte(
                  checkReport.check.total_matching_slack_centi,
                ),
              })}
        </strong>
        {" · "}
        {checkReport.check.standing === "unknown"
          ? t("cap.internalFirst.unknownNotice")
          : checkReport.check.reason_required
            ? t("cap.internalFirst.reasonRequiredNotice")
            : t("cap.internalFirst.noSlackNotice")}
      </p>
      {#if checkReport.check.matching_pools.length > 1}
        <p class="muted small">{t("cap.internalFirst.countedOnce")}</p>
      {/if}
      {#if checkReport.check.matching_pools.length > 0}
        <ul>
          {#each checkReport.check.matching_pools as mp, i (`${mp.pool_pid}:${i}`)}
            <li data-testid={`if-match-${i}`}>
              {mp.pool_name}: {formatCentiFte(mp.matching_fte_centi)}
            </li>
          {/each}
        </ul>
      {/if}

      <form
        class="form"
        data-testid="internal-first-decision-form"
        onsubmit={(e) => void saveDecision(e)}
      >
        <label>
          {t("cap.internalFirst.requestRef")}
          <input bind:value={requestRef} data-testid="if-request-ref" />
        </label>
        <label>
          {t("cap.internalFirst.decision")}
          <select bind:value={decision} data-testid="if-decision">
            <option value="proceed">
              {t("cap.internalFirst.decisionProceed")}
            </option>
            <option value="use_internal">
              {t("cap.internalFirst.decisionInternal")}
            </option>
          </select>
        </label>
        <label>
          {t("cap.internalFirst.reason")}
          <input
            bind:value={reason}
            required={decision === "proceed" &&
              checkReport.check.reason_required}
            data-testid="if-reason"
          />
        </label>
        <button type="submit" data-testid="if-decision-submit">
          {t("cap.internalFirst.recordDecision")}
        </button>
      </form>
    </div>
  {/if}

  <WriteResult {failed} />

  <h3>{t("cap.internalFirst.historyTitle")}</h3>
  {#if loadError}
    <ErrorNote testid="if-history-error" message={loadError} />
  {:else if decisions.length === 0}
    <p class="muted" data-testid="if-history-none">
      {t("cap.internalFirst.noHistory")}
    </p>
  {:else}
    <div class="table-wrap">
      <table data-testid="if-history-table">
        <thead>
          <tr>
            <th scope="col">{t("cap.internalFirst.kind")}</th>
            <th scope="col">{t("common.month")}</th>
            <th scope="col" class="num">
              {t("cap.internalFirst.matchedCol")}
            </th>
            <th scope="col">{t("cap.internalFirst.decision")}</th>
            <th scope="col">{t("cap.internalFirst.reason")}</th>
            <th scope="col">{t("cap.internalFirst.decidedAt")}</th>
          </tr>
        </thead>
        <tbody>
          {#each decisions as row, i (row.pid)}
            <tr data-testid={`if-decision-row-${i}`}>
              <td>
                {row.request_kind === "partner_request"
                  ? t("cap.internalFirst.kindPartner")
                  : t("cap.internalFirst.kindContractor")}
              </td>
              <td>{formatMonth(row.month)}</td>
              <td class="num">
                {row.matched_slack_centi === null
                  ? t("common.unknown")
                  : formatCentiFte(row.matched_slack_centi)}
              </td>
              <td>
                {row.decision === "proceed"
                  ? t("cap.internalFirst.decisionProceed")
                  : t("cap.internalFirst.decisionInternal")}
              </td>
              <td>{row.reason ?? DASH}</td>
              <td>{formatDateTime(row.decided_at)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<style>
  .small {
    font-size: 0.82rem;
  }
  .result {
    margin-block: 0.75rem;
    padding: 0.75rem;
    border: 1px solid var(--line);
    border-radius: 0.35rem;
  }
  .table-wrap {
    overflow-x: auto;
    margin-block: 0.75rem;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
</style>
