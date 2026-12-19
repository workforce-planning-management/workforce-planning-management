// Every Lily theme the installed `@lilydesignsystem/themes` holds, for the theme picker (WPM-R247, WPM-T757). The picker bar's own
// default list is older than the theme package when themes are added between its releases, so the ones it does not know yet are
// named here. A unit test compares this list with the installed stylesheets: a theme added or dropped by an update fails it.

import { DEFAULT_THEMES } from "@lilydesignsystem/svelte-picker-bar";

const NEWER = [
  "argentina-poncho",
  "australia-health-design-system",
  "australia-new-south-wales-design-system",
  "australia-queensland-government-design-system",
  "italy-designers-italia",
  "united-arab-emirates-aegov-design-system",
  "united-nations",
];

// The United Kingdom and United States themes come last (spec/lily-design-system-svelte-with-picker-bar), by the name shown.
const LAST = [
  "united-kingdom-government-digital-service",
  "united-kingdom-national-health-service-england-for-patients",
  "united-kingdom-national-health-service-england-for-practitioners",
  "united-kingdom-national-health-service-scotland-for-patients",
  "united-kingdom-national-health-service-scotland-for-practitioners",
  "united-kingdom-national-health-service-wales-for-patients",
  "united-kingdom-national-health-service-wales-for-practitioners",
  "united-kingdom-national-health-service-wales-dhcw-design-system-dark",
  "united-kingdom-national-health-service-wales-dhcw-design-system",
  "united-states-web-design-system",
];

/** The theme slugs to offer, in the order shown (the picker's own sort is off: it has one list and no "last"). */
export const THEMES: string[] = [
  ...[...new Set([...DEFAULT_THEMES, ...NEWER])]
    .filter((slug) => !LAST.includes(slug))
    .sort(),
  ...LAST,
];

/** Proper names a title-cased slug gets wrong; the picker bar holds the others. */
export const THEME_LABELS: Record<string, string> = {
  "united-arab-emirates-aegov-design-system":
    "United Arab Emirates AEGOV Design System",
};
