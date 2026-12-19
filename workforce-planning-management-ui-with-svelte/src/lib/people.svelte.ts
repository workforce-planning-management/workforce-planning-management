// The people a picker offers (WPM-T721). The service serves workers a page at a time, so a picker built on one read
// offered only the first page and never said so. This holds the pages read so far and whether more follow; the picker
// shows `MorePeople` beside it, which says the list is cut and offers the next page. The page logic is `paged.ts`'s.

import { listWorkersPage } from "#lib/api/wpm.js";
import type { Worker } from "#lib/api/types.js";
import { messageOf } from "#lib/loader.svelte.js";
import {
  readNext,
  readPages,
  type PageReader,
  type Paged,
} from "#lib/paged.js";

export function createPeople(
  filters: { department?: string; status?: string } = {},
  read: PageReader<Worker> = (limit, cursor) =>
    listWorkersPage({ ...filters, limit, cursor }),
) {
  let held = $state<Paged<Worker>>({ items: [], next: null, more: false });
  let loadingMore = $state(false);
  let moreError = $state<string | null>(null);
  let pages = 1;

  return {
    get items() {
      return held.items;
    },
    /** More people exist than the picker holds. */
    get more() {
      return held.more;
    },
    get loadingMore() {
      return loadingMore;
    },
    get moreError() {
      return moreError;
    },
    /** Read from the first page, keeping as many pages as were asked for; a failure is the caller's to show. */
    async load(): Promise<Worker[]> {
      held = await readPages(read, pages);
      moreError = null;
      return held.items;
    },
    /** Add the next page; the people already offered stay if it fails. */
    async showMore(): Promise<Worker[]> {
      loadingMore = true;
      moreError = null;
      try {
        held = await readNext(read, held);
        pages += 1;
      } catch (cause) {
        moreError = messageOf(cause);
      } finally {
        loadingMore = false;
      }
      return held.items;
    },
  };
}

export type People = ReturnType<typeof createPeople>;
