// Third-party notices for the frontend's production dependencies (what Vite
// bundles into the app), and the license allowlist check for them.
//
//   pnpm licenses list --prod --json | node scripts/frontend-notices.mjs about.toml
//
// Reads pnpm's JSON from stdin, the accepted licenses from about.toml (the same
// allowlist cargo-about uses for the Rust crates) and prints the notices to stdout.
// Exits with 1 and lists the offenders when a license is not accepted.

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The `accepted = [...]` array of about.toml (top level only). */
export function acceptedLicenses(aboutToml) {
  const match = /^accepted\s*=\s*\[([^\]]*)\]/m.exec(aboutToml);
  if (!match) {
    throw new Error("about.toml has no top-level `accepted = [...]` list");
  }
  return [...match[1].replace(/#.*$/gm, "").matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

function tokenize(expression) {
  return expression
    .replace(/\(/g, " ( ")
    .replace(/\)/g, " ) ")
    .split(/\s+/)
    .filter((t) => t !== "");
}

/**
 * Whether an SPDX license expression is satisfied by the accepted licenses:
 * `A OR B` needs one of them, `A AND B` both, `A WITH exception` needs `A`.
 * Throws on a malformed expression.
 */
export function isAccepted(expression, accepted) {
  const tokens = tokenize(expression);
  let pos = 0;
  const peek = () => tokens[pos];
  const next = () => tokens[pos++];

  function orExpr() {
    let ok = andExpr();
    while (peek() === "OR") {
      next();
      ok = andExpr() || ok;
    }
    return ok;
  }
  function andExpr() {
    let ok = atom();
    while (peek() === "AND") {
      next();
      ok = atom() && ok;
    }
    return ok;
  }
  function atom() {
    const token = next();
    if (token === "(") {
      const ok = orExpr();
      if (next() !== ")") throw new Error(`unbalanced parentheses in "${expression}"`);
      return ok;
    }
    if (token === undefined || ["OR", "AND", "WITH", ")"].includes(token)) {
      throw new Error(`malformed license expression "${expression}"`);
    }
    if (peek() === "WITH") {
      next();
      if (next() === undefined) throw new Error(`missing exception in "${expression}"`);
    }
    return accepted.includes(token);
  }

  const ok = orExpr();
  if (pos !== tokens.length) throw new Error(`malformed license expression "${expression}"`);
  return ok;
}

/** Packages from `pnpm licenses list --json`, one entry per name and version. */
export function packages(pnpmJson) {
  const result = [];
  for (const entries of Object.values(pnpmJson)) {
    for (const entry of entries) {
      entry.versions.forEach((version, i) => {
        result.push({
          name: entry.name,
          version,
          license: entry.license,
          path: entry.paths[i] ?? entry.paths[0],
          homepage: entry.homepage,
        });
      });
    }
  }
  return result.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

const LICENSE_FILE = /^(licen[cs]e|copying|notice)/i;

/** The license and notice files in a package directory: `[{ file, text }]`. */
export function licenseFiles(dir) {
  return readdirSync(dir)
    .filter((file) => LICENSE_FILE.test(file))
    .sort()
    .map((file) => ({
      file,
      text: readFileSync(join(dir, file), "utf8")
        .replace(/^\s*\n/, "")
        .trimEnd(),
    }));
}

/**
 * The notices text and the list of problems (licenses not accepted, packages
 * without a license file). `readFiles` is injectable for tests.
 */
export function notices(pkgs, accepted, readFiles = licenseFiles) {
  const problems = [];
  const sections = [];
  for (const pkg of pkgs) {
    const id = `${pkg.name}@${pkg.version}`;
    let ok = false;
    try {
      ok = isAccepted(pkg.license ?? "", accepted);
    } catch (e) {
      problems.push(`${id}: ${e.message}`);
      continue;
    }
    if (!ok) {
      problems.push(`${id}: license "${pkg.license}" is not accepted (see about.toml)`);
      continue;
    }
    const files = readFiles(pkg.path);
    if (files.length === 0) {
      problems.push(`${id}: no license file found in ${pkg.path}`);
      continue;
    }
    const header = [`${id} (${pkg.license})`, pkg.homepage].filter(Boolean).join("\n");
    const texts = files.map(({ file, text }) => `--- ${file} ---\n\n${text}`).join("\n\n");
    sections.push(`${"=".repeat(80)}\n${header}\n\n${texts}\n`);
  }
  const text = [
    "Frontend (JavaScript) dependencies",
    "",
    "The app's user interface bundles the following packages.",
    "",
    ...sections,
  ].join("\n");
  return { text, problems };
}

function main() {
  const [aboutPath] = process.argv.slice(2);
  if (!aboutPath) {
    console.error("usage: pnpm licenses list --prod --json | node frontend-notices.mjs about.toml");
    process.exit(2);
  }
  const accepted = acceptedLicenses(readFileSync(aboutPath, "utf8"));
  const pnpmJson = JSON.parse(readFileSync(0, "utf8"));
  const { text, problems } = notices(packages(pnpmJson), accepted);
  if (problems.length > 0) {
    console.error(`Frontend license check failed:\n  ${problems.join("\n  ")}`);
    process.exit(1);
  }
  process.stdout.write(text);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
