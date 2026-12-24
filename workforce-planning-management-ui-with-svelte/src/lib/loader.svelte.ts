import { ApiError } from "./api/client";
import { errorText } from "./write";

// One way to load: the data, the error and the loading flag in one place, and a guard so a slow
// response to an earlier request can never overwrite the answer to a later one (WPM-T260).
// Navigating from one worker to another, or changing a filter, starts a new load; whatever the
// first one brings back is dropped.

/**
 * What a page says about a secondary read that did not arrive, or `null` when there is nothing to say: a caller the
 * service refuses (`403`) is not told that something broke, only a read that really failed is (WPM-T779).
 */
export const unreadText = (cause: unknown): string | null =>
  cause instanceof ApiError && cause.status === 403 ? null : errorText(cause);

/** Hands out a ticket per load; only the newest ticket is still current. */
export function latestOnly() {
  let newest = 0;
  return {
    /** Start a load. The returned function says whether this load is still the newest. */
    begin(): () => boolean {
      const mine = ++newest;
      return () => mine === newest;
    },
  };
}

/** The message a person sees for a failed load: the catalogue's words for the status (WPM-T261). */
export const messageOf = errorText;

/**
 * A load that cannot be overtaken: `fetcher` reads, `apply` puts the answer where the page keeps it, `fail`
 * says what to do with a failure. If another call starts before this one answers, this one's answer or failure
 * is dropped. Use it where a page or panel keeps its own state and only needs the guard; `createLoader` is the
 * same thing with the state kept for you.
 */
export function guardedLoad<T>(
  fetcher: () => Promise<T>,
  apply: (answer: T) => void,
  fail: (cause: unknown) => void,
): () => Promise<void> {
  const guard = latestOnly();
  return async () => {
    const current = guard.begin();
    try {
      const answer = await fetcher();
      if (current()) apply(answer);
    } catch (cause) {
      if (current()) fail(cause);
    }
  };
}

export interface Loader<T> {
  /** The last answer that is still current; `null` until one arrives. */
  readonly data: T | null;
  /** The message of the newest load, when it failed. */
  readonly error: string | null;
  /** True while the newest load is in flight. */
  readonly loading: boolean;
  /** Fetch again. A load that is overtaken by a newer one is discarded, answer or error. */
  load(): Promise<void>;
  /** Replace the data (an optimistic edit, or a write that returns the new row). */
  set(value: T): void;
}

/**
 * Own the loading, error and data of one fetch. Call `load()` from an `$effect` that reads
 * what the fetch depends on, and from the handlers that change it.
 *
 * The fetch runs untracked by the effect only if it reads its inputs before the first `await`;
 * read them in the effect body, as in `$effect(() => { void pid; void loader.load(); })`.
 */
export function createLoader<T>(fetcher: () => Promise<T>): Loader<T> {
  let data = $state<T | null>(null) as T | null;
  let error = $state<string | null>(null);
  let loading = $state(false);
  const guard = latestOnly();

  return {
    get data() {
      return data;
    },
    get error() {
      return error;
    },
    get loading() {
      return loading;
    },
    set(value: T) {
      data = value;
    },
    async load() {
      const current = guard.begin();
      loading = true;
      try {
        const answer = await fetcher();
        if (!current()) return;
        data = answer;
        error = null;
      } catch (cause) {
        if (!current()) return;
        error = messageOf(cause);
      } finally {
        if (current()) loading = false;
      }
    },
  };
}

/** One part of a page: how it is read, where the answer goes, and what it shows when the read failed. */
export interface Section {
  read(): Promise<unknown>;
  show(answer: unknown): void;
  clear(): void;
}

/** A {@link Section} of answers of type `T`; `empty` is what a failed read leaves, beside its message. */
export function section<T>(
  read: () => Promise<T>,
  show: (answer: T) => void,
  empty: () => T,
): Section {
  return {
    read,
    show: (answer) => show(answer as T),
    clear: () => show(empty()),
  };
}

/**
 * A page made of parts that are read apart: `refresh("leave")` reads one again after a change to it, and leaves the others
 * alone (WPM-R328). Each part shows as soon as its own answer arrives, and only its newest answer counts. `say` gets the
 * message of a part that failed and what went wrong, or `null`. `drop` forgets every answer still under way, for a page that moved to another record.
 */
export function createSections<K extends string>(
  sections: Record<K, Section>,
  say: (name: K, message: string | null, cause?: unknown) => void,
) {
  const names = Object.keys(sections) as K[];
  const guards = Object.fromEntries(
    names.map((name) => [name, latestOnly()]),
  ) as Record<K, ReturnType<typeof latestOnly>>;
  return {
    async refresh(...only: K[]): Promise<void> {
      await Promise.all(
        (only.length ? only : names).map(async (name) => {
          const current = guards[name].begin();
          try {
            const answer = await sections[name].read();
            if (!current()) return;
            sections[name].show(answer);
            say(name, null);
          } catch (cause) {
            if (!current()) return;
            sections[name].clear();
            say(name, messageOf(cause), cause);
          }
        }),
      );
    },
    drop(): void {
      for (const name of names) guards[name].begin();
    },
    /** Moved to another record: forget every answer, shown or under way, so that none stands under the new record's name. */
    reset(): void {
      for (const name of names) {
        guards[name].begin();
        sections[name].clear();
        say(name, null);
      }
    },
  };
}

export type Settled<T> =
  { value: T; error: null } | { value: null; error: string };

/**
 * Run independent loads together and keep each one's outcome apart: a failed secondary panel
 * reports its own error and the others still show.
 */
export async function settleEach<
  T extends Record<string, () => Promise<unknown>>,
>(
  fetchers: T,
): Promise<{ [K in keyof T]: Settled<Awaited<ReturnType<T[K]>>> }> {
  const out = {} as { [K in keyof T]: Settled<Awaited<ReturnType<T[K]>>> };
  await Promise.all(
    (Object.keys(fetchers) as (keyof T)[]).map(async (key) => {
      try {
        out[key] = { value: (await fetchers[key]!()) as never, error: null };
      } catch (cause) {
        out[key] = { value: null, error: messageOf(cause) };
      }
    }),
  );
  return out;
}
