<!--
  What is waiting for you (WPM-R232): your unread notifications about a goal or a PADR, each linked to the page where it is done. They
  say what is waiting and nothing more (WPM-D23). With nothing waiting, the panel is not there.
-->
<script lang="ts">
  import { page } from "$app/state";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import { listNotifications, markNotificationRead, type Notification } from "#lib/api/wpm.js";
  import { myRecords, recordHref } from "#lib/my-records.js";
  import { l, t } from "#lib/i18n.svelte.js";

  // Every record of theirs, each item leading to the page about the record it is for (WPM-D269).
  const records = $derived(myRecords(page.data));
  type Item = Notification & { worker: string };

  let rows = $state<Item[]>([]);
  let error = $state<string | null>(null);

  const about = (path: string) => (row: Item) => recordHref(path, records, row.worker);
  function padrLink(row: Item): string {
    return row.data["padr_pid"] ? `/me/padr/${String(row.data["padr_pid"])}` : about("/me/padr")(row);
  }

  const shown: Record<string, { text: () => string; href: (row: Item) => string }> = {
    goal_waiting: { text: () => t("notif.goalWaiting"), href: about("/me/goals") },
    course_requested: { text: () => t("notif.courseRequested"), href: about("/me/goals") },
    course_decided: { text: () => t("notif.courseDecided"), href: about("/me/goals") },
    padr_opened: { text: () => t("notif.padrOpened"), href: padrLink },
    padr_to_sign: { text: () => t("notif.padrToSign"), href: padrLink },
  };

  const load = guardedLoad(
    async () => {
      const own = records.map((m) => m.worker_pid ?? "");
      const lists = await Promise.all(own.map((worker) => listNotifications(worker)));
      return lists.flatMap((list, i) => list.map((row) => ({ ...row, worker: own[i] ?? "" })));
    },
    (found) => {
      rows = found.filter((row) => row.read_at === null && row.kind in shown);
    },
    (cause) => {
      error = errorText(cause);
    },
  );

  $effect(() => {
    void records;
    void load();
  });

  async function dismiss(pid: string) {
    error = null;
    try {
      await markNotificationRead(pid);
      await load();
    } catch (cause) {
      error = errorText(cause);
    }
  }
</script>

{#if error}<ErrorNote testid="waiting-error" message={error} />{/if}
{#if rows.length > 0}
  <section class="panel" data-testid="waiting-for-you">
    <h2>{t("notif.waitingForYou")}</h2>
    <ul>
      {#each rows as row (row.pid)}
        <li data-testid="waiting-item">
          <a href={l(shown[row.kind]?.href(row) ?? "/me")}>{shown[row.kind]?.text()}</a>
          <button type="button" onclick={() => void dismiss(row.pid)}>{t("notif.markRead")}</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}
