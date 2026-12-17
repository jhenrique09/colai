#!/usr/bin/env node
// Checks that every locales/<lang>/<file>.ftl defines the same message ids as the English one,
// and that the Fluent syntax parses. Usage: node app/scripts/check-i18n.mjs (from anywhere).

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { FluentResource } from "@fluent/bundle";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../locales");
const langs = readdirSync(root, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
const reference = "en";
let failed = false;

function ids(lang, file) {
  const src = readFileSync(join(root, lang, file), "utf8");
  // FluentResource silently skips broken entries; detect them via "Junk"-like gaps by counting ids.
  const res = new FluentResource(src);
  const parsed = new Set(res.body.map((m) => m.id));
  const declared = [...src.matchAll(/^(-?[a-zA-Z][\w-]*)\s*=/gm)].map((m) => m[1]);
  for (const id of declared) {
    if (!parsed.has(id)) {
      console.error(`✗ ${lang}/${file}: "${id}" does not parse`);
      failed = true;
    }
  }
  const dupes = declared.filter((id, i) => declared.indexOf(id) !== i);
  for (const d of dupes) {
    console.error(`✗ ${lang}/${file}: "${d}" is defined twice`);
    failed = true;
  }
  return new Set(declared);
}

for (const file of readdirSync(join(root, reference)).filter((f) => f.endsWith(".ftl"))) {
  const ref = ids(reference, file);
  for (const lang of langs.filter((l) => l !== reference)) {
    let other;
    try {
      other = ids(lang, file);
    } catch {
      console.error(`✗ ${lang}/${file} is missing`);
      failed = true;
      continue;
    }
    for (const id of ref) if (!other.has(id)) (console.error(`✗ ${lang}/${file}: missing "${id}"`), (failed = true));
    for (const id of other) if (!ref.has(id)) (console.error(`✗ ${lang}/${file}: extra "${id}"`), (failed = true));
  }
  console.log(`${failed ? "…" : "✓"} ${file}: ${ref.size} ids × ${langs.length} languages`);
}

process.exit(failed ? 1 : 0);
