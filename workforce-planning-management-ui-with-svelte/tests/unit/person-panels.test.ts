// Panels about one person, and the HR roll-ups beside them: what each sends, that a refusal is said and loses nothing, and that nothing typed or read
// for one record is left for another (WPM-T803).

import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, refused } from "./api-stub";
import Backups from "../../src/lib/components/Backups.svelte";
import CareerHistory from "../../src/lib/components/CareerHistory.svelte";
import DeclaredSkills from "../../src/lib/components/DeclaredSkills.svelte";
import EmergencyContacts from "../../src/lib/components/EmergencyContacts.svelte";
import ExpenseClaims from "../../src/lib/components/ExpenseClaims.svelte";
import PayPosition from "../../src/lib/components/PayPosition.svelte";
import DottedLinePanel from "../../src/lib/components/DottedLinePanel.svelte";
import EngagementPanel from "../../src/lib/components/EngagementPanel.svelte";
import FrameworkRolePanel from "../../src/lib/components/FrameworkRolePanel.svelte";
import GoalsRollup from "../../src/lib/components/GoalsRollup.svelte";
import GroupsPanel from "../../src/lib/components/GroupsPanel.svelte";
import JobLevel from "../../src/lib/components/JobLevel.svelte";
import LearningBudget from "../../src/lib/components/LearningBudget.svelte";
import OnCall from "../../src/lib/components/OnCall.svelte";
import PadrRollup from "../../src/lib/components/PadrRollup.svelte";
import PadrVersionView from "../../src/lib/components/PadrVersionView.svelte";
import RoleGrade from "../../src/lib/components/RoleGrade.svelte";
import SeparationExport from "../../src/lib/components/SeparationExport.svelte";
import WaitingForYou from "../../src/lib/components/WaitingForYou.svelte";
import { i18n, t } from "../../src/lib/i18n.svelte";

const layout = vi.hoisted(() => ({ data: {} as Record<string, unknown> }));
vi.mock("$app/state", () => ({ page: layout }));

afterEach(() => {
  vi.unstubAllGlobals();
  layout.data = {};
  i18n.set("en-001");
});

const choose = (testid: string, value: string) =>
  fireEvent.change(screen.getByTestId(testid), { target: { value } });
const press = (name: string | RegExp, within_: HTMLElement = document.body) =>
  fireEvent.click(within(within_).getByRole("button", { name }));

describe("JobLevel", () => {
  const ladders = [
    { id: "a", name: "Ladder A" },
    { id: "b", name: "Ladder B" },
  ];
  const ladder = (id: string, code: string) => ({
    id,
    name: `Ladder ${id}`,
    levels: [{ code, title: `Level ${code}` }],
  });
  const reads = (held: () => unknown, more = {}) => ({
    "GET /workers/w1/job-level": () => ({ job_level: held(), ...more }),
    "GET /job-levels": ladders,
    "GET /job-levels/a": ladder("a", "L3"),
    "GET /job-levels/b": ladder("b", "B7"),
  });

  it("records a level on the ladder that was chosen, and says a refusal without losing it", async () => {
    let answer: unknown = refused(422, "Not on this ladder.");
    let held: unknown = null;
    const writes = api({
      ...reads(() => held),
      "PUT /workers/w1/job-level": () => {
        if (!(answer instanceof Response)) held = answer;
        return answer;
      },
    });
    render(JobLevel, { workerPid: "w1" });
    await screen.findByTestId("job-level-none");
    await screen.findByTestId("job-level-framework");
    await choose("job-level-framework", "b");
    await screen.findByRole("option", { name: "B7 — Level B7" });
    await choose("job-level-choice", "B7");
    await fireEvent.submit(screen.getByTestId("job-level-form"));
    await screen.findByTestId("error");
    expect(
      (screen.getByTestId("job-level-choice") as HTMLSelectElement).value,
    ).toBe("B7");
    answer = {
      framework: "b",
      framework_name: "Ladder B",
      level: { code: "B7", title: "Level B7" },
      effective_on: "2026-12-01",
    };
    await fireEvent.submit(screen.getByTestId("job-level-form"));
    expect((await screen.findByTestId("job-level-held")).textContent).toContain(
      "B7",
    );
    expect(writes[1]).toBe(
      'PUT /workers/w1/job-level {"framework":"b","level":"B7"}',
    );
    expect(screen.queryByTestId("error")).toBeNull();
  });

  it("is not there for somebody it is not for, and cannot be changed by a person who may only read it", async () => {
    api({
      ...reads(() => null),
      "GET /workers/w1/job-level": refused(403, "no"),
    });
    const { unmount } = render(JobLevel, { workerPid: "w1" });
    await waitFor(() => expect(screen.queryByTestId("job-level")).toBeNull());
    unmount();
    api(reads(() => null, { may_change: false }));
    render(JobLevel, { workerPid: "w1" });
    await screen.findByTestId("job-level-none");
    expect(screen.queryByTestId("job-level-form")).toBeNull();
  });
});

describe("RoleGrade", () => {
  it("asks for a level or a band, links both to the role, and clears them", async () => {
    let grade: unknown = {
      role_profile: "r1",
      job_level: null,
      pay_band: null,
    };
    const level = (code: string) => ({ code, title: `Level ${code}` });
    const writes = api({
      "GET /role-profiles/r1/grade": () => grade,
      "GET /job-levels": [
        { id: "a", name: "A" },
        { id: "b", name: "B" },
      ],
      "GET /job-levels/a": { id: "a", levels: [level("L3")] },
      "GET /job-levels/b": { id: "b", levels: [level("B7")] },
      "GET /pay-scales": [{ id: "s" }],
      "GET /pay-scales/s": { id: "s", bands: [{ code: "6", steps: [] }] },
      "PUT /role-profiles/r1/grade": () => {
        grade = {
          role_profile: "r1",
          job_level: { framework: "b", level: level("B7") },
          pay_band: {
            scale: "s",
            scale_name: "S",
            band: "6",
            currency: "GBP",
            entry_minor: 3800000,
            top_minor: 4600000,
          },
        };
        return grade;
      },
      "DELETE /role-profiles/r1/grade": () => {
        grade = { role_profile: "r1", job_level: null, pay_band: null };
        return {};
      },
    });
    render(RoleGrade, { profilePid: "r1" });
    await screen.findByRole("option", { name: "L3 — Level L3" });
    await fireEvent.submit(screen.getByTestId("role-grade-form"));
    expect(await screen.findByTestId("error")).toBeTruthy();
    expect(writes).toEqual([]);
    await choose("role-framework-choice", "b");
    await screen.findByRole("option", { name: "B7 — Level B7" });
    await choose("role-level-choice", "B7");
    await choose("role-band-choice", "6");
    await fireEvent.submit(screen.getByTestId("role-grade-form"));
    const held = await screen.findByTestId("role-grade-held");
    expect(held.textContent).toMatch(/B7.*6.*£38,000–£46,000/s);
    expect(writes[0]).toContain(
      '{"job_level":{"framework":"b","level":"B7"},"pay_band":{"scale":"s","band":"6"}}',
    );
    await fireEvent.click(screen.getByTestId("role-grade-clear"));
    await screen.findByTestId("role-grade-none");
  });
});

describe("DottedLinePanel", () => {
  const line = (managers: unknown[]) => ({
    dotted_line_managers: managers,
    dotted_line_reports: [],
  });
  const person = (pid: string) => ({ pid, display_name: `Person ${pid}` });

  it("offers neither the person nor somebody already named, keeps a refused note, and ends a line", async () => {
    let managers = [{ ...person("w2"), note: "Project", on_behalf: true }];
    let refuse = true;
    const writes = api({
      "GET /workers/w1/dotted-line": () => line(managers),
      "GET /workers?limit=200": [person("w1"), person("w2"), person("w3")],
      "GET /workers?limit=500": [person("w1"), person("w2"), person("w3")],
      "POST /workers/w1/dotted-line-managers": () => {
        if (refuse) return refused(409, "Already there.");
        managers = [
          ...managers,
          { ...person("w3"), note: "Function", on_behalf: false },
        ];
        return {};
      },
      "DELETE /workers/w1/dotted-line-managers/w2": () => {
        managers = managers.filter((m) => m.pid !== "w2");
        return {};
      },
    });
    render(DottedLinePanel, { workerPid: "w1", canWrite: true });
    const form = await screen.findByTestId("dotted-new");
    await within(form).findByRole("option", { name: "Person w3" });
    expect(
      within(form).queryByRole("option", { name: "Person w1" }),
    ).toBeNull();
    expect(
      within(form).queryByRole("option", { name: "Person w2" }),
    ).toBeNull();
    await fireEvent.change(within(form).getByRole("combobox"), {
      target: { value: "w3" },
    });
    const note = within(form).getByRole("textbox") as HTMLInputElement;
    await fireEvent.input(note, { target: { value: " Function " } });
    await fireEvent.submit(form);
    await screen.findByTestId("error");
    expect(note.value).toBe(" Function ");
    refuse = false;
    await fireEvent.submit(form);
    await waitFor(() => expect(note.value).toBe(""));
    expect(writes[1]).toBe(
      'POST /workers/w1/dotted-line-managers {"manager_pid":"w3","note":"Function"}',
    );
    await fireEvent.click(
      within(screen.getByTestId("dotted-managers")).getAllByRole("button")[0]!,
    );
    await waitFor(() =>
      expect(screen.getByTestId("dotted-managers").textContent).not.toContain(
        "Person w2",
      ),
    );
    expect(writes[2]).toBe("DELETE /workers/w1/dotted-line-managers/w2");
  });
});

describe("GroupsPanel", () => {
  it("does not make a second group when naming its lead failed", async () => {
    let groups: unknown[] = [];
    const writes = api({
      "GET /workers/w1": { pid: "w1", organization_ref: "org" },
      "GET /workers/w1/groups": { groups: [] },
      "GET /groups?organization_ref=org": () => groups,
      "POST /groups": () => {
        groups = [
          { pid: "g1", name: "Gardeners", kind: "interest", members: 0 },
        ];
        return { pid: "g1" };
      },
      "POST /groups/g1/members": refused(422, "Refused."),
    });
    render(GroupsPanel, { workerPid: "w1", canManage: true });
    const form = await screen.findByTestId("group-new");
    await waitFor(() =>
      expect(screen.getByTestId("groups").textContent).toContain("org"),
    );
    const name = within(form).getByRole("textbox") as HTMLInputElement;
    await fireEvent.input(name, { target: { value: "Gardeners" } });
    await fireEvent.change(within(form).getByRole("combobox"), {
      target: { value: "interest" },
    });
    await fireEvent.submit(form);
    await screen.findByTestId("error");
    // The group is there to be joined, and the form holds nothing that would make it again.
    await screen.findByRole("option", { name: "Gardeners (0)" });
    expect(name.value).toBe("");
    expect(writes).toEqual([
      'POST /groups {"organization_ref":"org","name":"Gardeners","kind":"interest"}',
      'POST /groups/g1/members {"worker_pid":"w1","role":"lead"}',
    ]);
  });
});

describe("OnCall", () => {
  const swap = {
    pid: "s1",
    taker_pid: "w2",
    taker_name: "Sam",
    rota_name: "Night",
    starts_on: "2027-01-01",
    ends_on: "2027-01-02",
  };

  it("cancels a swap that was asked for", async () => {
    let outgoing = [swap];
    const writes = api({
      "GET /workers/w1/on-call": [
        {
          rota_pid: "r",
          rota_name: "Night",
          from: "2027-01-01",
          to: "2027-01-07",
        },
      ],
      "GET /workers/w1/swap-requests": () => ({ incoming: [], outgoing }),
      "POST /me/swap-requests/s1/cancel": () => {
        outgoing = [];
        return {};
      },
    });
    render(OnCall, { workerPid: "w1", mine: true });
    await fireEvent.click(
      within(await screen.findByTestId("swap-outgoing")).getByRole("button"),
    );
    await waitFor(() =>
      expect(screen.queryByTestId("swap-outgoing")).toBeNull(),
    );
    expect(writes).toEqual(["POST /me/swap-requests/s1/cancel"]);
  });

  it("is not there without access to a rota, and says so when it could not be read", async () => {
    api({
      "GET /workers/w1/on-call": refused(403, "no"),
      "GET /workers/w1/swap-requests": refused(403, "no"),
    });
    const { unmount } = render(OnCall, { workerPid: "w1" });
    await vi.waitFor(() => expect(vi.mocked(fetch)).toHaveBeenCalledTimes(2));
    expect(document.body.textContent?.trim()).toBe("");
    unmount();
    api({
      "GET /workers/w1/on-call": refused(503, "down"),
      "GET /workers/w1/swap-requests": { incoming: [], outgoing: [] },
    });
    render(OnCall, { workerPid: "w1" });
    await screen.findByTestId("on-call-error");
  });
});

describe("EngagementPanel", () => {
  const engagement = {
    employment_type: "contractor",
    hired_on: "2026-01-05",
    engagement_ends_on: "2026-12-31",
    standing: "past_end_undecided",
    decision: "extend",
    extensions: [],
  };
  const details = {
    route: "agency",
    supplier_ref: "Acme",
    rate_masked: false,
    rate_minor: 45000,
    rate_currency: "GBP",
    rate_basis: "day",
  };

  it("shows a rate with its basis, a masked one as masked, and an unknown one as a dash", async () => {
    const show = async (contractor: unknown) => {
      api({
        "GET /workers/w1/engagement": engagement,
        "GET /workers/w1/funding": {
          funding: null,
          needs_attention: false,
          alignment: "no_funding",
        },
        "GET /workers/w1/contractor-details": {
          contractor_details: contractor,
        },
      });
      const { unmount } = render(EngagementPanel, { workerPid: "w1" });
      const rate = (await screen.findByTestId("engagement-rate")).textContent;
      expect(screen.getByTestId("engagement-decision")).toBeTruthy();
      expect(screen.getByTestId("engagement-no-extensions")).toBeTruthy();
      unmount();
      return rate?.replace(/\s+/g, " ").trim();
    };
    expect(await show(details)).toMatch(/^£450\.00 per day$/);
    expect(
      await show({ ...details, rate_minor: null, rate_currency: null }),
    ).toBe("—");
    expect(
      await show({ ...details, rate_masked: true, rate_minor: null }),
    ).not.toMatch(/—|0/);
  });

  it("says what could not be read, and nothing where it is not theirs to see", async () => {
    api({ "GET /workers/w1/engagement": refused(500, "x") });
    const { unmount } = render(EngagementPanel, { workerPid: "w1" });
    await screen.findByTestId("engagement-error");
    unmount();
    api({
      "GET /workers/w1/engagement": {
        ...engagement,
        employment_type: "permanent",
      },
      "GET /workers/w1/funding": refused(500, "x"),
    });
    render(EngagementPanel, { workerPid: "w1" });
    await screen.findByTestId("engagement-extras-error");
    expect(screen.queryByTestId("engagement")).toBeNull();
  });
});

describe("FrameworkRolePanel, the government framework", () => {
  it("lists roles by profession and level, chooses one, takes a level, and clears the role", async () => {
    const profile = (pid: string, role: string, order: number) => ({
      pid,
      profession: "Data",
      role_name: role,
      level_order: order,
      job_title: `${role} ${order}`,
    });
    let role: unknown = null;
    const chosen = {
      framework: "uk-gdad-pcf",
      role_label: "Data engineer 1",
      selected_on: "2026-12-01",
    };
    const writes = api({
      "GET /workers/w1/framework-roles": () => (role ? [role] : []),
      "GET /role-profiles?framework=uk-gdad-pcf": [
        profile("p2", "Data engineer", 2),
        profile("p1", "Data engineer", 1),
        profile("p3", "Analyst", 1),
      ],
      "GET /workers/w1/framework-roles/uk-gdad-pcf/skills": {
        skills: [
          {
            ref: "s1",
            label: "Modelling",
            declared: null,
            role_expects: 3,
            framework_level: 2,
            framework_scale_max: 4,
            wording: "Models data.",
          },
        ],
      },
      "PUT /me/framework-roles/uk-gdad-pcf?worker=w1": () => (role = chosen),
      "DELETE /me/framework-roles/uk-gdad-pcf?worker=w1": () => {
        role = null;
        return {};
      },
    });
    render(FrameworkRolePanel, {
      workerPid: "w1",
      framework: "uk-gdad-pcf",
      title: "Government",
      mine: true,
    });
    await screen.findByRole("option", { name: "Data engineer 1" });
    const groups = [
      ...screen.getByTestId("pcf-role").querySelectorAll("optgroup"),
    ];
    expect(
      groups.map((g) => [
        g.label,
        [...g.querySelectorAll("option")].map((o) => o.textContent),
      ]),
    ).toEqual([
      ["Data — Analyst", ["Analyst 1"]],
      ["Data — Data engineer", ["Data engineer 1", "Data engineer 2"]],
    ]);
    await choose("pcf-role", "p1");
    await press("Select");
    await screen.findByTestId("current-role");
    expect(writes[0]).toContain('{"role_profile_pid":"p1"}');
    // Setting a level ticks the skill.
    const table = screen.getByTestId("skills-uk-gdad-pcf");
    await fireEvent.click(within(table).getByRole("checkbox"));
    await fireEvent.change(within(table).getByRole("combobox"), {
      target: { value: "5" },
    });
    expect(
      (screen.getByTestId("save-uk-gdad-pcf") as HTMLButtonElement).disabled,
    ).toBe(false);
    await press("Clear");
    await screen.findByTestId("notice");
    expect(writes[1]).toBe("DELETE /me/framework-roles/uk-gdad-pcf?worker=w1");
  });
});

describe("HR's panels for somebody in more than one organization", () => {
  const rollup = (department: string, by_status: unknown) => ({
    departments: [{ department, by_status }],
  });

  it.each([
    [GoalsRollup, "goals", "goals-rollup", { agreed: 1200 }, "1,200"],
    [PadrRollup, "padrs", "padr-rollup", { complete: 1200 }, "1,200"],
  ] as const)(
    "%# reads the one chosen, and offers none that refuses",
    async (Panel, path, testid, counts, said) => {
      layout.data = { scope: ["no", "a", "b"] };
      api({
        [`GET /${path}/rollup?organization=no`]: refused(403, "not HR here"),
        [`GET /${path}/rollup?organization=a`]: rollup("Care", counts),
        [`GET /${path}/rollup?organization=b`]: rollup("Labs", null),
      });
      render(Panel);
      await screen.findByText("Care");
      expect(screen.getByTestId(testid).textContent).toContain(said);
      const picker = screen.getByTestId("org-select");
      expect(
        [...picker.querySelectorAll("option")].map((o) => o.textContent),
      ).toEqual(["a", "b"]);
      await choose("org-select", "b");
      await screen.findByText("Labs");
      expect(screen.queryByText("Care")).toBeNull();
    },
  );

  it("is not there when every organization refuses", async () => {
    layout.data = { scope: ["no"] };
    api({ "GET /goals/rollup?organization=no": refused(403, "no") });
    render(GoalsRollup);
    await waitFor(() =>
      expect(screen.queryByTestId("goals-rollup")).toBeNull(),
    );
  });

  it("the separation export names the organization chosen, and waits for a period that runs forwards", async () => {
    layout.data = { scope: ["a", "b"] };
    render(SeparationExport);
    await fireEvent.input(screen.getByTestId("separation-from"), {
      target: { value: "2026-12-31" },
    });
    await fireEvent.input(screen.getByTestId("separation-to"), {
      target: { value: "2026-12-01" },
    });
    expect(screen.queryByTestId("separation-download")).toBeNull();
    await fireEvent.input(screen.getByTestId("separation-from"), {
      target: { value: "2026-11-01" },
    });
    await choose("org-select", "b");
    expect(
      screen.getByTestId("separation-download").getAttribute("href"),
    ).toMatch(/organization=b&from=2026-11-01&to=2026-12-01/);
  });

  it("a learning budget is set for the organization and year on show, and an amount that cannot be read is kept", async () => {
    layout.data = { scope: ["a", "b"] };
    const year = new Date().getFullYear();
    const writes = api({
      [`GET /learning-budgets?organization=a&year=${year}`]: {
        departments: [],
      },
      [`GET /learning-budgets?organization=b&year=${year}`]: {
        departments: [
          {
            department: "Care",
            completions_without_fee: 2,
            lines: [
              {
                currency: "EUR",
                budget_minor: null,
                spent_minor: 12000,
                remaining_minor: null,
              },
            ],
          },
        ],
      },
      "PUT /learning-budgets": {},
    });
    render(LearningBudget);
    await screen.findByTestId("org-select");
    await choose("org-select", "b");
    // A budget that was never set is not a budget of nothing.
    expect((await screen.findByTestId("budget-line")).textContent).toMatch(
      /Care.*—.*€120\.00.*—/s,
    );
    const form = screen.getByTestId("budget-set").closest("form")!;
    const amount = screen.getByTestId("budget-amount") as HTMLInputElement;
    const [department, , currency] = within(form).getAllByRole(
      "textbox",
    ) as HTMLInputElement[];
    await fireEvent.input(department!, { target: { value: " Care " } });
    await fireEvent.input(currency!, { target: { value: "eur" } });
    await fireEvent.input(amount, { target: { value: "lots" } });
    await fireEvent.submit(form);
    await screen.findByTestId("error");
    expect(amount.value).toBe("lots");
    await fireEvent.input(amount, { target: { value: "1,500" } });
    await fireEvent.submit(form);
    await waitFor(() => expect(amount.value).toBe(""));
    expect(writes).toEqual([
      `PUT /learning-budgets {"organization_ref":"b","department":"Care","year":${year},"amount_minor":150000,"currency":"EUR"}`,
    ]);
  });
});

describe("WaitingForYou", () => {
  it("leads to what is waiting, for each record, and marks it read", async () => {
    const row = (pid: string, kind: string, data = {}) => ({
      pid,
      kind,
      data,
      read_at: null,
      body: "",
    });
    layout.data = {
      organizations: [
        { pid: "m1", organization_ref: "a", worker_pid: "w1" },
        { pid: "m2", organization_ref: "b", worker_pid: "w2" },
      ],
    };
    let first = [
      row("n1", "course_decided"),
      row("n2", "padr_opened", { padr_pid: "p9" }),
      row("n3", "something_else"),
    ];
    let refuse = true;
    const writes = api({
      "GET /workers/w1/notifications": () => first,
      "GET /workers/w2/notifications": [row("n4", "course_requested")],
      "POST /notifications/n1/read": () => {
        if (refuse) return refused(500, "x");
        first = first.slice(1);
        return {};
      },
    });
    render(WaitingForYou);
    // WPM-R186: manager's action list (waiting-for-you panel).
    await screen.findByTestId("waiting-for-you");
    const items = () => screen.getAllByTestId("waiting-item");
    expect(
      items().map((i) => i.querySelector("a")!.getAttribute("href")),
    ).toEqual([
      expect.stringMatching(/\/me\/goals\?worker=w1$/),
      expect.stringMatching(/\/me\/padr\/p9$/),
      expect.stringMatching(/\/me\/goals\?worker=w2$/),
    ]);
    await fireEvent.click(within(items()[0]!).getByRole("button"));
    await screen.findByTestId("waiting-error");
    expect(items()).toHaveLength(3);
    refuse = false;
    await fireEvent.click(within(items()[0]!).getByRole("button"));
    await waitFor(() => expect(items()).toHaveLength(2));
    expect(screen.queryByTestId("waiting-error")).toBeNull();
    expect(writes).toHaveLength(2);
  });
});

describe("A list that was not read", () => {
  it.each([
    [Backups, "backups.none"],
    [CareerHistory, "comp.careerHistory.no_roles_recorded_yet"],
    [DottedLinePanel, "comp.dottedLinePanel.none"],
    [EmergencyContacts, "contacts.none"],
    [ExpenseClaims, "expenses.none"],
    [DeclaredSkills, "declaredSkills.none"],
    [JobLevel, "grades.none"],
    [PayPosition, "payPosition.none"],
  ] as const)(
    "%# is said to have failed, never to be empty",
    async (Panel, none) => {
      vi.stubGlobal(
        "fetch",
        vi.fn(async () => refused(500, "down")),
      );
      render(Panel, { workerPid: "w1" } as never);
      // Neither while it is on its way, nor after it failed.
      expect(screen.queryByText(t(none))).toBeNull();
      await screen.findByTestId("error");
      expect(screen.queryByText(t(none))).toBeNull();
    },
  );
});

describe("PadrVersionView", () => {
  it("shows what a signed version froze, with an answer not given as a dash and numbers in the page's format", () => {
    const measure = (pid: string, more: object) => ({
      pid,
      name: pid,
      kind: "number",
      current_value: null,
      target_value: 1250.5,
      unit: "visits",
      done: null,
      ...more,
    });
    i18n.set("de-001");
    render(PadrVersionView, {
      version: {
        frozen: true,
        complete: true,
        version: {
          pid: "v1",
          version: 1,
          period_start: "2026-01-01",
          period_end: "2026-12-31",
          values_summary: null,
          wellbeing_offered: null,
          development_needs: [
            { need: "Lead a team", plan_item_pid: "i1" },
            { need: "Rest", plan_item_pid: "gone" },
          ],
          reviewer_signed_on: "2026-12-01",
          reviewee_signed_on: "2026-12-02",
          reviewee_comment: null,
          objectives: [
            {
              pid: "o1",
              title: "Visits",
              status: "agreed",
              period_start: "2026-01-01",
              period_end: "2026-12-31",
              measures: [
                measure("Count", {}),
                measure("Plan", { kind: "milestone" }),
                measure("Audit", { kind: "milestone", done: false }),
              ],
            },
          ],
        },
      },
      stepLabels: new Map([["i1", "Leadership"]]),
      liveObjectives: [],
      onchange: () => {},
    } as never);
    expect(screen.getByTestId("padr-wellbeing-read").textContent?.trim()).toBe(
      "—",
    );
    const needs = screen.getAllByTestId("padr-need-read");
    expect(needs[0]!.textContent).toContain("Leadership");
    expect(needs[1]!.textContent?.trim()).toBe("Rest");
    const objective = screen
      .getByTestId("padr-frozen-objective")
      .textContent!.replace(/\s+/g, " ");
    expect(objective).toMatch(/Count: .* — · .* 1\.250,5 visits/);
    expect(objective).toMatch(/Plan: —/);
    expect(objective).not.toMatch(/Audit: —/);
  });
});
