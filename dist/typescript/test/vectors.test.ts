import { deepStrictEqual } from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import * as shim from "../src/generated.ts";

const bin = process.env.POLY_CORE_BIN;
if (!bin) {
  throw new Error("POLY_CORE_BIN must be set to run TypeScript parity vectors");
}

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const inputDir = join(repoRoot, "vectors", "input");
const expectedDir = join(repoRoot, "vectors", "expected");

const files = readdirSync(inputDir)
  .filter((f) => f.endsWith(".json"))
  .sort();

if (files.length === 0) {
  throw new Error(`no parity vectors found in ${inputDir}`);
}

for (const name of files) {
  const vec = JSON.parse(readFileSync(join(inputDir, name), "utf8"));
  const exp = JSON.parse(readFileSync(join(expectedDir, name), "utf8"));
  const fn = (shim as Record<string, unknown>)[vec.port];
  if (typeof fn !== "function") {
    throw new Error(`missing port function '${vec.port}' in generated.ts`);
  }

  let actual: unknown;
  try {
    const value = fn(vec.input, bin);
    actual = { status: "ok", value };
  } catch (err: unknown) {
    if (err instanceof shim.PolyCoreError) {
      actual = { status: "err", error: { code: err.code, message: err.message } };
    } else {
      throw err;
    }
  }

  deepStrictEqual(actual, exp, `vector mismatch for ${name}`);
  console.log(`  ✓ ts ${name}`);
}
