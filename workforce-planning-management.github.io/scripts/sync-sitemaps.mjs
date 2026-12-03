// Keep `locales/<locale>/sitemap.xml` (the repository's copy of each locale's sitemap) identical to the one the site builds at
// `/<locale>/sitemap.xml`, so it is never written by hand. Run after `pnpm run build`:
//
//   node scripts/sync-sitemaps.mjs           write every locale's file
//   node scripts/sync-sitemaps.mjs --check   fail if any file is missing or differs (CI)
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const site = join(here, "..");
const locales = join(site, "..", "locales");
const check = process.argv.includes("--check");

const folders = readdirSync(locales, { withFileTypes: true })
  .filter((d) => d.isDirectory() && !d.name.startsWith("."))
  .map((d) => d.name)
  .sort();
const stale = [];
for (const locale of folders) {
  const built = join(site, "build", locale, "sitemap.xml");
  if (!existsSync(built)) {
    stale.push(`${locale}: the site did not build /${locale}/sitemap.xml (run pnpm run build first)`);
    continue;
  }
  const wanted = readFileSync(built, "utf8");
  const file = join(locales, locale, "sitemap.xml");
  const have = existsSync(file) ? readFileSync(file, "utf8") : null;
  if (have === wanted) continue;
  if (check) stale.push(`locales/${locale}/sitemap.xml is ${have === null ? "missing" : "out of date"}`);
  else writeFileSync(file, wanted);
}
if (check && stale.length) {
  console.error(`${stale.join("\n")}\nrun: cd workforce-planning-management.github.io && pnpm run build && pnpm run sync:sitemaps`);
  process.exit(1);
}
if (!check && stale.length) {
  console.error(stale.join("\n"));
  process.exit(1);
}
console.log(check ? `${folders.length} locale sitemaps are current` : `wrote ${folders.length} locale sitemaps`);
