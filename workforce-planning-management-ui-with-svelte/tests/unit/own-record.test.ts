// @vitest-environment node
// What a person does on their own record goes by `/me`, naming which of their records is meant (WPM-D269); the reference policy
// refuses them the worker's route (WPM-T761, WPM-T783).

import { afterEach, describe, expect, it, vi } from "vitest";

import * as wpm from "../../src/lib/api/wpm";

/** The calls made while `action` runs, as "METHOD path body". */
async function sent(action: () => Promise<unknown>): Promise<string[]> {
  const calls: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string | URL, init?: RequestInit) => {
      const path = String(url).replace(/^.*\/api\/proxy/, "");
      calls.push(
        [init?.method ?? "GET", path, init?.body ?? ""].join(" ").trim(),
      );
      return new Response("{}", {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }),
  );
  await action();
  return calls;
}

afterEach(() => vi.unstubAllGlobals());

describe("a person's own record", () => {
  const adjustment = {
    category: "equipment",
    barrier: "b",
    impact: "i",
    adjustment: "a",
  };
  const claim = { title: "Train", currency: "GBP" };
  const item = {
    incurred_on: "2026-03-02",
    category: "travel",
    amount_minor: 5,
  };

  it("is named in the address for what creates something on it", async () => {
    for (const [action, own, hr] of [
      [
        (mine: boolean) => wpm.acknowledgeWellbeing("w1", "e1", "done", mine),
        "POST /me/wellbeing-acknowledgements?worker=w1",
        "POST /workers/w1/wellbeing-acknowledgements",
      ],
      [
        (mine: boolean) => wpm.createAdjustmentRequest("w1", adjustment, mine),
        "POST /me/adjustment-requests?worker=w1",
        "POST /workers/w1/adjustment-requests",
      ],
      [
        (mine: boolean) =>
          wpm.expressMobilityInterest("w1", { role_profile_pid: "r1" }, mine),
        "POST /me/mobility-interests?worker=w1",
        "POST /workers/w1/mobility-interests",
      ],
      [
        (mine: boolean) => wpm.createExpenseClaim("w1", claim, mine),
        "POST /me/expense-claims?worker=w1",
        "POST /workers/w1/expense-claims",
      ],
      [
        (mine: boolean) =>
          wpm.addBackup("w1", { backup_pid: "w2", priority: 1 }, mine),
        "POST /me/backups?worker=w1",
        "POST /workers/w1/backups",
      ],
    ] as const) {
      expect((await sent(() => action(true)))[0]).toContain(own);
      expect((await sent(() => action(false)))[0]).toContain(hr);
    }
  });

  it("is named by every call of My details and the profile's own panels (WPM-T814)", async () => {
    const calls = await sent(async () => {
      await wpm.getMyContactDetails("w2");
      await wpm.setMyContactDetails("w2", {});
      await wpm.clearMyContactDetails("w2");
      await wpm.getMyCountries("w2");
      await wpm.myEmergencyContacts.list("w2");
      await wpm.getMyTimeOff("w2", 2026);
      await wpm.requestMyLeave("w2", {
        kind: "annual",
        start_on: "2026-12-24",
        end_on: "2026-12-24",
      });
      await wpm.cancelMyLeave("w2", "l1");
      await wpm.listMyFlexibleRequests("w2");
      await wpm.actOnFlexibleRequest("w2", "f1", "withdraw");
      await wpm.getMyResignation("w2");
      await wpm.logMyResignation("w2", { proposed_last_day: "2026-12-31" });
      await wpm.withdrawMyResignation("w2");
      await wpm.getMyEquality("w2");
      await wpm.declareMyEquality("w2", {});
      await wpm.withdrawMyEquality("w2", "age_band");
      await wpm.getMyHealthRequirements("w2");
      await wpm.getMyPolicies("w2");
      await wpm.acknowledgePolicy("w2", "v1");
      await wpm.listMyCredentials("w2");
      await wpm.issueMyCredential("w2", "e1");
      await wpm.revokeMyCredential("w2", "c1");
      await wpm.listMyPayInformationRequests("w2");
      await wpm.askForPayInformation("w2");
    });
    expect(calls).toHaveLength(24);
    for (const call of calls)
      expect(call).toMatch(/^[A-Z]+ \/me\/[^ ?]+\?worker=w2(&year=2026)?( |$)/);
  });

  it("needs no naming for one row, which belongs to one record", async () => {
    expect(
      await sent(async () => {
        await wpm.withdrawMobilityInterest("i1", true);
        await wpm.addExpenseItem("c1", item, true);
        await wpm.removeExpenseItem("x1", true);
        await wpm.moveMyExpenseClaim("c1", "submit");
      }),
    ).toEqual([
      "DELETE /me/mobility-interests/i1",
      `POST /me/expense-claims/c1/items ${JSON.stringify(item)}`,
      "DELETE /me/expense-items/x1",
      "POST /me/expense-claims/c1/submit",
    ]);
  });

  it("answers a 360 as the caller, without sending a rater", async () => {
    expect(
      await sent(() => wpm.respondAppraisal("a1", "w1", { c: 4 }, "ok", true)),
    ).toEqual([
      'POST /me/appraisals/a1/responses?worker=w1 {"scores":{"c":4},"comment":"ok"}',
    ]);
  });

  it("never puts who answered a pulse survey in the address, which other systems log", async () => {
    const [own] = await sent(() => wpm.submitPulse("s1", "w1", 4, true));
    expect(own).toBe(
      'POST /me/pulse-surveys/s1/responses {"worker_pid":"w1","score":4}',
    );
  });
});

describe("what the caller may do", () => {
  it("is nothing when it cannot be learned", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("{}", { status: 500 })),
    );
    expect(await wpm.workerAccess("w1")).toEqual({
      write: false,
      manage: false,
    });
  });
});
