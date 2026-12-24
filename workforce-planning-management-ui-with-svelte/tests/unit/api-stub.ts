// The API stubbed by path for a component test: a path without a stub answers 404, so a wrong address fails the test.

import { vi } from "vitest";

type Answer = unknown | ((body: unknown) => unknown);
export const refused = (status: number, description: string) =>
  new Response(JSON.stringify({ error: "refused", description }), {
    status,
    headers: { "content-type": "application/json" },
  });

/** Stub the API: "METHOD /path?query" → the answer, or a function of the body. Gives back the writes, in order. */
export function api(answers: Record<string, Answer>): string[] {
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
