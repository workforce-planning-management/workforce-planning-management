// @vitest-environment node
// No visible text outside the catalogue, and no locale that quietly repeats English (WPM-R94).
//
// 1. Every component's template: any literal text a person would read (or a literal
//    placeholder, title, aria-label, alt or label) fails the test. Visible text belongs in
//    `content/locales/<locale>/ui.json` and is read with `t()`, `tf()` or `tv()`.
// 2. Every non-English `-001` locale: a value identical to English fails unless it is on the
//    allow-list, which names the reason (a brand, an acronym or a symbol, or a word that is
//    the same in that language).
// 3. Every token in the server's closed vocabularies has a `values.<token>` entry, so a status
//    or kind the server can send is never shown in English by default.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import allow from "./untranslated.allow.json";
import { codeText, dialogText, literalText } from "./svelte-text";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const locales = join(root, "content", "locales");

function walk(dir: string, accept: (file: string) => boolean): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...walk(path, accept));
    else if (accept(path)) out.push(path);
  }
  return out;
}

function flatten(
  node: Record<string, unknown>,
  prefix = "",
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(node)) {
    if (typeof value === "string") out[`${prefix}${key}`] = value;
    else
      Object.assign(
        out,
        flatten(value as Record<string, unknown>, `${prefix}${key}.`),
      );
  }
  return out;
}

const catalogue = (locale: string) =>
  flatten(JSON.parse(readFileSync(join(locales, locale, "ui.json"), "utf8")));

describe("no visible text outside the catalogue", () => {
  const files = [
    ...walk(join(root, "src", "routes"), (f) => f.endsWith(".svelte")),
    ...walk(join(root, "src", "lib", "components"), (f) =>
      f.endsWith(".svelte"),
    ),
  ];

  it("scans the templates", () => {
    expect(files.length).toBeGreaterThan(40);
  });

  it("finds literal text when there is some (the scanner works)", () => {
    const found = literalText(
      '<p class="x">Hello there</p><input placeholder="Search here" /><span>{n}</span><code>ls -l</code>',
    );
    expect(found.map((f) => f.text)).toEqual([
      "Hello there",
      'placeholder="Search here"',
    ]);
    // An arrow or a comparison inside an expression does not end a tag early.
    expect(
      literalText(
        '<button onclick={() => count > 1 && go()}>{t("a.b")}</button>',
      ).length,
    ).toBe(0);
  });

  it("finds literal text given to confirm, alert or prompt, and passes a catalogue call", () => {
    expect(
      dialogText(
        'if (!confirm(`Merge "${a.name}" into "${b.name}"?`)) return; window.alert("Saved"); prompt(\'Name\');',
      ),
    ).toEqual([
      'confirm(`Merge "${a.name}" into "${b.name}"?`)',
      'alert("Saved")',
      "prompt('Name')",
    ]);
    expect(
      dialogText(
        'confirm(t("emp.eraseConfirm")); window.confirm(tf("a.b", { name })); alert(message); confirm(`${n}`); onconfirm("Text here");',
      ),
    ).toEqual([]);
  });

  it("finds words in code, and passes keys, tokens, classes and comments", () => {
    expect(
      codeText(
        '<script>run(`Added ${p.label}.`); say("Added the past level.");</script><td aria-label={`Rename ${s.name}`}>{x ? `${v} of ${max}` : ", in catalogue"}</td>',
      ),
    ).toEqual([
      "Added ${}.",
      "Added the past level.",
      "Rename ${}",
      "${} of ${}",
      ", in catalogue",
    ]);
    expect(
      codeText(
        `<script>// It's "a comment here"
import x from "y z";
t("a.b"); tv("in_progress"); f(\`guides.\${role}.title\`);</script><p class={\`chip a-\${b}\`} class="one two">It's {t("c.d")}, isn't it</p>`,
      ),
    ).toEqual([]);
  });

  it("no code holds words of its own (WPM-T781)", () => {
    const offenders = files.flatMap((file) =>
      codeText(readFileSync(file, "utf8"))
        // A media query, and names that are the same in every language.
        .filter(
          (text) =>
            !text.startsWith("(max-width") &&
            !(allow.anyLocale as string[]).includes(text),
        )
        .map((text) => `${relative(root, file)}: ${text.slice(0, 90)}`),
    );
    expect(offenders, offenders.join("\n")).toEqual([]);
  });

  it("no expression falls back to an English word (WPM-T781)", () => {
    const offenders = files.flatMap((file) =>
      [
        ...readFileSync(file, "utf8").matchAll(
          /(?<!\$)\{[^{}"]*\?\? "\p{L}{2,}"\}|accessor: [^\n]*\?\? "\p{L}{2,}"/gu,
        ),
      ].map((m) => `${relative(root, file)}: ${m[0].slice(0, 90)}`),
    );
    expect(offenders, offenders.join("\n")).toEqual([]);
  });

  it("the service's own workings are shown as its words, marked as English (WPM-T781)", () => {
    const offenders = files.filter((file) =>
      /\{[\w.]+\.derivation\}</.test(readFileSync(file, "utf8")),
    );
    expect(
      offenders.map((f) => relative(root, f)),
      "use ServiceNote",
    ).toEqual([]);
  });

  it("a button that shows only a symbol has a name (WPM-T781)", () => {
    const button =
      /<button\b((?:[^>{]|\{(?:[^{}]|\{[^{}]*\})*\})*)>([^<{]*)<\/button>/g;
    const offenders = files.flatMap((file) =>
      [...readFileSync(file, "utf8").matchAll(button)]
        .filter(
          (m) => !/\p{L}{2}/u.test(m[2]!) && !/aria-label(ledby)?=/.test(m[1]!),
        )
        .map((m) => `${relative(root, file)}: ${m[0].slice(0, 90)}`),
    );
    expect(offenders, offenders.join("\n")).toEqual([]);
  });

  it("no dialog is given literal text", () => {
    const offenders = files.flatMap((file) =>
      dialogText(readFileSync(file, "utf8")).map(
        (text) => `${relative(root, file)}: ${text.slice(0, 90)}`,
      ),
    );
    expect(offenders, offenders.join("\n")).toEqual([]);
  });

  it("has none", () => {
    const offenders: string[] = [];
    for (const file of files) {
      for (const finding of literalText(readFileSync(file, "utf8"))) {
        if (!(allow.literalText as string[]).includes(finding.text)) {
          offenders.push(
            `${relative(root, file)}: ${finding.text.slice(0, 90)}`,
          );
        }
      }
    }
    expect(offenders, offenders.join("\n")).toEqual([]);
  });
});

describe("no locale repeats English", () => {
  const english = catalogue("en-001");
  const tolerated = allow.sameAsEnglish as Record<string, string[]>;
  for (const locale of readdirSync(locales)) {
    if (locale === "en-001" || !locale.endsWith("-001")) continue;
    it(`${locale} translates every key`, () => {
      const mine = catalogue(locale);
      const ok = new Set(tolerated[locale] ?? []);
      const offenders = Object.entries(english)
        .filter(([key, text]) => {
          const bare = text.replace(/\{\w+\}|WPM|ISCO|[—()·%/+]/g, "");
          return (
            mine[key] === text &&
            /[A-Za-z]{3,}/.test(bare) &&
            !ok.has(text) &&
            !(allow.anyLocale as string[]).includes(text)
          );
        })
        .map(([key, text]) => `${key}: ${text.slice(0, 70)}`);
      expect(offenders, offenders.join("\n")).toEqual([]);
    });
  }
});

describe("every server vocabulary token has a value entry", () => {
  const rules = join(
    root,
    "..",
    "workforce-planning-management-service-with-rust",
    // The rules are the domain crate's since WPM-T529.
    "crates",
    "workforce-planning-management-domain",
    "src",
  );
  const tables = new Set<string>();
  const tokens = new Set<string>();

  it("reads the vocabularies", () => {
    const privacy = readFileSync(join(rules, "privacy.rs"), "utf8");
    const list =
      /SOFT_DELETED_TABLES: &\[&str\] = &\[([^\]]*)\]/.exec(privacy)?.[1] ?? "";
    for (const m of list.matchAll(/"([a-z_]+)"/g)) tables.add(m[1]!);
    expect(tables.size).toBeGreaterThan(50);
    const notificationKinds = new Set<string>();
    const notify = readFileSync(join(rules, "notify.rs"), "utf8");
    const kinds =
      /pub const KINDS: &\[&str\] = &\[([^\]]*)\]/.exec(notify)?.[1] ?? "";
    for (const m of kinds.matchAll(/"([a-z_]+)"/g))
      notificationKinds.add(m[1]!);
    for (const file of walk(rules, (f) => f.endsWith(".rs"))) {
      const text = readFileSync(file, "utf8");
      for (const m of text.matchAll(
        /pub const ([A-Z_0-9]+): &\[&str\] = &\[([^\]]*)\];/g,
      )) {
        for (const t of m[2]!.matchAll(/"([^"]+)"/g)) {
          const token = t[1]!;
          if (tables.has(token) || token.includes(" ")) continue;
          if (m[1] === "KINDS" && notificationKinds.has(token)) continue;
          tokens.add(token);
        }
      }
    }
    expect(tokens.size).toBeGreaterThan(150);
  });

  it("has a values entry in English for each", () => {
    const values = catalogue("en-001");
    const missing = [...tokens].filter(
      (token) => !(`values.${token}` in values),
    );
    expect(missing, missing.join(", ")).toEqual([]);
  });
});

describe("a failure is shown from the catalogue (WPM-T261)", () => {
  const sources = walk(join(root, "src"), (f) =>
    /\.(svelte|ts)$/.test(f),
  ).filter((f) => !f.endsWith("write.ts"));

  it("no script turns an exception into text itself", () => {
    const offenders = sources.filter((file) =>
      /instanceof Error \?|String\((cause|e|err|error)\)|\b(cause|err)\.message/.test(
        readFileSync(file, "utf8"),
      ),
    );
    expect(
      offenders.map((f) => relative(root, f)),
      "use errorText(cause) from #lib/write",
    ).toEqual([]);
  });

  it("no script assigns an English sentence to an error", () => {
    const offenders = sources.filter((file) =>
      /\b\w*[eE]rror = ["'`][^"'`]*[ a-z][^"'`]*["'`]/.test(
        readFileSync(file, "utf8"),
      ),
    );
    expect(offenders.map((f) => relative(root, f))).toEqual([]);
  });

  it("only ErrorNote draws an error paragraph", () => {
    const offenders = sources.filter(
      (f) =>
        !f.endsWith("ErrorNote.svelte") &&
        /class="error"/.test(readFileSync(f, "utf8")),
    );
    expect(offenders.map((f) => relative(root, f))).toEqual([]);
  });

  it("every status the UI distinguishes has words in every -001 locale", () => {
    const keys = [
      "network",
      "unauthorized",
      "forbidden",
      "notFound",
      "conflict",
      "invalid",
      "server",
      "generic",
    ];
    for (const locale of readdirSync(locales).filter((l) =>
      l.endsWith("-001"),
    )) {
      const have = catalogue(locale);
      const missing = keys.filter((k) => !have[`errors.${k}`]);
      expect(missing, locale).toEqual([]);
    }
  });
});
