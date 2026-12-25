#!/usr/bin/env node
// Checks that a release tag and every file with a version agree.
// Run: `node scripts/check-version.mjs v1.0.0`.
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path) => readFileSync(join(root, path), "utf8");
const tag = process.argv[2] ?? "";
const wanted = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag)?.[1];
if (!wanted) {
  console.error(`"${tag}" isn't a release tag such as v1.0.0`);
  process.exit(1);
}

const versions = {
  "Cargo.toml": /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(read("Cargo.toml"))?.[1],
  "package.json": JSON.parse(read("package.json")).version,
  "apps/desktop/package.json": JSON.parse(read("apps/desktop/package.json")).version,
  "apps/desktop/src-tauri/tauri.conf.json": JSON.parse(
    read("apps/desktop/src-tauri/tauri.conf.json"),
  ).version,
};
const wrong = Object.entries(versions).filter(([, version]) => version !== wanted);
for (const [file, version] of wrong) console.error(`${file} has version ${version}, not ${wanted}`);
if (wrong.length > 0) process.exit(1);
console.log(`Every file has version ${wanted}.`);
