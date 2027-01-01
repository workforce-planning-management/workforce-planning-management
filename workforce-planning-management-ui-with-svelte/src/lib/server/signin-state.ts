// A sign-in return is taken at once only in the browser that asked for it. Without this, a link or a code that somebody
// else asked for would sign its visitor in to that somebody's account without a word. The mark says only that a sign-in
// was begun here, lasts an hour, and names nobody; `__Host-` keeps a neighbouring host from planting it.

import type { Cookies } from "@sveltejs/kit";
import { isLocalHttp } from "./session";

const NAME = "__Host-wpm_signin";
/** For plain http on this machine, where a browser will not keep a `__Host-` cookie. */
const LOCAL_NAME = "wpm_signin";

const nameFor = (url: URL) => (isLocalHttp(url) ? LOCAL_NAME : NAME);
const optionsFor = (url: URL) =>
  ({
    path: "/",
    httpOnly: true,
    secure: !isLocalHttp(url),
    sameSite: "lax", // the return is a top-level navigation from the mail or the identity provider
  }) as const;

export function markSigninBegun(cookies: Pick<Cookies, "set">, url: URL): void {
  cookies.set(nameFor(url), "1", { ...optionsFor(url), maxAge: 60 * 60 });
}

export function signinBegunHere(
  cookies: Pick<Cookies, "get">,
  url: URL,
): boolean {
  return cookies.get(nameFor(url)) === "1";
}

export function forgetSigninBegun(
  cookies: Pick<Cookies, "delete">,
  url: URL,
): void {
  cookies.delete(nameFor(url), optionsFor(url));
}
