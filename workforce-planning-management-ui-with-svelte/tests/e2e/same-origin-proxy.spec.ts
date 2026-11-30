// WPM-R299: a form on another origin that posts to the API proxy is refused, with the session cookie present.
// Nothing here is stubbed: the request reaches the real proxy route in the preview server. The refusal is decided before any
// token exchange, so no API or authentication service is needed. A second origin is a small local server.

import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "@playwright/test";

let attacker: Server;
let port: number;

test.beforeAll(async () => {
  attacker = createServer((req, res) => {
    // A page that posts a form to the target the moment it loads, as a hostile page would.
    const target = new URL(req.url ?? "/", "http://x").searchParams.get(
      "target",
    );
    res.setHeader("content-type", "text/html");
    res.end(
      `<form id=f method=post action="${target}"><input name=x value=1></form><script>f.submit()</script>`,
    );
  });
  await new Promise<void>((done) => attacker.listen(0, "127.0.0.1", done));
  port = (attacker.address() as AddressInfo).port;
});

test.afterAll(async () => {
  await new Promise((done) => attacker.close(done));
});

test.describe("a state-changing request from another origin", () => {
  for (const host of ["localhost", "127.0.0.1"]) {
    test(`a form on ${host}:<other port> is refused although the session cookie is set`, async ({
      page,
      baseURL,
    }) => {
      // `localhost:<port>` is the same site as the app and a different origin: the case `SameSite` alone does not stop.
      // `127.0.0.1` is another site altogether.
      await page.context().addCookies([
        {
          name: "mxi_session",
          value: "a-session-id",
          url: baseURL!,
        },
      ]);
      const target = `${baseURL}/api/proxy/workers`;
      const refused = page.waitForResponse(
        (response) => response.url() === target,
      );
      await page.goto(
        `http://${host}:${port}/?target=${encodeURIComponent(target)}`,
      );
      const response = await refused;
      expect(response.request().method()).toBe("POST");
      expect(response.status()).toBe(403);
      // Which layer answered: a form body is a type SvelteKit's own origin check covers, and it speaks first with a plain-text
      // 403 ("Cross-site POST form submissions are forbidden"). A browser cannot send another origin's JSON without a
      // preflight the proxy never grants, so this test cannot reach the proxy's own guard; the unit tests do
      // (proxy-same-origin.test.ts). Here the claim is the outcome: refused, with the cookie set.
    });
  }

  test("the same request from the app's own page is not refused for its origin", async ({
    page,
    baseURL,
  }) => {
    await page.context().addCookies([
      {
        name: "mxi_session",
        value: "a-session-id",
        url: baseURL!,
      },
    ]);
    await page.goto("/robots.txt");
    const result = await page.evaluate(async () => {
      const response = await fetch("/api/proxy/workers", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: "{}",
      });
      return { status: response.status, text: await response.text() };
    });
    // Whatever it is, it is not the origin refusal: the guard let it through to the exchange, which has no service to reach.
    expect(result.text).not.toContain("not_same_origin");
  });
});
