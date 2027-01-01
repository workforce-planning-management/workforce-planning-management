<script lang="ts">
  import ServiceNote from "#lib/components/ServiceNote.svelte";
  import { page } from "$app/state";
  import { errorText } from "#lib/write.js";
  import { typedList, typedWhole } from "#lib/typed.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  // HR wellbeing admin: the configured health-entitlement rules
  // (non-clinical predicates only — age band, departments, job titles;
  // WPM-D17) and the aggregate-only uptake view (counts, never an
  // individual).
  import {
    createWellbeingEntitlement,
    deleteWellbeingEntitlement,
    allPulseResults,
    listPulseSurveys,
    listWellbeingEntitlements,
    pulseResults,
    wellbeingUptake,
    type WellbeingEntitlement,
  } from "#lib/api/wpm.js";
  import { mean, percentWithWorkings } from "#lib/format.js";
  import { formatInteger } from "#lib/locale-format.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";
  import { createLoader } from "#lib/loader.svelte.js";
  import { readEach } from "#lib/bounded.js";
  import { joinByPid } from "#lib/batch.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type {
    DataGridColumn,
    DataGridRow,
  } from "@lilydesignsystem/svelte-data-grid";

  type Uptake = Awaited<ReturnType<typeof wellbeingUptake>>;
  type PulseResult = Awaited<ReturnType<typeof pulseResults>>;

  let actionError = $state<string | null>(null);

  // Create form (kept as strings; parsed on submit).
  let name = $state("");
  let kind = $state<"health" | "benefit">("health");
  let description = $state("");
  let infoUrl = $state("");
  let minAge = $state("");
  let maxAge = $state("");
  let departments = $state("");
  let doses = $state("1");

  const loader = createLoader(async () => {
    // Every survey's results come in one read (WPM-T722), asked for beside the list. Its failure is not the page's:
    // it is caught here and answered by reading survey by survey.
    const [rules, uptake, surveys, all] = await Promise.all([
      listWellbeingEntitlements(),
      wellbeingUptake(),
      listPulseSurveys(),
      allPulseResults().catch(() => null),
    ]);
    // Joined to the list by pid: a survey the answer leaves out stays on the page and says its results could not be
    // read (`value` is null: "not known", not "no responses"). Where the one read failed, or the service is from before
    // it, each survey's results are read, a few surveys at a time.
    const pulse = Array.isArray(all)
      ? joinByPid(surveys, all, (survey) => survey.pid, (result) => result.survey?.pid)
      : await readEach(surveys, (survey) => pulseResults(survey.pid));
    return { rules: rules as WellbeingEntitlement[], uptake: uptake as Uptake, pulse };
  });
  const rules = $derived(loader.data?.rules ?? []);
  const uptake = $derived(loader.data?.uptake ?? null);
  const pulse = $derived(loader.data?.pulse ?? []);
  /** Every survey's results failed: one error for the section, not a line under each name. */
  const pulseAllFailed = $derived(pulse.length > 0 && pulse.every((p) => p.value === null));
  const error = $derived(loader.error);
  const load = () => loader.load();

  $effect(() => {
    void load();
  });

  async function create(event: SubmitEvent) {
    event.preventDefault();
    actionError = null;
    try {
      await createWellbeingEntitlement({
        name,
        kind,
        description,
        info_url: infoUrl.trim() || null,
        min_age: typedWhole(minAge, t("pages.wellbeing.min_age")) ?? null,
        max_age: typedWhole(maxAge, t("pages.wellbeing.max_age")) ?? null,
        departments: typedList(departments),
        doses: typedWhole(doses, t("pages.wellbeing.doses"), 1) ?? 1,
      });
      name = description = infoUrl = minAge = maxAge = departments = "";
      doses = "1";
      kind = "health";
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  async function close(pid: string, name: string) {
    if (!confirm(tf("pages.wellbeing.close_confirm", { name }))) return;
    actionError = null;
    try {
      await deleteWellbeingEntitlement(pid);
      await load();
    } catch (cause) {
      actionError = errorText(cause);
    }
  }

  function kindLabel(value: "health" | "benefit"): string {
    return value === "benefit" ? t("wb.kind.benefit") : t("wb.kind.health");
  }

  function cell(value: PulseResult["overall"]): string {
    if (value.suppressed) return t("wb.pulseSuppressed");
    // `mean` guards the `undefined` case (should not happen once
    // disclosed, but a silent "undefined" in the label would be a worse
    // failure than a "—" placeholder) — see #lib/format.ts (WPM-T39).
    return `${t("wb.pulseMean")} ${mean(value.mean) ?? "—"} · ${value.count} ${t("wb.pulseResponses")}`;
  }

  function cohort(rule: WellbeingEntitlement): string {
    const parts: string[] = [];
    if (rule.min_age !== null || rule.max_age !== null)
      parts.push(`${rule.min_age ?? "0"}–${rule.max_age ?? "∞"}`);
    if (rule.departments.length) parts.push(rule.departments.join(", "));
    if (rule.job_titles.length) parts.push(rule.job_titles.join(", "));
    return parts.length ? parts.join(" · ") : "—";
  }

  const ruleColumns = $derived<DataGridColumn[]>([
    { id: "name", header: t("columns.rule"), sortable: true, cell: ruleCell },
    {
      id: "cohort",
      header: t("columns.cohort"),
      accessor: (r) => cohort(r as unknown as WellbeingEntitlement),
    },
    { id: "doses", header: t("columns.doses"), sortable: true, format: (v) => `×${v}` },
    { id: "close", header: t("common.actions"), cell: closeCell },
  ]);
  const departmentColumns = $derived<DataGridColumn[]>([
    { id: "department", header: t("common.department"), sortable: true },
    {
      id: "result",
      header: t("columns.result"),
      accessor: (r) => cell(r as unknown as PulseResult["overall"]),
    },
  ]);
  const uptakeColumns = $derived<DataGridColumn[]>([
    { id: "name", header: t("columns.entitlement"), sortable: true },
    { id: "responses", header: t("columns.responses"), cell: responsesCell },
    {
      id: "uptake_rate",
      header: t("columns.uptake"),
      sortable: true,
      accessor: (r) => (r.uptake_rate as { value?: number | null } | null)?.value ?? null,
      format: (_v, r) => percentWithWorkings(r.uptake_rate as Parameters<typeof percentWithWorkings>[0]),
    },
    { id: "enrolment_conversion", header: t("wb.conversion"), cell: conversionCell },
  ]);
</script>

<svelte:head><title>{page.data.title}</title></svelte:head>

{#snippet ruleCell({ row }: { row: DataGridRow })}
  {const rule = $derived(row as unknown as WellbeingEntitlement)}
  <strong>{rule.name}</strong> <span class="chip">{kindLabel(rule.kind)}</span><br /><span class="muted">{rule.description}</span>
{/snippet}

{#snippet closeCell({ row }: { row: DataGridRow })}
  <button aria-label={tf("pages.wellbeing.close_named", { name: String(row.name) })} onclick={() => void close(String(row.pid), String(row.name))}>✕</button>
{/snippet}

{#snippet responsesCell({ row }: { row: DataGridRow })}
  {#if row.suppressed}
    <span class="muted">{tf("payGap.under_floor", { floor: uptake?.floor ?? 5 })}</span>
  {:else}
    {#each Object.entries(row.by_response as Record<string, number>) as [response, count] (response)}
      <span class="chip">{tv(response)}: {formatInteger(count)}</span>
    {/each}
  {/if}
{/snippet}

{#snippet conversionCell({ row }: { row: DataGridRow })}
  {#if row.enrolment_conversion}
    {percentWithWorkings(row.enrolment_conversion as Parameters<typeof percentWithWorkings>[0])}
  {/if}
{/snippet}

<h1>{t("nav.wellbeing")}</h1>

{#if error}
  <ErrorNote testid="error" prefixed message={error} />
{:else}
  <h2>{t("wb.rules")}</h2>
  <DataTable
    testid="wellbeing-rules"
    label={t("wb.rules")}
    columns={ruleColumns}
    rows={rules as unknown as DataGridRow[]}
    rowId={(row) => String(row.pid)}
  />

  <form class="panel" onsubmit={(event) => void create(event)} data-testid="wellbeing-form">
    <input placeholder={t("common.name")} aria-label={t("common.name")} bind:value={name} required />
    <select aria-label={t("labels.entitlementKind")} bind:value={kind}>
      <option value="health">{t("wb.kind.health")}</option>
      <option value="benefit">{t("wb.kind.benefit")}</option>
    </select>
    <input placeholder={t("pages.wellbeing.description")} aria-label={t("pages.wellbeing.description")} bind:value={description} required />
    <input placeholder={t("pages.wellbeing.info_url")} aria-label={t("pages.wellbeing.info_url")} bind:value={infoUrl} />
    <input placeholder={t("pages.wellbeing.min_age")} aria-label={t("pages.wellbeing.min_age")} bind:value={minAge} inputmode="numeric" />
    <input placeholder={t("pages.wellbeing.max_age")} aria-label={t("pages.wellbeing.max_age")} bind:value={maxAge} inputmode="numeric" />
    <input placeholder={t("labels.departments")} aria-label={t("labels.departments")} bind:value={departments} />
    <input placeholder={t("pages.wellbeing.doses")} aria-label={t("pages.wellbeing.doses")} bind:value={doses} inputmode="numeric" required />
    <button type="submit">{t("common.add")}</button>
    {#if actionError}
      <ErrorNote testid="action-error" message={actionError} />
    {/if}
  </form>

  {#if pulse.length}
    <h2>{t("wb.pulse")}</h2>
    {#if pulseAllFailed}
      <ErrorNote testid="pulse-error" message={t("wb.pulseAllFailed")} />
    {/if}
    {#each pulse as { item: survey, value: result } (survey.pid)}
      <div class="panel" data-testid="pulse-results">
        <strong>{survey.name}</strong> — {survey.question}<br />
        {#if result}
          <span data-testid="pulse-overall">{cell(result.overall)}</span>
          <DataTable
            label={t("columns.result")}
            columns={departmentColumns}
            rows={result.departments as unknown as DataGridRow[]}
            rowId={(row) => String(row.department)}
          />
          <ServiceNote text={result.derivation} />
        {:else if !pulseAllFailed}
          <ErrorNote testid="pulse-not-read" message={t("wb.pulseFailed")} />
        {/if}
      </div>
    {/each}
  {/if}

  {#if uptake}
    <h2>{t("wb.uptake")}</h2>
    <ServiceNote text={uptake.derivation} />
  <DataTable
    testid="wellbeing-uptake"
    label={t("wb.uptake")}
    columns={uptakeColumns}
    rows={uptake.entitlements as unknown as DataGridRow[]}
    rowId={(row) => String(row.entitlement_pid)}
  />
  {/if}
{/if}
