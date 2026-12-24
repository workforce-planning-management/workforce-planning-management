// "My role and skills": the panel loads the selected role's skills and saves
// only what the person changed.

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import FrameworkRolePanel from "../../src/lib/components/FrameworkRolePanel.svelte";

const json = (body: unknown) =>
  new Response(JSON.stringify(body), {
    status: 200,
    headers: { "content-type": "application/json" },
  });

afterEach(() => vi.unstubAllGlobals());

describe("FrameworkRolePanel", () => {
  it("saves only the changed skills, at the person's own level", async () => {
    const calls: Array<{ url: string; method: string; body: unknown }> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string | URL, init?: RequestInit) => {
        const u = String(url);
        const method = init?.method ?? "GET";
        calls.push({
          url: u,
          method,
          body: init?.body ? JSON.parse(String(init.body)) : undefined,
        });
        if (u.endsWith("/framework-roles")) {
          return json([
            {
              framework: "esco",
              role_label: "software developer",
              role_profile_pid: null,
              occupation_uri: "http://x/o",
              selected_on: "2026-10-03",
            },
          ]);
        }
        if (u.endsWith("/framework-roles/esco/skills") && method === "GET") {
          return json({
            framework: "esco",
            role: {
              framework: "esco",
              role_label: "software developer",
              role_profile_pid: null,
              occupation_uri: "http://x/o",
              selected_on: "2026-10-03",
            },
            skills: [
              {
                ref: "http://x/s1",
                label: "computer programming",
                relation: "essential",
                declared: 4,
              },
              {
                ref: "http://x/s2",
                label: "debug software",
                relation: "essential",
                declared: null,
              },
            ],
          });
        }
        if (u.endsWith("/framework-roles/esco/skills") && method === "PUT") {
          return json({
            declared: 1,
            removed: 0,
            skills_created: 1,
            skills_linked: 0,
          });
        }
        return json([]);
      }),
    );
    render(FrameworkRolePanel, {
      workerPid: "w1",
      framework: "esco",
      title: "ESCO",
    });

    // The current role and each skill's declared state are shown.
    expect(await screen.findByText("software developer")).toBeTruthy();
    const programming = (await screen.findByLabelText(
      "I have computer programming",
    )) as HTMLInputElement;
    const debug = (await screen.findByLabelText(
      "I have debug software",
    )) as HTMLInputElement;
    expect(programming.checked).toBe(true);
    expect(debug.checked).toBe(false);

    // Nothing changed yet, so there is nothing to save.
    const save = screen.getByTestId("save-esco") as HTMLButtonElement;
    expect(save.disabled).toBe(true);

    // Tick one skill: exactly one change, at the default level.
    await fireEvent.click(debug);
    await waitFor(() => expect(save.disabled).toBe(false));
    expect(save.textContent).toContain("1 change");
    await fireEvent.click(save);
    await waitFor(() =>
      expect(
        calls.some((c) => c.method === "PUT" && c.url.endsWith("/skills")),
      ).toBe(true),
    );
    const put = calls.find(
      (c) => c.method === "PUT" && c.url.endsWith("/skills"),
    );
    expect(put?.body).toEqual({
      selections: [{ ref: "http://x/s2", proficiency: 3 }],
    });
  });

  it("keeps a tick that is not saved when the role is chosen again", async () => {
    const role = {
      framework: "esco",
      role_label: "software developer",
      role_profile_pid: null,
      occupation_uri: "http://x/o",
      selected_on: "2026-10-03",
    };
    let reads = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string | URL, init?: RequestInit) => {
        const u = String(url);
        const method = init?.method ?? "GET";
        if (u.endsWith("/framework-roles")) return json([role]);
        if (u.endsWith("/framework-roles/esco/skills") && method === "GET") {
          reads += 1;
          return json({
            framework: "esco",
            role,
            skills: [
              {
                ref: "http://x/s2",
                label: "debug software",
                relation: "essential",
                declared: null,
              },
            ],
          });
        }
        if (u.includes("/esco/occupations")) {
          return json([
            { uri: "http://x/o", label: "app developer", isco_code: null },
          ]);
        }
        return json([]);
      }),
    );
    render(FrameworkRolePanel, {
      workerPid: "w1",
      framework: "esco",
      title: "ESCO",
    });
    const box = async () =>
      (await screen.findByLabelText(
        "I have debug software",
      )) as HTMLInputElement;
    await fireEvent.click(await box());
    await fireEvent.click(screen.getByText("Change"));
    await fireEvent.input(screen.getByTestId("esco-role-query"), {
      target: { value: "app" },
    });
    await fireEvent.submit(
      screen.getByTestId("esco-role-query").closest("form")!,
    );
    await fireEvent.click(await screen.findByText("app developer"));
    await waitFor(() => expect(reads).toBe(2));
    expect((await box()).checked).toBe(true);
  });

  it("keeps the declared level of a skill added by search", async () => {
    let saved: unknown = null;
    const role = {
      framework: "esco",
      role_label: "software developer",
      role_profile_pid: null,
      occupation_uri: "http://x/o",
      selected_on: "2026-10-03",
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string | URL, init?: RequestInit) => {
        const u = String(url);
        const method = init?.method ?? "GET";
        if (u.endsWith("/framework-roles")) return json([role]);
        if (u.endsWith("/framework-roles/esco/skills")) {
          if (method === "GET")
            return json({ framework: "esco", role, skills: [] });
          saved = JSON.parse(String(init?.body));
          return json({
            declared: 0,
            removed: 1,
            skills_created: 0,
            skills_linked: 0,
          });
        }
        if (u.includes("/esco/skills")) {
          return json([{ uri: "http://x/s9", label: "welding" }]);
        }
        if (u.endsWith("/workers/w1/skills")) {
          return json([
            {
              skill_pid: "p9",
              proficiency: 5,
              target: null,
              assessed_on: "2026-10-01",
              source_framework: null,
            },
          ]);
        }
        if (u.endsWith("/skills")) {
          return json([
            {
              pid: "p9",
              name: "Welding",
              external_refs: [{ framework: "esco", ref: "http://x/s9" }],
            },
          ]);
        }
        return json([]);
      }),
    );
    render(FrameworkRolePanel, {
      workerPid: "w1",
      framework: "esco",
      title: "ESCO",
    });
    await fireEvent.input(await screen.findByTestId("esco-skill-query"), {
      target: { value: "weld" },
    });
    await fireEvent.submit(
      screen.getByTestId("esco-skill-query").closest("form")!,
    );
    await fireEvent.click(await screen.findByText("welding"));
    const have = (await screen.findByLabelText(
      "I have welding",
    )) as HTMLInputElement;
    expect(have.checked).toBe(true);
    // Declared already, at 5: adding it to the list changes nothing, so there is nothing to save.
    expect(
      (screen.getByTestId("save-esco") as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(saved).toBeNull();
  });

  it("offers a role choice when none is selected", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => json([])),
    );
    render(FrameworkRolePanel, {
      workerPid: "w1",
      framework: "esco",
      title: "ESCO",
    });
    expect(
      await screen.findByText(/Choose the role you hold now/),
    ).toBeTruthy();
    expect(screen.getByTestId("esco-role-query")).toBeTruthy();
    expect(screen.queryByTestId("save-esco")).toBeNull();
  });
});
