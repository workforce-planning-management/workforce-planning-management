// Which organization an HR panel reads, for a person who belongs to several (WPM-T803). The panel cannot know beforehand where they are HR: the
// service says so by refusing the others. So an organization that is refused is no longer offered, and the next one is read.

import { page } from "$app/state";

export function offeredOrganizations() {
  let refused = $state<string[]>([]);
  let chosen = $state("");
  const offered = $derived(
    ((page.data.scope ?? []) as string[]).filter((o) => !refused.includes(o)),
  );
  const current = $derived(
    offered.includes(chosen) ? chosen : (offered[0] ?? ""),
  );
  return {
    /** Those not refused so far. */
    get offered() {
      return offered;
    },
    /** The one to read, or "" when every one was refused or there is none: the panel is then not there. */
    get current() {
      return current;
    },
    set current(organization: string) {
      chosen = organization;
    },
    /** The service answered 403 for this one. */
    refuse(organization: string) {
      refused = [...refused, organization];
    },
  };
}
