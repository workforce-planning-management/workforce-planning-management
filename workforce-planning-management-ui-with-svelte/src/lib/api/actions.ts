// One key for one action until it succeeds (WPM-R326, WPM-D272). Pure: the key maker and the clock are passed in.
//
// An action is what a request says: its method, its path and its body. While it is under way, the same action again is the same press
// again, and shares its answer. After a failure (a dropped connection, a gateway's error) nobody knows whether it happened, so the same
// action again goes out under the same key and the service replays the first answer instead of doing it twice. A changed form is a
// different action with a key of its own.

/** How long after a failure the same action is still taken as a retry, in milliseconds (ten minutes). */
export const RETRY_WITHIN_MS = 10 * 60 * 1000;

export class Actions {
  private readonly running = new Map<string, Promise<unknown>>();
  private readonly failed = new Map<
    string,
    { key: string; at: number; order: number }
  >();
  private readonly watchers = new Set<(running: number) => void>();
  private order = 0;
  private readonly newKey: () => string;
  private readonly now: () => number;

  constructor(newKey: () => string, now: () => number = Date.now) {
    this.newKey = newKey;
    this.now = now;
  }

  /** Do `action` once. `send` is given the key to send it under. */
  once<T>(action: string, send: (key: string) => Promise<T>): Promise<T> {
    const underWay = this.running.get(action);
    if (underWay) return underWay as Promise<T>;
    const started = ++this.order;
    const before = this.failed.get(action);
    const retry =
      before !== undefined && this.now() - before.at < RETRY_WITHIN_MS;
    const key = retry ? before.key : this.newKey();
    const sending = send(key).then(
      (answer) => {
        this.finished(action);
        this.failed.delete(action);
        // Something else has been done since those failed, so the same words again may well mean "do it again" (add, remove, add):
        // a replay would then say that it was done when it was not.
        for (const [other, failure] of this.failed)
          if (failure.order < started) this.failed.delete(other);
        return answer;
      },
      (cause: unknown) => {
        this.finished(action);
        this.failed.set(action, { key, at: this.now(), order: ++this.order });
        for (const [other, failure] of this.failed)
          if (this.now() - failure.at >= RETRY_WITHIN_MS)
            this.failed.delete(other);
        throw cause;
      },
    );
    this.running.set(action, sending);
    this.tell();
    return sending;
  }

  /** Be told how many actions are under way, now and at each change. Returns how to stop. */
  watch(told: (running: number) => void): () => void {
    this.watchers.add(told);
    told(this.running.size);
    return () => this.watchers.delete(told);
  }

  private finished(action: string) {
    this.running.delete(action);
    this.tell();
  }

  private tell() {
    for (const told of this.watchers) told(this.running.size);
  }
}
