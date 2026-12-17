import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  acceptedLicenses,
  isAccepted,
  licenseFiles,
  notices,
  packages,
} from "./frontend-notices.mjs";

const ACCEPTED = ["MIT", "Apache-2.0", "ISC"];

describe("acceptedLicenses", () => {
  it("reads the top-level list, not per-crate exceptions", () => {
    const toml = `# comment
accepted = [
    "MIT", # preferred
    "Apache-2.0",
]
targets = ["x86_64-unknown-linux-gnu"]

[some-crate]
accepted = ["LGPL-3.0"]
`;
    expect(acceptedLicenses(toml)).toEqual(["MIT", "Apache-2.0"]);
  });

  it("fails without a list", () => {
    expect(() => acceptedLicenses("targets = []")).toThrow(/accepted/);
  });
});

describe("isAccepted", () => {
  it.each([
    ["MIT", true],
    ["GPL-3.0-only", false],
    ["Apache-2.0 OR MIT", true],
    ["GPL-3.0-only OR MIT", true],
    ["MIT AND ISC", true],
    ["MIT AND GPL-3.0-only", false],
    ["(MIT OR GPL-2.0-only) AND ISC", true],
    ["(GPL-2.0-only OR LGPL-3.0-only) AND MIT", false],
    ["Apache-2.0 WITH LLVM-exception", true],
    ["GPL-2.0-only WITH Classpath-exception-2.0", false],
  ])("%s -> %s", (expression, expected) => {
    expect(isAccepted(expression, ACCEPTED)).toBe(expected);
  });

  it.each(["", "MIT OR", "(MIT", "MIT)", "MIT WITH", "AND MIT", "MIT ISC"])(
    "rejects malformed %j",
    (expression) => {
      expect(() => isAccepted(expression, ACCEPTED)).toThrow(
        /license expression|parentheses|exception/,
      );
    },
  );
});

describe("packages", () => {
  it("flattens pnpm's output into sorted name/version entries", () => {
    const json = {
      MIT: [
        { name: "react", versions: ["19.0.0"], paths: ["/p/react"], license: "MIT" },
        {
          name: "dup",
          versions: ["2.0.0", "1.0.0"],
          paths: ["/p/dup2", "/p/dup1"],
          license: "MIT",
          homepage: "https://dup.example",
        },
      ],
      "Apache-2.0 OR MIT": [
        {
          name: "@scope/api",
          versions: ["1.0.0"],
          paths: ["/p/api"],
          license: "Apache-2.0 OR MIT",
        },
      ],
    };
    expect(packages(json).map((p) => `${p.name}@${p.version} ${p.path}`)).toEqual([
      "@scope/api@1.0.0 /p/api",
      "dup@1.0.0 /p/dup1",
      "dup@2.0.0 /p/dup2",
      "react@19.0.0 /p/react",
    ]);
    expect(packages(json)[1]?.homepage).toBe("https://dup.example");
  });
});

describe("licenseFiles", () => {
  let dir = "";
  afterEach(() => {
    if (dir) rmSync(dir, { recursive: true, force: true });
  });

  it("reads license, copying and notice files, keeping indentation", () => {
    dir = mkdtempSync(join(tmpdir(), "notices-"));
    writeFileSync(join(dir, "LICENSE-MIT"), "\n\n   MIT License\n\nCopyright X\n\n");
    writeFileSync(join(dir, "NOTICE"), "Notice text");
    writeFileSync(join(dir, "README.md"), "not a license");
    writeFileSync(join(dir, "index.js"), "");
    mkdirSync(join(dir, "lib"));
    expect(licenseFiles(dir)).toEqual([
      { file: "LICENSE-MIT", text: "   MIT License\n\nCopyright X" },
      { file: "NOTICE", text: "Notice text" },
    ]);
  });
});

describe("notices", () => {
  const files = (path) => (path === "/none" ? [] : [{ file: "LICENSE", text: `text of ${path}` }]);

  it("renders each package with its license files", () => {
    const { text, problems } = notices(
      [
        { name: "a", version: "1.0.0", license: "MIT", path: "/a", homepage: "https://a.example" },
        { name: "b", version: "2.0.0", license: "Apache-2.0 OR MIT", path: "/b" },
      ],
      ACCEPTED,
      files,
    );
    expect(problems).toEqual([]);
    expect(text).toContain("Frontend (JavaScript) dependencies");
    expect(text).toContain("a@1.0.0 (MIT)\nhttps://a.example\n\n--- LICENSE ---\n\ntext of /a");
    expect(text).toContain("b@2.0.0 (Apache-2.0 OR MIT)\n\n--- LICENSE ---\n\ntext of /b");
  });

  it("reports licenses not accepted, malformed ones and missing files", () => {
    const { text, problems } = notices(
      [
        { name: "gpl", version: "1.0.0", license: "GPL-3.0-only", path: "/gpl" },
        { name: "broken", version: "1.0.0", license: "MIT OR", path: "/broken" },
        { name: "nolicense", version: "1.0.0", path: "/x" },
        { name: "nofile", version: "1.0.0", license: "MIT", path: "/none" },
      ],
      ACCEPTED,
      files,
    );
    expect(problems).toEqual([
      'gpl@1.0.0: license "GPL-3.0-only" is not accepted (see about.toml)',
      'broken@1.0.0: malformed license expression "MIT OR"',
      'nolicense@1.0.0: malformed license expression ""',
      "nofile@1.0.0: no license file found in /none",
    ]);
    expect(text).not.toContain("gpl@");
  });
});
