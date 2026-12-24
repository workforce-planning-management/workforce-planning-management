// The panels on a person's page that compare skills with roles: what each says, what it sends, and that a refusal is said and loses nothing
// (WPM-T803). The API is stubbed by path; a path without a stub answers 404, so a wrong address fails the test.

import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import CareerHistory from "../../src/lib/components/CareerHistory.svelte";
import Mobility from "../../src/lib/components/Mobility.svelte";
import ReviewGoals from "../../src/lib/components/ReviewGoals.svelte";
import RoleGap from "../../src/lib/components/RoleGap.svelte";
import SkillGaps from "../../src/lib/components/SkillGaps.svelte";
import TrendChart from "../../src/lib/components/TrendChart.svelte";

type Answer = unknown | ((body: unknown) => unknown);
const refused = (status: number, description: string) =>
  new Response(JSON.stringify({ error: "refused", description }), {
    status,
    headers: { "content-type": "application/json" },
  });

/** Stub the API: "METHOD /path?query" → the answer, or a function of the body. Gives back the writes, in order. */
function api(answers: Record<string, Answer>): string[] {
  const writes: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string | URL, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      const path = String(url).replace(/^.*\/api\/proxy/, "");
      if (method !== "GET")
        writes.push(`${method} ${path} ${init?.body ?? ""}`.trim());
      const key = `${method} ${path}`;
      if (!(key in answers)) return refused(404, `no stub for ${key}`);
      const answer = answers[key];
      const body =
        typeof answer === "function"
          ? (answer as (b: unknown) => unknown)(
              init?.body ? JSON.parse(String(init.body)) : null,
            )
          : answer;
      return body instanceof Response
        ? body
        : new Response(JSON.stringify(body), {
            status: 200,
            headers: { "content-type": "application/json" },
          });
    }),
  );
  return writes;
}

afterEach(() => vi.unstubAllGlobals());

describe("Mobility", () => {
  const ratio = (numerator: number, denominator: number) => ({
    numerator,
    denominator,
    value: numerator / denominator,
  });
  const reads = (interests: () => unknown) => ({
    "GET /workers/w1/role-matches": {
      derivation: "Declared skills against each role.",
      roles: [
        {
          role_profile_pid: "p1",
          job_title: "Data engineer",
          requirements: 4,
          fit: { critical_met: ratio(1, 2), all_met: ratio(3, 4) },
        },
        {
          role_profile_pid: "p2",
          job_title: "Test lead",
          requirements: 0,
          fit: { critical_met: null, all_met: null },
        },
      ],
    },
    "GET /workers/w1/opportunities": {
      derivation: "",
      opportunities: [
        {
          requisition_pid: "q1",
          job_title: "Platform engineer",
          department: "engineering",
          status: "open",
          fit: null,
        },
      ],
    },
    "GET /workers/w1/mobility-interests": interests,
  });

  it("shows each fit with its workings, and an unknown fit as a dash, never 0%", async () => {
    api(reads(() => []));
    render(Mobility, { workerPid: "w1" });
    const panel = await screen.findByTestId("mobility");
    const row = (name: string) =>
      within(panel).getByText(name).closest("tr")!.textContent;
    expect(row("Data engineer")).toMatch(/50% \(1\/2\).*75% \(3\/4\)/s);
    expect(row("Test lead")).toContain("—");
    expect(row("Platform engineer")).toContain("—");
    expect(panel.textContent).not.toMatch(/\b0%/);
  });

  it("records an interest in a role and in a vacancy, and takes one back", async () => {
    let mine: unknown[] = [];
    const writes = api({
      ...reads(() => mine),
      "POST /workers/w1/mobility-interests": (body: unknown) => {
        const { role_profile_pid, requisition_pid } = body as Record<
          string,
          string
        >;
        mine = [
          ...mine,
          {
            pid: `i-${role_profile_pid ?? requisition_pid}`,
            kind: role_profile_pid ? "role" : "requisition",
            target_pid: role_profile_pid ?? requisition_pid,
            title: "Chosen",
            note: null,
          },
        ];
        return { pid: "new" };
      },
      "DELETE /mobility-interests/i-p1": () => {
        mine = mine.filter((i) => (i as { pid: string }).pid !== "i-p1");
        return {};
      },
    });
    render(Mobility, { workerPid: "w1" });
    const panel = await screen.findByTestId("mobility");
    const press = (name: string) =>
      fireEvent.click(
        within(within(panel).getByText(name).closest("tr")!).getByRole(
          "button",
        ),
      );
    await press("Data engineer");
    await waitFor(() =>
      expect(screen.getByTestId("mobility-interests").children).toHaveLength(1),
    );
    expect(
      within(panel)
        .getByText("Data engineer")
        .closest("tr")!
        .querySelector("button"),
    ).toBeNull();
    await press("Platform engineer");
    await waitFor(() =>
      expect(screen.getByTestId("mobility-interests").children).toHaveLength(2),
    );
    await fireEvent.click(
      within(screen.getByTestId("mobility-interests")).getAllByRole(
        "button",
      )[0]!,
    );
    await waitFor(() =>
      expect(screen.getByTestId("mobility-interests").children).toHaveLength(1),
    );
    expect(writes).toEqual([
      'POST /workers/w1/mobility-interests {"role_profile_pid":"p1"}',
      'POST /workers/w1/mobility-interests {"requisition_pid":"q1"}',
      "DELETE /mobility-interests/i-p1",
    ]);
  });

  it("says why an interest was refused, and still offers it", async () => {
    api({
      ...reads(() => []),
      "POST /workers/w1/mobility-interests": () =>
        refused(422, "That vacancy has closed."),
    });
    render(Mobility, { workerPid: "w1" });
    const panel = await screen.findByTestId("mobility");
    await fireEvent.click(
      within(panel).getAllByRole("button", { name: "I'm interested" })[0]!,
    );
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(
      within(panel).getAllByRole("button", { name: "I'm interested" }),
    ).toHaveLength(3);
  });
});

describe("RoleGap", () => {
  const gap = {
    derivation: "Declared level against the requirement.",
    worker_pid: "w1",
    role: { pid: "p1", job_title: "Data engineer" },
    requirements: [
      {
        skill_pid: "s1",
        skill: "Rust",
        importance: "critical",
        min_proficiency: 4,
        declared: 2,
        grade: "below",
        shortfall: 2,
      },
      {
        skill_pid: "s2",
        skill: "SQL",
        importance: "useful",
        min_proficiency: 2,
        declared: null,
        grade: "undeclared",
        shortfall: null,
      },
    ],
    critical_met: { numerator: 0, denominator: 1, value: 0 },
    all_met: null,
  };

  it("compares with the chosen role, and an undeclared skill has no shortfall", async () => {
    api({
      "GET /role-profiles": [{ pid: "p1", job_title: "Data engineer" }],
      "GET /workers/w1/role-gap?role_profile_pid=p1": gap,
    });
    render(RoleGap, { workerPid: "w1" });
    const pick = await screen.findByLabelText("Role");
    await screen.findByRole("option", { name: "Data engineer" });
    await fireEvent.change(pick, { target: { value: "p1" } });
    const rust = (await screen.findByText("Rust")).closest("tr")!;
    expect(rust.textContent).toContain("(−2)");
    expect(screen.getByText("SQL").closest("tr")!.textContent).not.toContain(
      "(−",
    );
    expect(screen.getByTestId("role-gap").textContent).toContain(
      "Critical requirements met: 0% (0/1) · All: —",
    );
    // No role chosen is no comparison, not the last one's.
    await fireEvent.change(pick, { target: { value: "" } });
    await waitFor(() => expect(screen.queryByText("Rust")).toBeNull());
  });

  it("says when the comparison cannot be read", async () => {
    api({ "GET /role-profiles": [{ pid: "p1", job_title: "Data engineer" }] });
    render(RoleGap, { workerPid: "w1" });
    await screen.findByRole("option", { name: "Data engineer" });
    await fireEvent.change(screen.getByLabelText("Role"), {
      target: { value: "p1" },
    });
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});

describe("CareerHistory, written to", () => {
  const level = (
    pid: string,
    proficiency: number,
    over: Record<string, unknown>,
  ) => ({
    pid,
    skill_pid: "s1",
    skill: "Rust",
    proficiency,
    started_at: "2025-01-01T12:00:00Z",
    ended_at: null,
    current: true,
    source: "self",
    recorded_by: null,
    on_behalf: false,
    ...over,
  });
  const reads = {
    "GET /workers/w1/role-history": [],
    "GET /workers/w1/skill-history": [
      level("h2", 4, { on_behalf: true }),
      level("h1", 2, {
        started_at: "2024-01-01T12:00:00Z",
        ended_at: "2025-01-01T12:00:00Z",
        current: false,
      }),
    ],
    "GET /skills": [
      { pid: "s1", name: "Rust", category: "technical", external_refs: [] },
    ],
    "GET /role-profiles?framework=uk-gdad-pcf": [
      {
        pid: "p1",
        job_title: "Tester",
        profession: "Testing",
        role_name: "Tester",
        level_order: 1,
      },
    ],
  };
  const form = (index: number) =>
    document.querySelectorAll("form")[index] as HTMLFormElement;
  const dates = async (within_: HTMLElement, from: string, to: string) => {
    await fireEvent.input(within(within_).getByLabelText("First day"), {
      target: { value: from },
    });
    await fireEvent.input(within(within_).getByLabelText("Last day"), {
      target: { value: to },
    });
  };

  it("lists each level, marking the current one and what others recorded", async () => {
    api(reads);
    render(CareerHistory, { workerPid: "w1" });
    const table = await screen.findByTestId("skill-history");
    await waitFor(() =>
      expect(table.querySelectorAll("tbody tr")).toHaveLength(2),
    );
    expect(within(table).getAllByText("current")).toHaveLength(1);
    expect(within(table).getAllByText("on their behalf")).toHaveLength(1);
  });

  it("adds a past role only once one is picked, and says so", async () => {
    const writes = api({
      ...reads,
      "POST /workers/w1/framework-roles/uk-gdad-pcf/past": {},
    });
    render(CareerHistory, { workerPid: "w1" });
    await screen.findByRole("option", { name: "Tester" });
    const role = form(0);
    await dates(role, "2023-01-01", "2023-06-30");
    expect(
      (within(role).getByRole("button", { name: "Add" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    await fireEvent.submit(role);
    expect(writes).toEqual([]);
    await fireEvent.change(
      screen.getByRole("option", { name: "Tester" }).closest("select")!,
      { target: { value: "p1" } },
    );
    expect(screen.getByTestId("picked-role").textContent).toBe("Tester");
    await fireEvent.submit(role);
    await screen.findByText("Added Tester.");
    expect(writes).toEqual([
      'POST /workers/w1/framework-roles/uk-gdad-pcf/past {"role_profile_pid":"p1","started_on":"2023-01-01","ended_on":"2023-06-30"}',
    ]);
  });

  it("keeps what was typed when a past level is refused, then adds it", async () => {
    let allow = false;
    const writes = api({
      ...reads,
      "POST /workers/w1/skill-history/past": () =>
        allow ? {} : refused(422, "The dates overlap another level."),
    });
    render(CareerHistory, { workerPid: "w1" });
    await screen.findByRole("option", { name: "Rust" });
    const skill = form(1);
    await fireEvent.change(within(skill).getByLabelText("Skill"), {
      target: { value: "s1" },
    });
    await dates(skill, "2022-01-01", "2022-12-31");
    await fireEvent.submit(skill);
    await screen.findByRole("alert");
    expect(
      (within(skill).getByLabelText("First day") as HTMLInputElement).value,
    ).toBe("2022-01-01");
    allow = true;
    await fireEvent.submit(skill);
    await screen.findByText("Added the past skill level.");
    expect(writes).toHaveLength(2);
    expect(writes[1]).toBe(
      'POST /workers/w1/skill-history/past {"skill_pid":"s1","proficiency":3,"started_on":"2022-01-01","ended_on":"2022-12-31"}',
    );
  });

  it("answers what a person had on a day, and says none rather than nothing", async () => {
    api({
      ...reads,
      "GET /workers/w1/skills-as-of?at=2024-06-01": {
        at: "2024-06-01",
        roles: [],
        skills: [{ skill_pid: "s1", skill: "Rust", proficiency: 2 }],
      },
    });
    render(CareerHistory, { workerPid: "w1" });
    await fireEvent.input(screen.getByTestId("as-of"), {
      target: { value: "2024-06-01" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Look up" }));
    expect((await screen.findByTestId("as-of-result")).textContent).toContain(
      "Roles: none · Skills: Rust 2",
    );
    await fireEvent.input(screen.getByTestId("as-of"), {
      target: { value: "2020-01-01" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Look up" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});

describe("ReviewGoals, opened", () => {
  const review = {
    pid: "r1",
    cycle_pid: "c1",
    cycle_name: "2026",
    period_start: "2026-01-01",
    period_end: "2026-12-31",
    worker_pid: "w1",
    reviewer_ref: "worker:w2",
    status: "draft",
    rating: null,
    content: null,
  };
  const open = async () =>
    fireEvent.change(screen.getByTestId("review-goals-pick"), {
      target: { value: "r1" },
    });

  it("keeps the two outcomes apart, and records the reader's own", async () => {
    let own: string | null = null;
    const writes = api({
      "GET /reviews/r1/individual-goals": () => ({
        review_pid: "r1",
        frozen: false,
        goals: [
          {
            goal_pid: "g1",
            view: { goal: { title: "Ship it" } },
            reviewer_outcome: "partly_achieved",
            reviewee_outcome: own,
          },
        ],
      }),
      "PUT /me/reviews/r1/goals/g1/outcome": (body: unknown) => {
        own = (body as { outcome: string }).outcome;
        return { review_pid: "r1", goal_pid: "g1" };
      },
    });
    render(ReviewGoals, { reviews: [review] });
    await open();
    const row = await screen.findByTestId("review-goal");
    expect(row.textContent).toMatch(/Ship it.*partly achieved.*—/is);
    // Nothing chosen sends nothing.
    await fireEvent.click(screen.getByTestId("review-goal-record"));
    expect(writes).toEqual([]);
    await fireEvent.change(screen.getByTestId("review-goal-outcome"), {
      target: { value: "achieved" },
    });
    await fireEvent.click(screen.getByTestId("review-goal-record"));
    await waitFor(() =>
      expect(screen.getByTestId("review-goal").textContent).not.toContain("—"),
    );
    expect(writes).toEqual([
      'PUT /me/reviews/r1/goals/g1/outcome {"outcome":"achieved"}',
    ]);
  });

  it("shows a shared review as it was frozen, with nothing to record", async () => {
    api({
      "GET /reviews/r1/individual-goals": {
        review_pid: "r1",
        frozen: true,
        goals: [
          {
            goal_pid: "g1",
            snapshot: { title: "Ship it", status: "agreed" },
            reviewer_outcome: "achieved",
            reviewee_outcome: null,
          },
          {
            goal_pid: "g2",
            snapshot: null,
            reviewer_outcome: null,
            reviewee_outcome: null,
          },
        ],
      },
    });
    render(ReviewGoals, { reviews: [review] });
    await open();
    await screen.findByTestId("review-goals-frozen");
    expect(screen.getAllByTestId("review-goal")).toHaveLength(2);
    expect(screen.queryByTestId("review-goal-record")).toBeNull();
  });

  it("says when an outcome is refused", async () => {
    api({
      "GET /reviews/r1/individual-goals": {
        review_pid: "r1",
        frozen: false,
        goals: [
          {
            goal_pid: "g1",
            view: { goal: { title: "Ship it" } },
            reviewer_outcome: null,
            reviewee_outcome: null,
          },
        ],
      },
    });
    render(ReviewGoals, { reviews: [review] });
    await open();
    await fireEvent.change(await screen.findByTestId("review-goal-outcome"), {
      target: { value: "achieved" },
    });
    await fireEvent.click(screen.getByTestId("review-goal-record"));
    expect(await screen.findByTestId("review-goals-error")).toBeTruthy();
    expect(
      (screen.getByTestId("review-goal-outcome") as HTMLSelectElement).value,
    ).toBe("achieved");
  });
});

describe("SkillGaps, with a training plan", () => {
  const item = (
    pid: string,
    skill: string | null,
    over: Record<string, unknown>,
  ) => ({
    skill_pid: pid,
    skill,
    importance: "critical",
    required: 4,
    declared: 2,
    shortfall: 2,
    priority: 6,
    recommendation: {
      courses: [],
      course_levels: 0,
      estimated_levels: 2,
      hours: 40,
      basis: "estimate",
    },
    starts_on: "2027-01-04",
    ends_on: "2027-02-26",
    weeks: 8,
    cumulative_hours: 40,
    ...over,
  });
  const plan = {
    worker_pid: "w1",
    weekly_hours: 5,
    start: "2027-01-04",
    total_hours: 60,
    total_weeks: 12,
    finish_on: "2027-03-26",
    plan: [
      item("s1", "Rust", {
        recommendation: {
          courses: [
            {
              course_ref: "course:a",
              title: "Rust in depth",
              hours: 20,
              levels: 1,
            },
          ],
          course_levels: 1,
          estimated_levels: 0,
          hours: 20,
          basis: "courses",
        },
        sfiaplus_pointers: [
          {
            source: "SFIAplus",
            sfia_code: "PROG",
            sfia_level: 4,
            kind: "certification",
            title: "A certificate",
            provider: "A body",
            url: "https://example.org/c",
          },
          {
            source: "SFIAplus",
            sfia_code: "PROG",
            sfia_level: 4,
            kind: "typical_task",
            title: "A task",
            provider: null,
            url: "javascript:alert(1)",
          },
        ],
      }),
      item("s2", null, {}),
    ],
    assess_first: [
      { skill_pid: "s3", skill: "SQL", required: 3, importance: "useful" },
    ],
  };

  it("says what each item rests on, the total, and what to assess first", async () => {
    api({
      "GET /workers/w1/skill-gaps": {
        worker_pid: "w1",
        includes_aspirations: false,
        counts: { met: 0, below: 0, undeclared: 0 },
        gaps: [],
      },
      "GET /workers/w1/training-plan": plan,
    });
    render(SkillGaps, { workerPid: "w1" });
    const table = await screen.findByTestId("training-plan");
    const rust = within(table).getByText("Rust").closest("tr")!.textContent;
    expect(rust).toContain("Catalogue courses");
    expect(rust).toContain("Rust in depth (20)");
    // A skill without a name is shown by its id, and an estimate says it is one.
    expect(within(table).getByText("s2").closest("tr")!.textContent).toContain(
      "Estimate",
    );
    expect(screen.getByTestId("plan-total").textContent).toMatch(
      /60.*Finish by 26 Mar 2027/s,
    );
    expect(screen.getByTestId("plan-assess").textContent).toContain("SQL");
    // An address that is not http is words, never a link.
    const pointers = screen.getByTestId("plan-pointers");
    expect(
      within(pointers)
        .getAllByRole("link")
        .map((a) => a.getAttribute("href")),
    ).toEqual(["https://example.org/c"]);
    expect(pointers.textContent).toContain("Certification");
  });
});

describe("TrendChart", () => {
  const points = [
    { date: "2026-10-31", value: 100 },
    { date: "2026-11-30", value: 104 },
    { date: "2026-12-24", value: 98 },
  ];

  it("gives a screen reader every figure, and names the nearest month under the pointer", async () => {
    render(TrendChart, { points, label: "Headcount" });
    const chart = screen.getByRole("img", { name: "Headcount" });
    const cells = [...document.querySelectorAll("table td")].map(
      (c) => c.textContent,
    );
    expect(cells).toEqual(["100", "104", "98"]);
    chart.getBoundingClientRect = () => ({ left: 0, width: 400 }) as DOMRect;
    expect(document.querySelector(".tiptext")).toBeNull();
    await fireEvent(
      chart,
      new MouseEvent("pointermove", { clientX: 195, bubbles: true }),
    );
    expect(
      [...document.querySelectorAll(".tiptext")].map((e) => e.textContent),
    ).toEqual(["Nov 30", "104"]);
    await fireEvent(chart, new MouseEvent("pointerleave"));
    expect(document.querySelector(".tiptext")).toBeNull();
  });

  it("draws one point without dividing by zero", () => {
    render(TrendChart, { points: points.slice(0, 1), label: "Headcount" });
    expect(
      document.querySelector("path.line")?.getAttribute("d"),
    ).not.toContain("NaN");
  });
});
