# workforce-planning-management.github.io

The Workforce Planning Management documentation site for GitHub Pages: a static
SvelteKit build (`adapter-static`, Svelte 5 runes, Lily Design System widgets) of
the repository's own documents and role briefs.

This directory lives inside the monorepo,
`workforce-planning-management/workforce-planning-management`, and is
**exported** to its own repository,
`workforce-planning-management/workforce-planning-management.github.io`, with
`git subtree`, as [`../spec/monorepo-github-pages/`](../spec/monorepo-github-pages/index.md)
says. Change the site here; never work in the exported repository. What the site
does, and why, is [`../spec/github-pages-site.md`](../spec/github-pages-site.md)
(WPM-R217, WPM-D150, WPM-T392).

**Status (2026-11-04): published** at
<https://workforce-planning-management.github.io/>. To publish a change, see
"Publishing" below.

## What it shows

As of 2026-12-29, the site covers 53 locales. The addresses below use the same
section names in every language. The source directories have translated names
and are matched by `.locale-peer-id` (WPM-R311).

| Route | Document |
| --- | --- |
| `/` | the landing page, [`locales/en-001/index.md`](../locales/en-001/index.md) |
| `/<locale>/` | a locale's landing page, `locales/<locale>/index.md` (53 locales) |
| `/<locale>/start/` | the guided tutorial |
| `/<locale>/path-to-production/` | readiness estimates and what remains to be done |
| `/compare/`, `/compare/<slug>/` | [`docs/compare/`](../docs/compare/index.md) (11 products, English) |
| `/docs/` | [`index.md`](../index.md) |
| `/readme/` | [`README.md`](../README.md) |
| `/install/` | [`INSTALL.md`](../INSTALL.md) |
| `/tutorials/` | [`docs/tutorials/index.md`](../docs/tutorials/index.md), the list of tutorials; the header links to it on every page (WPM-T751) |
| `/first-hour/` | [`docs/tutorials/first-hour.md`](../docs/tutorials/first-hour.md) |
| `/evaluating-for-health-and-government/` | [`docs/tutorials/evaluating-for-health-and-government.md`](../docs/tutorials/evaluating-for-health-and-government.md) |
| `/family-bridges/` | [`docs/tutorials/family-bridges.md`](../docs/tutorials/family-bridges.md) |
| `/spec/` | [`spec/index.md`](../spec/index.md) |
| `/worldwide/` | [`spec/worldwide.md`](../spec/worldwide.md) |
| `/<locale>/privacy/` | the privacy notice, linked from every page's footer and from the application's |
| `/<locale>/for/` | a locale's list of role briefs (53 locales) |
| `/<locale>/for/<role>/` | a role brief (13 roles per locale, 689 briefs in total) |
| `/search/`, `/<locale>/search/` | search, in the browser, over the static `/search-index/<language>.json` files (see "Search index" below) |
| `/sitemap.xml`, `/sitemap-site.xml`, `/<locale>/sitemap.xml` | the index, the site's own documents, and one locale; canonical addresses only, so not `/` or `/search/` (WPM-T728) |
| `/404.html` | the not-found page, in each catalogue's language |
| `/.well-known/security.txt` | where to report a vulnerability (RFC 9116), pointing at [`SECURITY.md`](../SECURITY.md); `static/.well-known/` |

- A link between two of these documents stays on the site; a link to any other
  file in the repository goes to that file on GitHub. Raw HTML in the Markdown is
  shown as text.
- The header is the full Lily `PickerBar`: pages, search, theme (all 63), language,
  text size (all 7) and share. Choosing a language opens the same page in that
  locale, matched by its `.locale-peer-id`; a page with no translation of itself opens
  the locale's landing page, or its list of briefs.
- The site's own words are in `src/content/locales/`. The `ui(locale)` function in
  `src/lib/i18n.ts` looks for an exact match (`pt-br` or `zh-tw`), then the language
  (`cy-gb` uses `cy-001`). English is the fallback for an unknown language.
  A test checks that every catalogue has every key. AI assistants wrote the translations,
  which await native-speaker review.
- A landing page is plain Markdown: a section's list becomes cards, a numbered list
  steps, and a paragraph of only links a row of buttons.
- `<html lang dir>` are the page's locale from the first paint; the CSS uses logical
  properties only (WPM-T377). An ISO date in running text is shown in the page's locale
  inside `<time datetime>`; a date in code is left as written.
- The colour tokens hold 4.5:1 in all of Lily's themes; the tests sweep each one.

## Search index, canonical addresses and head links (WPM-T728)

- **What a search costs.** No page fetches the index until a search page has a query (`?q=`). It then fetches its own
  language's file, `/search-index/<language>.json`, shows that language's hits, and fetches the other languages'
  files, whose hits are listed below. A text that several locales share is stored once. Measured on 2026-12-11 from
  the build, gzip as GitHub Pages sends it: 21 files, the English one 103,798 bytes (it holds the documents and the
  comparisons), the others 19,308 to 37,600, and 567,300 together (2,360,153 before compression). The single
  `/search-index.json` this replaced was 918,502 bytes (4,741,160), all of it before the first result.
  `SEARCH_BUDGET` in `src/lib/search.ts` is the limit (125,000 for one file, 650,000 together); a unit test and an
  end-to-end test fail above it.
- **A search that is partly answered** (WPM-T795): a language that cannot be fetched hides no other, and the page says so. Twenty
  results are drawn at a time.
- **`hreflang` and descriptions** (WPM-T795): `hreflangLinks` in `src/lib/site.ts` writes `fr-001` as `fr` and leaves out
  `en-gb-oxendict`; `describe` in `src/lib/server/content.ts` takes a page's description from its first sentence.
- **One canonical rule** (`canonicalRoute` in `src/lib/site.ts`): `/` shows `/en-001/` and `/search/` is
  `/en-001/search/`, so those two name the `en-001` page as canonical; every other page is its own. The sitemaps
  list canonical addresses only. `/404.html` has no canonical.
- **Alternates.** A translated page lists every locale's copy of itself, itself included, and `x-default` (the
  `en-001` copy), with percent-encoded addresses, as the sitemaps do. The English-only documents and comparisons list
  none. End-to-end tests read these from the built pages and open every address they name.

## Content

The site does not read `..` when it builds: the exported repository has no
parent. `scripts/sync-content.mjs` copies the documents (and each brief's
`.locale-peer-id`) into `src/content/docs.json`, which is committed. After editing
any of the documents above, run in this directory:

```sh
pnpm run sync          # rewrite src/content/docs.json
pnpm run sync:check    # CI runs this: fails if the copy is stale
```

Every Lily theme stylesheet is copied from the installed `@lilydesignsystem/themes`
into `static/assets/themes/` on every install (`scripts/sync-themes.mjs`, as in the
UI) and is not committed.

## Build and test

Node 26 and pnpm.

```sh
pnpm install
pnpm run check                                  # svelte-check
pnpm run build                                  # prerenders every page into build/
PW_PORT=4197 CI=true pnpm exec playwright test  # every page, axe, every picker, every theme, locales, search, sitemaps
```

Another project on the same machine may hold Playwright's default port, 4173;
`PW_PORT` picks a free one. The monorepo's CI job `site` runs the same commands.
`BASE_PATH` (empty by default) serves the site from a sub-path if it is ever
published as a project site rather than the organization site.

## Publishing

Steps 1 to 3 were done once, on 2026-11-04 (WPM-T399); a new clone needs only
step 3. Every later publish is step 4.

1. On GitHub, create the empty public repository
   `workforce-planning-management/workforce-planning-management.github.io` (no
   README, licence or `.gitignore`, so the first push is not rejected).
2. In that repository, open Settings, then Pages, and set Source to
   **GitHub Actions**. The workflow `.github/workflows/deploy.yml` in this
   directory becomes that repository's root workflow; it builds the site and
   deploys it.
3. In the monorepo clone, add the remote (the `.git/config` entry the spec names):

   ```sh
   git remote add github-pages git@github.com:workforce-planning-management/workforce-planning-management.github.io.git
   ```

4. Merge any change to this directory into `main` and check `main` out, then from the monorepo root run:

   ```sh
   make publish-github-pages
   ```

   which runs `bin/publish-github-pages`: it checks that the remote exists, that
   `src/content/docs.json` is current, that this directory has no uncommitted
   change and that the checkout is `origin`'s `main`, then runs
   `git subtree push --prefix=workforce-planning-management.github.io github-pages main`.
5. Watch the "Deploy to GitHub Pages" run in the exported repository; the site is
   then at <https://workforce-planning-management.github.io/>.
6. If you want the read-only sibling export on disk, as the spec describes, clone
   it beside the monorepo and only ever pull into it:

   ```sh
   git clone git@github.com:workforce-planning-management/workforce-planning-management.github.io.git ~/git/workforce-planning-management/workforce-planning-management.github.io
   ```

Every later publish is step 4 again (and a `git pull` in the sibling export).

## Not done

- `/<locale>/path-to-production/` (WPM-R246): the readiness estimates are the author's, and the sliders keep nothing.

- The site's own words are in 23 catalogues (`src/content/locales/`), which cover the 21 languages of all 53 locales;
  every locale has a landing page and a tutorial (counted 2026-12-11). README, Install, the specification and
  `/compare/` are English. Theme names are English.
- The tutorials (`/tutorials/`, `/first-hour/`, `/evaluating-for-health-and-government/`, `/family-bridges/`) are English
  only, like the other documents: a locale's header names them in its catalogue's language, and the page it opens is
  English (`<html lang="en">`). The 23 catalogue titles were written by an AI assistant and are not reviewed (WPM-T751).
- The Bengali briefs write their dates in Bengali digits, not ISO, so those dates
  are left as written.
- Before the theme stylesheet loads (the first paint, or with JavaScript off) the
  page uses the light fallbacks of the tokens, whatever the system preference.
- GitHub Pages cannot send HTTP headers, so the content security policy is a
  `<meta http-equiv>` tag, which cannot carry `frame-ancestors`.
- Axe audits every document and list, but only one brief of each locale.
