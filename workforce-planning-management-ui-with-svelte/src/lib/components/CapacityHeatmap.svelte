<!--
  The capacity heatmap (WPM-R56 to R60): skill pools down the side, months across. Each cell gives
  supply / demand in FTE, and its result as a mark and a word as well as a colour. A month that
  cannot be said is `unknown` (dashed, "?"): it is never drawn as a zero and never as a pass.
-->
<script lang="ts">
  import { formatCentiFte, formatMonth } from "#lib/locale-format.js";
  import type { CellStatus } from "#lib/api/wpm.js";
  import { t, tf } from "#lib/i18n.svelte.js";
  import { stateLabel } from "#lib/stateLabel.js";

  type Pool = {
    name: string;
    over_months: number;
    unknown_months: number;
    below_floor_months?: number;
    /** False when a linked application has sent no demand: its figure is not known, and is never shown as 0 (WPM-D141). */
    demand_known?: boolean;
    cells: Array<{
      month: string;
      supply_centi: number;
      demand_centi: number;
      status: CellStatus;
      below_floor?: boolean;
      floor_unknown?: boolean;
    }>;
  };

  let { months, pools }: { months: string[]; pools: Pool[] } = $props();

  const MARK: Record<CellStatus, string> = {
    fits: "✓",
    fits_with_partners: "✓+",
    over: "✕",
    unknown: "?",
  };
  const fte = (centi: number) => formatCentiFte(centi);
  const label = (month: string) => formatMonth(month);
</script>

<div class="scroll" data-testid="heatmap">
  <!-- Plain table: a heat map matrix with one column per month and styled status cells, not a sortable list. -->
  <table class="heat">
    <thead>
      <tr>
        <th>{t("cap.pool")}</th>
        {#each months as m (m)}<th>{label(m)}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each pools as pool (pool.name)}
        <tr data-testid="heat-row">
          <th scope="row" class="name">
            {pool.name}
            <span class="muted small">
              {tf("cap.overMonths", { over: pool.over_months, unknown: pool.unknown_months })}
              {#if (pool.below_floor_months ?? 0) > 0}
                {" · "}
                <span class="floor-count" data-testid="pool-below-floor-count">
                  {tf("cap.belowFloorMonths", { count: pool.below_floor_months ?? 0 })}
                </span>
              {/if}
            </span>
          </th>
          {#each pool.cells as cell (cell.month)}
            <td
              class={["cell", cell.status, cell.below_floor === true && "below-floor"]}
              data-status={cell.status}
              data-below-floor={cell.below_floor === true ? "true" : undefined}
              data-testid="heat-cell"
            >
              <span class="mark" aria-hidden="true">{MARK[cell.status]}</span>
              <span class="word">{stateLabel(cell.status)}</span>
              <span class="nums">{fte(cell.supply_centi)} / {pool.demand_known === false ? "?" : fte(cell.demand_centi)}</span>
              {#if cell.below_floor === true}
                <span class="floor-warn" data-testid="cell-below-floor">
                  <span aria-hidden="true">! </span>{t("cap.belowFloor")}
                </span>
              {:else if cell.floor_unknown === true}
                <!-- A floor that could not be checked is not a floor that is met (WPM-T883). -->
                <span class="floor-warn" data-testid="cell-floor-unknown">
                  <span aria-hidden="true">? </span>{t("cap.floorUnknown")}
                </span>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .scroll {
    overflow-x: auto;
  }
  .heat {
    min-width: 36rem;
  }
  .name {
    text-transform: none;
    letter-spacing: normal;
    font-size: 0.92rem;
    color: var(--ink);
    white-space: nowrap;
  }
  .small {
    display: block;
    font-size: 0.75rem;
    font-weight: 400;
  }
  .cell {
    text-align: center;
    color: var(--ink);
    border: 1px solid var(--line);
    min-width: 5.5rem;
    line-height: 1.25;
  }
  .mark {
    display: block;
    font-weight: 700;
  }
  .word {
    display: block;
    font-size: 0.72rem;
  }
  .nums {
    display: block;
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
    /* Not `--muted`: on the tinted cells it falls below 4.5:1 (WCAG 1.4.3). */
    color: var(--ink);
  }
  /* Tints are mixed into the panel colour so they read in light and dark themes alike. */
  .fits {
    background: color-mix(in srgb, var(--state-available) 20%, var(--panel));
  }
  .fits_with_partners {
    background: color-mix(in srgb, var(--state-cleaning) 20%, var(--panel));
  }
  .over {
    background: color-mix(in srgb, var(--state-closed) 28%, var(--panel));
    border-color: var(--state-closed);
  }
  .unknown {
    background: repeating-linear-gradient(
      135deg,
      color-mix(in srgb, var(--state-reserved) 22%, var(--panel)) 0 6px,
      var(--panel) 6px 12px
    );
    border: 1px dashed var(--state-reserved);
  }
  .below-floor {
    box-shadow: inset 0 0 0 2px var(--state-closed);
  }
  .floor-warn {
    display: block;
    margin-block-start: 0.2rem;
    font-size: 0.7rem;
    font-weight: 700;
    color: var(--ink);
  }
  .floor-count {
    font-weight: 600;
    color: var(--ink);
  }
</style>
