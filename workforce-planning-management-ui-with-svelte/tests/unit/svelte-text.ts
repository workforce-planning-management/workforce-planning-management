// A small scanner for the visible text in Svelte templates, shared by the
// "no untranslated text" test (WPM-R94). It reads the template part of a component (not its
// `<script>` or `<style>`), and reports each run of literal text and each literal value of an
// attribute that a person reads (placeholder, title, aria-label, alt, label). It tracks tags,
// quoted attribute values and `{expression}` blocks, so an arrow `=>` or a comparison `>` inside
// an expression is not mistaken for the end of a tag.

const VOID = new Set([
  "area",
  "base",
  "br",
  "col",
  "embed",
  "hr",
  "img",
  "input",
  "link",
  "meta",
  "source",
  "track",
  "wbr",
]);
const SKIP_PARENT = new Set(["code", "pre", "kbd", "samp", "script", "style"]);
const ATTRIBUTES = [
  "placeholder",
  "title",
  "aria-label",
  "alt",
  "label",
  "aria-description",
];

/** Index just past the `}` matching the `{` at `i`. */
function scanBraces(s: string, i: number): number {
  let depth = 0;
  let j = i;
  while (j < s.length) {
    const c = s[j];
    if (c === '"' || c === "'" || c === "`") {
      const quote = c;
      j++;
      while (j < s.length && s[j] !== quote) {
        if (s[j] === "\\") j++;
        else if (quote === "`" && s[j] === "$" && s[j + 1] === "{")
          j = scanBraces(s, j + 1) - 1;
        j++;
      }
    } else if (c === "{") depth++;
    else if (c === "}") {
      depth--;
      if (depth === 0) return j + 1;
    }
    j++;
  }
  throw new Error(`unbalanced { at ${i}`);
}

/** Index just past the `>` that closes the tag opening at `i`. */
function scanTag(s: string, i: number): number {
  let j = i + 1;
  while (j < s.length) {
    const c = s[j];
    if (c === '"' || c === "'") {
      const quote = c;
      j++;
      while (j < s.length && s[j] !== quote) {
        if (s[j] === "{") j = scanBraces(s, j) - 1;
        j++;
      }
    } else if (c === "{") j = scanBraces(s, j) - 1;
    else if (c === ">") return j + 1;
    j++;
  }
  throw new Error(`unterminated tag at ${i}`);
}

type Token = { kind: "text" | "expr" | "block" | "tag"; value: string };

function tokenize(s: string): Token[] {
  const out: Token[] = [];
  let buf = "";
  const flush = () => {
    if (buf) out.push({ kind: "text", value: buf });
    buf = "";
  };
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    if (c === "<" && s.startsWith("<!--", i)) {
      flush();
      const j = s.indexOf("-->", i) + 3;
      out.push({ kind: "tag", value: s.slice(i, j) });
      i = j;
    } else if (c === "<" && /[A-Za-z/!:]/.test(s[i + 1] ?? "")) {
      flush();
      const j = scanTag(s, i);
      const tag = s.slice(i, j);
      const m = /^<(script|style)\b/.exec(tag);
      if (m) {
        const end = s.indexOf(`</${m[1]}>`, j) + m[1]!.length + 3;
        out.push({ kind: "tag", value: s.slice(i, end) });
        i = end;
        continue;
      }
      out.push({ kind: "tag", value: tag });
      i = j;
    } else if (c === "{") {
      flush();
      const j = scanBraces(s, i);
      const tok = s.slice(i, j);
      out.push({ kind: /^\{[#:/@]/.test(tok) ? "block" : "expr", value: tok });
      i = j;
    } else {
      buf += c;
      i++;
    }
  }
  flush();
  return out;
}

const tagName = (tag: string) =>
  /^<\/?\s*([A-Za-z][\w:.-]*)/.exec(tag)?.[1]?.toLowerCase() ?? "";

/** Letters a reader would read: two or more in a row, once entities and `{x}` are removed. */
export function hasWords(text: string): boolean {
  const plain = text
    .replace(/&[a-z]+;|&#\d+;/gi, " ")
    .replace(/\{[^{}]*\}/g, " ");
  return /[\p{L}\p{M}]{2,}/u.test(plain);
}

export interface Finding {
  kind: "text" | "attribute";
  text: string;
}

/**
 * The literal text a component hands to the browser's own dialogs: a quoted string or a template string given straight
 * to `confirm(`, `alert(` or `prompt(`, in the script or in a handler in the template. A reader reads it like any other
 * text, so it belongs in the catalogue (`confirm(t("..."))`); a call whose argument is not a literal is not reported.
 */
export function dialogText(source: string): string[] {
  const found: string[] = [];
  for (const m of source.matchAll(
    /(?<![\w.$])(?:window\.)?(confirm|alert|prompt)\(\s*(["'`])/g,
  )) {
    const quote = m[2]!;
    const start = m.index + m[0].length;
    let j = start;
    while (j < source.length && source[j] !== quote) {
      if (source[j] === "\\") j++;
      else if (quote === "`" && source[j] === "$" && source[j + 1] === "{")
        j = scanBraces(source, j + 1) - 1;
      j++;
    }
    const text = source.slice(start, j);
    // What a reader would read once each `${value}` is taken out.
    if (hasWords(text.replace(/\$\{[^{}]*\}/g, " ")))
      found.push(`${m[1]}(${quote}${text}${quote})`);
  }
  return found;
}

/** Every literal visible string in a component's template. */
export function literalText(source: string): Finding[] {
  const found: Finding[] = [];
  const stack: string[] = [];
  // Group consecutive text and expression tokens into one run, as a reader sees them.
  let run: Token[] = [];
  const endRun = () => {
    if (run.length === 0) return;
    const text = run
      .filter((t) => t.kind === "text")
      .map((t) => t.value)
      .join("");
    const parent = stack[stack.length - 1] ?? "";
    if (
      !SKIP_PARENT.has(parent) &&
      hasWords(text) &&
      !/^\s*https?:\/\/\S*\s*$/.test(text)
    ) {
      found.push({ kind: "text", text: text.replace(/\s+/g, " ").trim() });
    }
    run = [];
  };
  for (const token of tokenize(source)) {
    if (token.kind === "text" || token.kind === "expr") {
      run.push(token);
      continue;
    }
    endRun();
    if (token.kind === "block") continue;
    const tag = token.value;
    if (tag.startsWith("<!") || /^<(script|style)\b/.test(tag)) continue;
    const name = tagName(tag);
    for (const attribute of ATTRIBUTES) {
      const pattern = new RegExp(`\\b${attribute}="([^"]*)"`, "g");
      for (const m of tag.matchAll(pattern)) {
        if (hasWords(m[1]!))
          found.push({ kind: "attribute", text: `${attribute}="${m[1]}"` });
      }
    }
    if (tag.startsWith("</")) {
      if (stack[stack.length - 1] === name) stack.pop();
    } else if (!tag.trimEnd().endsWith("/>") && !VOID.has(name)) {
      stack.push(name);
    }
  }
  endRun();
  return found;
}

/** What is left of a component's code once what is not text is out: styles, comments, imports, and classes and other attributes for the machine. */
function withoutMachineText(source: string): string {
  const blank = (s: string) => s.replace(/[^\n]/g, " ");
  let s = source
    .replace(/<style[\s\S]*?<\/style>/g, blank)
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/(^|[^:"'`\w])\/\/[^\n]*/g, (m, before: string) =>
      before.concat(blank(m.slice(before.length))),
    )
    .replace(/^\s*import [^;]*;/gm, blank);
  // `class={...}` and the like, whole, whatever is inside the braces.
  const machine =
    /\s(?:class|style|href|rel|src|id|for|data-[\w-]+|aria-(?:controls|labelledby|describedby|current)|autocomplete|accept|pattern|d|points|transform)=/g;
  for (const m of [...s.matchAll(machine)].reverse()) {
    const from = m.index + m[0].length;
    const to =
      s[from] === "{"
        ? scanBraces(s, from)
        : s[from] === '"'
          ? s.indexOf('"', from + 1) + 1
          : from;
    s = s.slice(0, from) + blank(s.slice(from, to)) + s.slice(to);
  }
  return s;
}

/**
 * Words written straight into a component's code: a quoted string or a template string of more than one word, or one that
 * ends a sentence, wherever it stands: in an expression of the template, in an attribute or in the script. What stands in
 * a template string's `${...}` is code and is looked at by itself. A key, a token or a class has no space in it.
 */
export function codeText(source: string): string[] {
  const s = withoutMachineText(source);
  const found: string[] = [];
  const look = (from: number, to: number) => {
    let i = from;
    while (i < to) {
      const quote = s[i]!;
      // An apostrophe after a letter is a letter's ("It's"), not the start of a string.
      const opens =
        quote === '"' ||
        quote === "`" ||
        (quote === "'" && !/[\p{L}\d]/u.test(s[i - 1] ?? ""));
      if (!opens) {
        i++;
        continue;
      }
      let text = "";
      let j = i + 1;
      while (j < to && s[j] !== quote && (quote === "`" || s[j] !== "\n")) {
        if (s[j] === "\\") j++;
        else if (s[j] === "{" && (quote === '"' || s[j - 1] === "$")) {
          const end = scanBraces(s, j);
          look(j + 1, end - 1);
          j = end;
          text += "{}";
          continue;
        }
        text += s[j] ?? "";
        j++;
      }
      // An apostrophe in the text between two tags opens no string.
      if (s[j] !== quote) {
        i++;
        continue;
      }
      const plain = text.replace(/\$?\{\}/g, " {} ");
      if (
        /\p{L}{2,}[,.:;]?\s+\S|\S\s+\p{L}{2,}|\p{L}{2,}[.!?]$/u.test(
          plain.trim(),
        ) &&
        !/^\S+$/.test(text.trim())
      )
        found.push(text.trim());
      else if (/^\p{Lu}\p{Ll}+[.!?]$/u.test(text.trim()))
        found.push(text.trim());
      i = j + 1;
    }
  };
  look(0, s.length);
  return found;
}
