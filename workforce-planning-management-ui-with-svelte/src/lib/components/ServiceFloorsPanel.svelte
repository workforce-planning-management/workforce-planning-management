<script lang="ts">
  // Critical-service floors, service delivery model, and per-service operations reservations
  // (WPM-R258, WPM-T561). Reference & aggregate records only: never names a person.
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import WriteResult from "#lib/components/WriteResult.svelte";
  import {
    deleteServiceDelivery,
    deleteServiceFloor,
    listServiceDelivery,
    listServiceFloors,
    setServiceDelivery,
    setServiceFloor,
    type ServiceDeliveryRow,
    type ServiceFloorRow,
  } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import {
    formatCentiFte,
    numberToInput,
    parseScaled,
  } from "#lib/locale-format.js";
  import { latestOnly, unreadText } from "#lib/loader.svelte.js";
  import { attempt, type Failure } from "#lib/write.js";

  interface Props {
    org: string;
    pools: ReadonlyArray<{ pid: string; name: string }>;
    reload?: number;
    onChanged?: () => void;
  }

  let { org, pools, reload = 0, onChanged }: Props = $props();

  let floors = $state<ServiceFloorRow[]>([]);
  let deliveries = $state<ServiceDeliveryRow[]>([]);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let localReload = $state(0);

  let floorService = $state("");
  let floorPool = $state("");
  let floorMinFte = $state("1");
  let floorCritical = $state(true);
  let floorValidation = $state<string | null>(null);

  let deliveryUnit = $state("");
  let deliveryService = $state("");
  let deliveryPool = $state("");

  let failed = $state<Failure | null>(null);

  const guard = latestOnly();

  // One organization's floors and mappings, and a form half filled for it, are never carried to another.
  $effect.pre(() => {
    void org;
    floors = [];
    deliveries = [];
    loadError = null;
    floorService = floorPool = deliveryUnit = deliveryService = deliveryPool = "";
    floorValidation = null;
    failed = null;
  });

  $effect(() => {
    const chosen = org;
    void reload;
    void localReload;
    if (!chosen) {
      floors = [];
      deliveries = [];
      loadError = null;
      return;
    }
    const current = guard.begin();
    loading = true;
    void (async () => {
      try {
        const [f, d] = await Promise.all([
          listServiceFloors(chosen),
          listServiceDelivery(chosen),
        ]);
        if (!current()) return;
        floors = f;
        deliveries = d;
        loadError = null;
      } catch (cause) {
        if (!current()) return;
        floors = [];
        deliveries = [];
        loadError = unreadText(cause);
      } finally {
        if (current()) loading = false;
      }
    })();
  });

  async function saveFloor(event: SubmitEvent) {
    event.preventDefault();
    const minCenti = parseScaled(floorMinFte, 2);
    if (minCenti === null || minCenti < 1) {
      floorValidation = tf("common.badNumberAtLeast", {
        field: t("cap.floors.minFte"),
        min: 0.01,
        example: numberToInput(1.5),
      });
      return;
    }
    floorValidation = null;
    failed = await attempt(() =>
      setServiceFloor({
        service_ref: floorService,
        pool_pid: floorPool,
        critical: floorCritical,
        minimum_fte_centi: minCenti,
      }),
    );
    if (!failed) {
      localReload += 1;
      onChanged?.();
    }
  }

  async function removeFloor(pid: string) {
    failed = await attempt(() => deleteServiceFloor(pid));
    if (!failed) {
      localReload += 1;
      onChanged?.();
    }
  }

  async function saveDelivery(event: SubmitEvent) {
    event.preventDefault();
    failed = await attempt(() =>
      setServiceDelivery({
        organization_ref: org,
        unit_ref: deliveryUnit,
        service_ref: deliveryService,
        pool_pid: deliveryPool,
      }),
    );
    if (!failed) localReload += 1;
  }

  async function removeDelivery(pid: string) {
    failed = await attempt(() => deleteServiceDelivery(pid));
    if (!failed) localReload += 1;
  }
</script>

<section
  class="panel"
  data-testid="service-floors-panel"
  aria-labelledby="service-floors-heading"
>
  <h2 id="service-floors-heading">{t("cap.floors.title")}</h2>
  <p class="muted small">{t("cap.floors.lead")}</p>

  {#if loadError}
    <ErrorNote testid="service-floors-error" message={loadError} />
  {:else if loading && floors.length === 0 && deliveries.length === 0}
    <p>{t("common.loading")}</p>
  {:else}
    <h3>{t("cap.floors.floorsTitle")}</h3>
    {#if floors.length === 0}
      <p class="muted" data-testid="service-floors-none">
        {t("cap.floors.noFloors")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="service-floors-table">
          <thead>
            <tr>
              <th scope="col">{t("cap.floors.serviceRef")}</th>
              <th scope="col">{t("cap.pool")}</th>
              <th scope="col">{t("cap.floors.critical")}</th>
              <th scope="col" class="num">{t("cap.floors.minFte")}</th>
              <th scope="col">{t("common.actions")}</th>
            </tr>
          </thead>
          <tbody>
            {#each floors as row, i (row.pid)}
              <tr data-testid={`service-floor-row-${i}`}>
                <td><code>{row.service_ref}</code></td>
                <td>{row.pool_name ?? row.pool_pid}</td>
                <td>
                  {row.critical
                    ? t("cap.floors.criticalYes")
                    : t("cap.floors.criticalNo")}
                </td>
                <td class="num">{formatCentiFte(row.minimum_fte_centi)}</td>
                <td>
                  <button
                    type="button"
                    data-testid={`delete-floor-${i}`}
                    onclick={() => void removeFloor(row.pid)}
                  >
                    {t("common.remove")}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    <form
      class="form"
      data-testid="save-floor-form"
      onsubmit={(e) => void saveFloor(e)}
    >
      <label>
        {t("cap.floors.serviceRef")}
        <input
          bind:value={floorService}
          required
          data-testid="floor-service-ref"
        />
      </label>
      <label>
        {t("cap.pool")}
        <select bind:value={floorPool} required data-testid="floor-pool">
          <option value="" disabled></option>
          {#each pools as p (p.pid)}
            <option value={p.pid}>{p.name}</option>
          {/each}
        </select>
      </label>
      <label>
        {t("cap.floors.minFte")}
        <input
          inputmode="decimal"
          bind:value={floorMinFte}
          required
          data-testid="floor-min-fte"
        />
      </label>
      <label class="check">
        <input
          type="checkbox"
          bind:checked={floorCritical}
          data-testid="floor-critical"
        />
        {t("cap.floors.critical")}
      </label>
      <button type="submit" data-testid="save-floor">
        {t("cap.floors.saveFloor")}
      </button>
    </form>
    {#if floorValidation}
      <ErrorNote testid="floor-validation-error" message={floorValidation} />
    {/if}

    <h3>{t("cap.floors.deliveryTitle")}</h3>
    {#if deliveries.length === 0}
      <p class="muted" data-testid="service-delivery-none">
        {t("cap.floors.noDelivery")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="service-delivery-table">
          <thead>
            <tr>
              <th scope="col">{t("cap.floors.unitRef")}</th>
              <th scope="col">{t("cap.floors.serviceRef")}</th>
              <th scope="col">{t("cap.pool")}</th>
              <th scope="col">{t("common.actions")}</th>
            </tr>
          </thead>
          <tbody>
            {#each deliveries as row, i (row.pid)}
              <tr data-testid={`service-delivery-row-${i}`}>
                <td>{row.unit_ref}</td>
                <td><code>{row.service_ref}</code></td>
                <td>{row.pool_name}</td>
                <td>
                  <button
                    type="button"
                    data-testid={`delete-delivery-${i}`}
                    onclick={() => void removeDelivery(row.pid)}
                  >
                    {t("common.remove")}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    <form
      class="form"
      data-testid="save-delivery-form"
      onsubmit={(e) => void saveDelivery(e)}
    >
      <label>
        {t("cap.floors.unitRef")}
        <input
          bind:value={deliveryUnit}
          required
          data-testid="delivery-unit-ref"
        />
      </label>
      <label>
        {t("cap.floors.serviceRef")}
        <input
          bind:value={deliveryService}
          required
          data-testid="delivery-service-ref"
        />
      </label>
      <label>
        {t("cap.pool")}
        <select bind:value={deliveryPool} required data-testid="delivery-pool">
          <option value="" disabled></option>
          {#each pools as p (p.pid)}
            <option value={p.pid}>{p.name}</option>
          {/each}
        </select>
      </label>
      <button type="submit" data-testid="save-delivery">
        {t("cap.floors.saveDelivery")}
      </button>
    </form>
  {/if}

  <WriteResult {failed} />
</section>

<style>
  .small {
    font-size: 0.82rem;
  }
  .table-wrap {
    overflow-x: auto;
    margin-block: 0.75rem;
  }
  .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
</style>
