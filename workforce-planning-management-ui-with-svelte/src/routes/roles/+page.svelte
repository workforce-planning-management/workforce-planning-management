<!--
  Role profiles (`/roles`): what a role (keyed by job title) requires — a
  set of catalogue skills, each with a minimum proficiency (1–5) and an
  importance. A profile describes a role, never a person; it is the
  yardstick competency-gap analysis measures declared skills against.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import ServiceNote from "#lib/components/ServiceNote.svelte";
  import { createSections, latestOnly, section, unreadText } from "#lib/loader.svelte.js";
  import EscoOccupationSeed from "#lib/components/roles/EscoOccupationSeed.svelte";
  import SfiaSkillSeed from "#lib/components/roles/SfiaSkillSeed.svelte";
  import RoleProfileDetail from "#lib/components/roles/RoleProfileDetail.svelte";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    createRoleProfile,
    getRoleProfile,
    listFrameworks,
    listRoleProfiles,
    listSkills,
    mobilityInterestSummary,
    roleGap,
    roleProgression,
  } from "#lib/api/wpm.js";
  import { t, tf, tv } from "#lib/i18n.svelte.js";
  import { compareText, formatNumber } from "#lib/locale-format.js";
  import DataTable from "#lib/components/DataTable.svelte";
  import type { DataGridColumn, DataGridRow } from "@lilydesignsystem/svelte-data-grid";

  type Profiles = Awaited<ReturnType<typeof listRoleProfiles>>;
  type Profile = Awaited<ReturnType<typeof getRoleProfile>>;
  type Skills = Awaited<ReturnType<typeof listSkills>>;
  type Coverage = Awaited<ReturnType<typeof roleGap>>;
  type Interest = Awaited<ReturnType<typeof mobilityInterestSummary>>;
  type Frameworks = Awaited<ReturnType<typeof listFrameworks>>;
  type Progression = Awaited<ReturnType<typeof roleProgression>>;

  let profiles = $state<Profiles | null>(null);
  let skills = $state<Skills>([]);
  let selected = $state("");
  let coverage = $state<Coverage | null>(null);
  let interest = $state<Interest | null>(null);
  let frameworks = $state<Frameworks>([]);
  let framework = $state("");
  let progression = $state<Progression | null>(null);
  const escoLoaded = $derived(frameworks.some((f) => f.slug === "esco"));
  const sfiaLoaded = $derived(frameworks.some((f) => f.slug === "sfia"));
  let profile = $state<Profile | null>(null);
  let error = $state<string | null>(null);

  let newTitle = $state("");

  /** The group key for profiles with no profession (shown translated, sorted last). */
  const OTHER_PROFILES = "\u0000other";

  /** Profiles grouped profession → role (levels in order); own profiles last. */
  const groups = $derived.by(() => {
    const byLabel = new Map<string, Profiles>();
    for (const p of profiles ?? []) {
      const label = p.profession && p.role_name ? `${p.profession} — ${p.role_name}` : OTHER_PROFILES;
      byLabel.set(label, [...(byLabel.get(label) ?? []), p]);
    }
    return [...byLabel.entries()]
      .sort(([a], [b]) => (a === OTHER_PROFILES ? 1 : b === OTHER_PROFILES ? -1 : compareText(a, b)))
      .map(([label, items]) => ({
        label: label === OTHER_PROFILES ? t("pages.roles.other_profiles") : label,
        items: items.sort(
          (x, y) => (x.level_order ?? 0) - (y.level_order ?? 0) || compareText(x.job_title, y.job_title),
        ),
      }));
  });

  const message = (cause: unknown) =>
    errorText(cause);

  type Part = "skills" | "profiles" | "frameworks" | "interest";
  type Detail = "profile" | "coverage" | "progression";
  const failed = $state<Partial<Record<Part | Detail, string | null>>>({});
  // Refused (`403`), the profiles say so; the other parts are left out, since nothing broke.
  const say = (name: Part | Detail, message: string | null, cause?: unknown) => {
    failed[name] = message !== null && name !== "profiles" && name !== "profile" ? unreadText(cause) : message;
  };

  // Each part is read apart: one that cannot be read says so in its own place and the others still show (WPM-R318, WPM-R328).
  const lists = createSections<Part>(
    {
      skills: section<Skills>(() => listSkills(), (found) => (skills = found), () => []),
      profiles: section<Profiles | null>(() => listRoleProfiles(framework || undefined), (found) => (profiles = found), () => null),
      frameworks: section<Frameworks>(() => listFrameworks(), (found) => (frameworks = found), () => []),
      interest: section<Interest | null>(() => mobilityInterestSummary(), (found) => (interest = found), () => null),
    },
    say,
  );
  // The chosen profile. An answer for one that is no longer chosen is dropped, so it never stands under another's name.
  const detail = createSections<Detail>(
    {
      profile: section<Profile | null>(() => getRoleProfile(selected), (found) => (profile = found), () => null),
      coverage: section<Coverage | null>(() => roleGap(selected), (found) => (coverage = found), () => null),
      progression: section<Progression | null>(() => roleProgression(selected), (found) => (progression = found), () => null),
    },
    say,
  );

  const newest = latestOnly();
  /** Read the lists again, then the chosen profile (the first, when none is chosen). */
  async function loadProfiles() {
    const current = newest.begin();
    await lists.refresh("profiles", "frameworks", "interest");
    if (!current()) return;
    selected ||= profiles?.[0]?.pid ?? "";
    if (selected) await detail.refresh();
    else detail.reset();
  }

  async function select(pid: string) {
    detail.reset();
    selected = pid;
    if (pid) await detail.refresh();
  }

  onMount(() => {
    void lists.refresh("skills");
    void loadProfiles();
  });

  async function addProfile() {
    error = null;
    try {
      const created = await createRoleProfile({ job_title: newTitle });
      newTitle = "";
      selected = created.pid;
      await loadProfiles();
    } catch (cause) {
      error = message(cause);
    }
  }

  const interestColumns = $derived<DataGridColumn[]>([
    { id: "title", header: t("pages.roles.target"), sortable: true, accessor: (r) => r.title ?? r.target_pid },
    { id: "kind", header: t("pages.roles.kind"), sortable: true, format: (v) => tv(String(v)) },
    { id: "interested", header: t("pages.roles.interested"), sortable: true, align: "end" },
  ]);

</script>

<svelte:head><title>{tf("pages.roles.page_title", { roles: t("nav.roles") })}</title></svelte:head>

<h1>{t("nav.roles")}</h1>
{#if error}<ErrorNote testid="error" message={error} />{/if}

<p class="muted">
  {t("pages.roles.a_role_profile_says_what_a_job")}
</p>

{#if failed.interest}<ErrorNote testid="interest-error" message={failed.interest} />{/if}
{#if interest && interest.targets.length > 0}
  <h2>{t("pages.roles.employee_interest")}</h2>
  <ServiceNote text={interest.derivation} />
  <DataTable
    testid="mobility-summary"
    label={t("pages.roles.employee_interest")}
    columns={interestColumns}
    rows={interest.targets as unknown as DataGridRow[]}
    rowId={(row) => String(row.target_pid)}
  />
{/if}

<h2>{t("pages.roles.profiles")}</h2>
{#if failed.frameworks}<ErrorNote testid="frameworks-error" message={failed.frameworks} />{/if}
{#if failed.profiles}<ErrorNote testid="profiles-error" message={failed.profiles} />{/if}
{#if frameworks.length > 0}
  <p>
    <label>
      {t("pages.roles.framework")}
      <select
        data-testid="framework-filter"
        bind:value={framework}
        onchange={() => { selected = ""; void loadProfiles(); }}
      >
        <option value="">{t("pages.roles.all_profiles")}</option>
        {#each frameworks as f (f.slug)}
          <option value={f.slug}>{f.name} ({f.profiles})</option>
        {/each}
      </select>
    </label>
  </p>
{/if}
<p>
  <label>
    {t("pages.roles.profile")}
    <!-- Re-made when the list arrives: a value set before its options exist is not applied again. -->
    {#key profiles}
    <select
      data-testid="role-select"
      value={selected}
      onchange={(event) => void select(event.currentTarget.value)}
    >
      {#each groups as g (g.label)}
        <optgroup label={g.label}>
          {#each g.items as p (p.pid)}
            <option value={p.pid}>{p.job_title} ({formatNumber(p.requirement_count)})</option>
          {/each}
        </optgroup>
      {:else}
        <option value="">{profiles ? t("pages.roles.no_profiles_yet") : failed.profiles ? "—" : t("common.loading")}</option>
      {/each}
    </select>
    {/key}
  </label>
</p>
<form
  onsubmit={(event) => {
    event.preventDefault();
    void addProfile();
  }}
>
  <label>
    {t("pages.roles.new_profile_job_title")}
    <input data-testid="role-new-title" bind:value={newTitle} required />
  </label>
  <button type="submit" data-testid="role-create">{t("pages.roles.create")}</button>
</form>

{#if escoLoaded}
  <EscoOccupationSeed
    onseeded={async (pid) => {
      selected = pid;
      await loadProfiles();
    }}
    onfail={(message) => (error = message)}
  />
{/if}

{#if sfiaLoaded}
  <SfiaSkillSeed
    onseeded={async (pid) => {
      selected = pid;
      await loadProfiles();
    }}
    onfail={(message) => (error = message)}
  />
{/if}

{#if failed.profile}<ErrorNote testid="profile-error" message={failed.profile} />{/if}
{#if failed.skills}<ErrorNote testid="skills-error" message={failed.skills} />{/if}
{#if failed.coverage}<ErrorNote testid="coverage-error" message={failed.coverage} />{/if}
{#if failed.progression}<ErrorNote testid="progression-error" message={failed.progression} />{/if}
{#if profile}
  <RoleProfileDetail
    {profile}
    {skills}
    {coverage}
    {progression}
    onchange={loadProfiles}
    onfail={(message) => (error = message)}
  />
{/if}

<style>
  :global(td.cx-warn) { color: #b45309; font-weight: 600; }
</style>
