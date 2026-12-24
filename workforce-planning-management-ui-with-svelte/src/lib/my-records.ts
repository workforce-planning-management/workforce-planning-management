// The person's own worker records, one for each organization that employs them, and which of them a page is about (WPM-D269).

export interface MyRecord {
  pid: string;
  organization_ref: string;
  worker_pid: string | null;
}

/** The records in the layout's data: a membership with no worker record is not one. */
export function myRecords(data: Record<string, unknown>): MyRecord[] {
  return ((data["organizations"] ?? []) as MyRecord[]).filter(
    (m) => m.worker_pid,
  );
}

/** The record chosen, when it is one of the person's own; the first one otherwise, and "" for someone with none. */
export function recordPid(records: MyRecord[], chosen: string | null): string {
  return (
    (records.find((m) => m.worker_pid === chosen) ?? records[0])?.worker_pid ??
    ""
  );
}

/** A page of the person's own, about this record. Someone with one record gets the plain address. */
export function recordHref(
  path: string,
  records: MyRecord[],
  workerPid: string,
): string {
  return records.length > 1 && records.some((m) => m.worker_pid === workerPid)
    ? `${path}?worker=${workerPid}`
    : path;
}
