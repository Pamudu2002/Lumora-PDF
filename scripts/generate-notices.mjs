#!/usr/bin/env node
// Collects the license texts of everything that ships in the app into one file, which the About
// dialog shows: Rust crates, JavaScript packages, fonts and PDFium.
// Runs before every app build. Run by hand: `node scripts/generate-notices.mjs`.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const target = join(root, "apps/desktop/public/licenses.txt");
const LICENSE_FILE = /^(licen[sc]e|copying|notice|unlicense|copyright)/i;

const run = (program, args, options = {}) =>
  execFileSync(program, args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    ...options,
  });

const readText = (path) => readFileSync(path, "utf8").replace(/\r\n/g, "\n").trim();

/** The license files in a package's folder. */
function licenseTexts(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .filter((name) => LICENSE_FILE.test(name) && statSync(join(folder, name)).isFile())
    .sort()
    .map((name) => readText(join(folder, name)));
}

/** Crates that are compiled into the app (not the ones only used to build or test it). */
function rustCrates() {
  const host = /host: (.+)/.exec(run("rustc", ["-vV"]))?.[1]?.trim();
  const args = ["metadata", "--format-version", "1", "--locked"];
  if (host) args.push("--filter-platform", host);
  const { packages, resolve: graph } = JSON.parse(run("cargo", args));
  const nodes = new Map(graph.nodes.map((node) => [node.id, node]));
  const found = new Set();
  const waiting = packages.filter((p) => p.name === "lumora-desktop").map((p) => p.id);
  while (waiting.length > 0) {
    const id = waiting.pop();
    if (found.has(id)) continue;
    found.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some(({ kind }) => kind === null)) waiting.push(dep.pkg);
    }
  }
  return packages
    .filter((p) => found.has(p.id) && p.source !== null)
    .map((p) => ({
      name: `${p.name} ${p.version}`,
      license: p.license ?? "see text",
      home: p.repository ?? p.homepage ?? "",
      texts: licenseTexts(dirname(p.manifest_path)),
    }));
}

function jsPackages() {
  const output = run("pnpm", ["licenses", "list", "--json", "--prod"], {
    shell: process.platform === "win32",
  });
  return Object.values(JSON.parse(output))
    .flat()
    .map((p) => ({
      name: `${p.name} ${p.versions.join(", ")}`,
      license: p.license,
      home: p.homepage ?? "",
      texts: licenseTexts(p.paths[0]),
    }));
}

function pdfium() {
  const folder = join(root, "apps/desktop/src-tauri/resources/pdfium/licenses");
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .sort()
    .map((name) => ({
      name: `PDFium: ${name.replace(/\.\w+$/, "")}`,
      license: "see text",
      home: "https://pdfium.googlesource.com/pdfium/",
      texts: [readText(join(folder, name))],
    }));
}

const components = [...pdfium(), ...rustCrates(), ...jsPackages()];
// Many packages share a text word for word: it is printed once, with all their names.
const byText = new Map();
const withoutText = [];
for (const component of components) {
  if (component.texts.length === 0) withoutText.push(component);
  for (const text of component.texts) {
    byText.set(text, [...(byText.get(text) ?? []), component]);
  }
}

const line = ({ name, license, home }) => `  ${name} (${license})${home ? ` ${home}` : ""}`;
const rule = "-".repeat(80);
const parts = [
  "Lumora PDF is built with the open-source software below. Thank you to everyone who works on it.",
  ...[...byText].map(([text, owners]) => `${rule}\n${owners.map(line).join("\n")}\n\n${text}`),
];
if (withoutText.length > 0) {
  const list = withoutText.map(line).join("\n");
  parts.push(`${rule}\nThese packages name their license but don't include its text:\n\n${list}`);
}
mkdirSync(dirname(target), { recursive: true });
writeFileSync(target, `${parts.join("\n\n")}\n`);
console.log(`Wrote the licenses of ${components.length} components to ${target}`);
