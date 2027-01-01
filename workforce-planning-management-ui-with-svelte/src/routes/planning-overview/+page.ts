import type { PageLoad } from "./$types";
import { navTitle } from "#lib/title.js";

export const load: PageLoad = ({ url }) => {
  return { title: navTitle("nav.planningOverview", url) };
};
