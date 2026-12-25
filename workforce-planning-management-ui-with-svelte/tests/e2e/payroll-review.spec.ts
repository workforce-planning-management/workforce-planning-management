// WPM-T830. The organization, period, calculation, and command must agree.
import { expect, test } from "@playwright/test";
import { WORKER, stubSignedIn } from "./support";

const july = "66666666-6666-4666-8666-666666666666";
const august = "88888888-8888-4888-8888-888888888888";
const path = (id: string) => `/en-001/payroll/${id}`;
test.beforeEach(async ({ page }) => {
  await stubSignedIn(page);
  let status = "calculated";
  let revision = july;
  await page.route("**/api/proxy/payroll-runs/**", async (route) => {
    const url = new URL(route.request().url());
    const id = url.pathname.includes(july) ? july : august;
    const end = url.pathname.split("/").at(-1);
    if (end === "payslips")
      return route.fulfill({
        headers: { "payroll-revision": revision },
        json: [],
      });
    if (end === "exceptions") return route.fulfill({ json: [] });
    if (end === "minimum-wage-check")
      return route.fulfill({
        json: { note: "prior result", workers: [], counts: {} },
      });
    if (end === "approve") status = "approved";
    if (end === "pay") status = "paid";
    if (end === "reopen") status = "draft";
    if (end === "calculate") {
      status = "calculated";
      revision = august;
    }
    return route.fulfill({
      json: {
        pid: id,
        organization_ref: WORKER.organization_ref,
        period_start: id === july ? "2026-07-01" : "2026-08-01",
        period_end: id === july ? "2026-07-31" : "2026-08-31",
        status,
      },
    });
  });
  await page.goto(path(july));
  await expect(page.getByTestId("action-approve")).toBeEnabled();
});

test("approval and payment name the run and only send on confirmation", async ({
  page,
}) => {
  const posts: string[] = [];
  page.on("request", (req) => {
    if (req.method() === "POST") posts.push(req.url());
  });
  for (const action of ["approve", "pay"]) {
    const button = page.getByTestId(`action-${action}`);
    await expect(button).toBeEnabled();
    const before = posts.length;
    for (const yes of [false, true]) {
      const prompt = page.waitForEvent("dialog");
      const click = button.click();
      const dialog = await prompt;
      expect(dialog.message()).toContain(WORKER.organization_ref);
      expect(dialog.message()).toContain("Jul 2026");
      if (yes) await dialog.accept();
      else await dialog.dismiss();
      await click;
      await expect.poll(() => posts.length).toBe(before + Number(yes));
    }
  }
  await expect(page.getByTestId("run-status")).toHaveText("paid");
  expect(posts.map((p) => new URL(p).pathname + new URL(p).search)).toEqual([
    `/api/proxy/payroll-runs/${july}/approve?revision=${july}`,
    `/api/proxy/payroll-runs/${july}/pay`,
  ]);
});

test("a slow or failed navigation hides the previous run and controls", async ({
  page,
}) => {
  let release!: () => void;
  const wait = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route(`**/api/proxy/payroll-runs/${august}`, async (r) => {
    await wait;
    await r.fulfill({ status: 500, json: {} });
  });
  const pending = page.waitForRequest(`**/api/proxy/payroll-runs/${august}`);
  await page.evaluate((href) => {
    const a = document.createElement("a");
    a.href = href;
    document.body.append(a);
    a.click();
  }, path(august));
  await pending;
  await expect(page.getByTestId("action-approve")).toHaveCount(0);
  release();
  await expect(page.getByTestId("error")).toBeVisible();
  await expect(page.getByTestId("action-approve")).toHaveCount(0);
  await page.goBack();
  await expect(page.getByTestId("action-approve")).toBeEnabled();
});

test("a new calculation discards the previous wage check and blocks approval if exceptions cannot be read", async ({
  page,
}) => {
  await page.getByTestId("min-wage-run").click();
  await expect(page.getByTestId("min-wage-note")).toHaveText("prior result");
  await page.getByTestId("action-reopen").click();
  await page.route("**/api/proxy/payroll-runs/*/exceptions?**", (r) =>
    r.fulfill({ status: 500, json: {} }),
  );
  await page.getByTestId("action-calculate").click();
  await expect(page.getByTestId("exceptions-error")).toBeVisible();
  await expect(page.getByTestId("min-wage-note")).toHaveCount(0);
  await expect(page.getByTestId("action-approve")).toBeDisabled();
});

test("a refused check and stale approval leave the run calculated", async ({
  page,
}) => {
  await page.route("**/api/proxy/payroll-runs/*/minimum-wage-check", (r) =>
    r.fulfill({ status: 503, json: {} }),
  );
  await page.getByTestId("min-wage-run").click();
  await expect(page.getByTestId("min-wage-error")).toBeVisible();
  await page.route("**/api/proxy/payroll-runs/*/approve?**", (r) =>
    r.fulfill({ status: 409, json: {} }),
  );
  page.once("dialog", (d) => d.accept());
  await page.getByTestId("action-approve").click();
  await expect(page.getByTestId("action-error")).toBeVisible();
  await expect(page.getByTestId("run-status")).toHaveText("calculated");
  await expect(page.getByTestId("action-pay")).toHaveCount(0);
  await page.reload();
  await expect(page.getByTestId("action-approve")).toBeEnabled();
  await expect(page.getByTestId("action-error")).toHaveCount(0);
  await expect(page.getByTestId("min-wage-error")).toHaveCount(0);
});

test("a legacy calculation without a revision must be reopened before approval", async ({
  page,
}) => {
  await page.route(
    "**/api/proxy/payroll-runs/*/payslips",
    (r) => r.fulfill({ json: [] }),
    { times: 1 },
  );
  await page.reload();
  await expect(page.getByTestId("exceptions-error")).toBeVisible();
  await expect(page.getByTestId("action-approve")).toBeDisabled();
  await page.getByTestId("action-reopen").click();
  await page.getByTestId("action-calculate").click();
  await expect(page.getByTestId("action-approve")).toBeEnabled();
});

test("a wage check that finishes after recalculation stays hidden", async ({
  page,
}) => {
  let release!: () => void;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  const check = "**/api/proxy/payroll-runs/*/minimum-wage-check";
  await page.route(
    check,
    async (route) => {
      await held;
      await route.fulfill({ json: { note: "old", workers: [], counts: {} } });
    },
    { times: 1 },
  );
  const started = page.waitForRequest(check);
  await page.getByTestId("min-wage-run").click();
  await started;
  await page.getByTestId("action-reopen").click();
  await page.getByTestId("action-calculate").click();
  await expect(page.getByTestId("action-approve")).toBeEnabled();
  const finished = page.waitForResponse(check);
  release();
  await (await finished).finished();
  await expect(page.getByTestId("min-wage-run")).toBeEnabled();
  await expect(page.getByTestId("min-wage-note")).toHaveCount(0);
});
