// What one organization or one question put on screen does not stay under the next, and a failed read is said rather than shown
// as nothing (WPM-R326, WPM-T885).
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import AssignmentsPanel from "../../src/lib/components/AssignmentsPanel.svelte";
import InternalFirstPanel from "../../src/lib/components/InternalFirstPanel.svelte";
import GradeDifferences from "../../src/lib/components/PositionGradeDifferences.svelte";
import ServiceFloorsPanel from "../../src/lib/components/ServiceFloorsPanel.svelte";
import Requisitions from "../../src/routes/requisitions/+page.svelte";
import Webhooks from "../../src/routes/webhooks/+page.svelte";

beforeEach(() =>
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2026-12-31T12:00:00Z") }),
);
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** Answer each request by the first pattern that matches it; `"held"` never answers. */
function service(routes: Array<[RegExp, unknown]>) {
  const asked: Array<{ method: string; url: string; body: unknown }> = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      asked.push({
        method: init?.method ?? "GET",
        url: String(url),
        body: init?.body ? JSON.parse(String(init.body)) : null,
      });
      const route = routes.find(([pattern]) => pattern.test(String(url)));
      const answer = route?.[1] ?? [];
      if (answer === "held") return new Promise<Response>(() => {});
      return typeof answer === "number"
        ? Response.json({ title: "no" }, { status: answer })
        : Response.json(answer);
    }),
  );
  return asked;
}

const differences = {
  organization: "a",
  reconciled_automatically: false,
  summary: {
    held_positions: 1,
    matched: 0,
    band_differs: 1,
    pay_point_differs: 0,
    unknown_post_grade: 0,
    unknown_holder_pay_position: 0,
  },
  differences: [
    {
      position_pid: "s1",
      cost_centre: "CC",
      position_number: "P1",
      title: "Seat",
      worker_pid: "w",
      worker_number: "E-9",
      post_grade: { scale: "s", band: "5", pay_point: 1 },
      holder_pay_position: { scale: "s", band: "6", step: 1 },
      difference: "band",
    },
  ],
};

describe("post grade differences", () => {
  it("takes the first organization's named rows down while the second's are being read", async () => {
    service([
      [/organization=a/, differences],
      [/organization=b/, "held"],
    ]);
    const view = render(GradeDifferences, { organization: "a" });
    await waitFor(() => screen.getByTestId("grade-diff-s1"));
    await view.rerender({ organization: "b" });
    expect(screen.queryByTestId("grade-diff-s1")).toBeNull();
  });

  it("says a failed read, and hides only from a caller it refuses", async () => {
    service([
      [/organization=a/, 500],
      [/organization=b/, 403],
    ]);
    const view = render(GradeDifferences, { organization: "a" });
    await waitFor(() => screen.getByTestId("grade-differences-error"));
    await view.rerender({ organization: "b" });
    // Saying nothing has no state to wait on: the refused read is given time to land.
    // eslint-disable-next-line no-restricted-syntax
    await new Promise((done) => setTimeout(done, 20));
    expect(screen.queryByTestId("grade-differences-error")).toBeNull();
    expect(screen.queryByTestId("grade-differences")).toBeNull();
  });
});

describe("service floors", () => {
  it("takes the first organization's floors down while the second's are being read", async () => {
    service([
      [
        /service-floors.*organization=a/,
        [
          {
            pid: "f1",
            service_ref: "service:a",
            pool_pid: "p",
            critical: true,
            minimum_fte_centi: 100,
          },
        ],
      ],
      [/organization=a/, []],
      [/organization=b/, "held"],
    ]);
    const view = render(ServiceFloorsPanel, { org: "a", pools: [] });
    await waitFor(() => screen.getByTestId("service-floors-table"));
    await view.rerender({ org: "b", pools: [] });
    expect(screen.queryByTestId("service-floors-table")).toBeNull();
  });
});

describe("internal-first evidence", () => {
  const report = {
    organization_ref: "a",
    month: "2027-01-01",
    slack_threshold_bp: 8000,
    check: {
      kind: "partner_request",
      requested_fte_centi: 100,
      total_matching_slack_centi: 0,
      matching_pools: [],
      reason_required: false,
    },
    advisory: "",
  };

  it("sends the first of the month, and drops the evidence when the question changes", async () => {
    const asked = service([
      [/internal-first\?/, report],
      [/internal-first$/, report],
    ]);
    const view = render(InternalFirstPanel, {
      org: "a",
      pools: [{ pid: "p", name: "Nurses" }],
    });
    await fireEvent.change(screen.getByTestId("if-pool"), {
      target: { value: "p" },
    });
    await fireEvent.input(screen.getByTestId("if-month"), {
      target: { value: "2027-01" },
    });
    await fireEvent.submit(screen.getByTestId("internal-first-check-form"));
    await waitFor(() => screen.getByTestId("if-check-result"));
    const check = asked.find(
      (r) =>
        r.url.includes("internal-first?") ||
        (r.method === "POST" && r.url.includes("internal-first")),
    )!;
    expect(
      decodeURIComponent(check.url) + JSON.stringify(check.body),
    ).toContain("2027-01-01");
    await fireEvent.input(screen.getByTestId("if-fte"), {
      target: { value: "2" },
    });
    expect(screen.queryByTestId("if-check-result")).toBeNull();
    await fireEvent.submit(screen.getByTestId("internal-first-check-form"));
    await waitFor(() => screen.getByTestId("if-check-result"));
    await view.rerender({ org: "b", pools: [] });
    expect(screen.queryByTestId("if-check-result")).toBeNull();
  });
});

describe("assignments", () => {
  const held = (starts_on: string) => ({
    worker_pid: "w",
    fte_total: 100,
    assignments: [
      {
        pid: "a1",
        job_title: "Nurse",
        department: "Ward",
        fte_percent: 100,
        current: true,
        starts_on,
      },
    ],
  });

  it("says a read that found nothing to read rather than leaving the panel out", async () => {
    service([[/assignments/, 404]]);
    render(AssignmentsPanel, { workerPid: "w" });
    await waitFor(() => screen.getByTestId("assignments-error"));
  });

  it("explains that a grade on an assignment started today can be changed from tomorrow", async () => {
    service([[/assignments/, held("2026-12-31")]]);
    render(AssignmentsPanel, { workerPid: "w", canWrite: true });
    await waitFor(() => screen.getByTestId("assignment-grade-from-tomorrow"));
  });

  it("says nothing of the kind about an older assignment", async () => {
    service([[/assignments/, held("2026-01-05")]]);
    render(AssignmentsPanel, { workerPid: "w", canWrite: true });
    await waitFor(() => screen.getByTestId("assignment-grade-form"));
    expect(screen.queryByTestId("assignment-grade-from-tomorrow")).toBeNull();
  });
});

describe("webhook delivery log", () => {
  const subscription = (pid: string) => ({
    pid,
    name: pid,
    url: "https://hooks.example.org",
    active: true,
    secret_set: true,
    deliveries: { pending: 0, delivered: 0, rejected: 0, given_up: 1 },
  });
  const row = (n: number) => ({
    pid: `d${n}`,
    kind: "k",
    urn: "urn:x",
    status: "given_up",
    attempts: 1,
    last_status: null,
    last_error: null,
    replay_of: null,
    created_at: "2026-12-30T00:00:00Z",
    delivered_at: null,
  });

  it("does not leave one subscription's deliveries selectable under another", async () => {
    service([
      [/webhook-subscriptions\/A\/deliveries/, [row(1)]],
      [/webhook-subscriptions\/B\/deliveries/, "held"],
      [
        /webhook-subscriptions/,
        { subscriptions: [subscription("A"), subscription("B")] },
      ],
    ]);
    render(Webhooks);
    await waitFor(() => screen.getByTestId("delivery-d1"));
    await fireEvent.click(screen.getByTestId("inspect-B"));
    expect(screen.queryByTestId("delivery-d1")).toBeNull();
  });

  it("asks for the most the service gives, and says when there may be more", async () => {
    const asked = service([
      [/deliveries/, Array.from({ length: 500 }, (_, i) => row(i))],
      [/webhook-subscriptions/, { subscriptions: [subscription("A")] }],
    ]);
    render(Webhooks);
    await waitFor(() => screen.getByTestId("deliveries-cut"), {
      timeout: 30_000,
    });
    expect(asked.some((r) => r.url.includes("limit=500"))).toBe(true);
  }, 60_000);
});

describe("requisitions", () => {
  it("says the role profiles could not be read, and reads them again when asked", async () => {
    const asked = service([[/role-profiles/, 500]]);
    render(Requisitions);
    await fireEvent.change(screen.getByTestId("req-basis"), {
      target: { value: "contractor" },
    });
    await waitFor(() => screen.getByTestId("req-profiles-error"));
    const before = asked.filter((r) => r.url.includes("role-profiles")).length;
    await fireEvent.click(screen.getByTestId("req-profiles-retry"));
    await waitFor(() =>
      expect(
        asked.filter((r) => r.url.includes("role-profiles")).length,
      ).toBeGreaterThan(before),
    );
  });
});
