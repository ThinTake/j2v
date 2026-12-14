#!/usr/bin/env node
// Optional Chromium oracle for extracted WPT vectors.
// Usage: node scripts/verify-wpt-vectors-chromium.mjs [--allow-skip]
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const allowSkip = process.argv.includes("--allow-skip");
const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const vectorsDir = join(repoRoot, "crates", "j2v-css", "tests", "wpt_vectors");
const mismatchPath = join(repoRoot, ".j2v", "wpt-oracle-mismatches.json");

function skipOrFail() {
  console.log("ORACLE_SKIPPED: Chromium/Playwright not installed");
  process.exit(allowSkip ? 0 : 2);
}

async function loadPlaywright() {
  const candidates = [
    "playwright",
    "playwright-core",
    process.env.PLAYWRIGHT_PATH,
    join(repoRoot, ".j2v", "oracle-deps", "node_modules", "playwright-core", "index.mjs"),
    join(repoRoot, ".j2v", "oracle-deps", "node_modules", "playwright", "index.mjs"),
  ].filter(Boolean);
  for (const candidate of candidates) {
    try {
      const specifier =
        candidate.includes("/") || candidate.includes("\\")
          ? (existsSync(candidate) ? pathToFileURL(candidate).href : null)
          : candidate;
      if (!specifier) continue;
      const mod = await import(specifier);
      const chromium = mod.chromium ?? mod.default?.chromium;
      if (chromium) return chromium;
    } catch {
      // Try the next candidate.
    }
  }
  return null;
}

const normalize = (value) =>
  String(value ?? "").trim().toLowerCase().replace(/\s+/g, " ");

function loadVectorFiles() {
  if (!existsSync(vectorsDir)) return [];
  return readdirSync(vectorsDir)
    .filter((name) => name.endsWith(".json") && name !== "manifest.json")
    .sort()
    .map((name) => ({
      name,
      data: JSON.parse(readFileSync(join(vectorsDir, name), "utf8")),
    }));
}

const chromium = await loadPlaywright();
if (!chromium) skipOrFail();

async function launchBrowser(chromium) {
  const attempts = [
    { headless: true },
    { headless: true, channel: "chrome" },
    { headless: true, channel: "msedge" },
  ];
  for (const opts of attempts) {
    try {
      return await chromium.launch(opts);
    } catch {
      // Try the next browser binary / channel.
    }
  }
  return null;
}

const browser = await launchBrowser(chromium);
if (!browser) skipOrFail();

const mismatches = [];
let checked = 0;
let agreed = 0;

try {
  const context = await browser.newContext({
    viewport: { width: 800, height: 600 },
  });
  const page = await context.newPage();

  async function evaluateFileCases(cases, setupCss) {
    return page.evaluate(
      ({ cases, setupCss }) => {
        const container = document.getElementById("container");
        const target = document.getElementById("target");
        let styleEl = document.getElementById("wpt-setup");
        if (!styleEl) {
          styleEl = document.createElement("style");
          styleEl.id = "wpt-setup";
          document.head.appendChild(styleEl);
        }
        styleEl.textContent = setupCss ?? "";
        return cases.map((caseData) => {
          container.removeAttribute("style");
          target.removeAttribute("style");
          const prop = caseData.property;
          const computed = (el) => getComputedStyle(el).getPropertyValue(prop);
          let actual = "";
          if (caseData.kind === "valid" || caseData.kind === "computed") {
            target.style.setProperty(prop, caseData.value);
            actual =
              caseData.kind === "computed"
                ? computed(target)
                : target.style.getPropertyValue(prop);
          } else if (caseData.kind === "invalid") {
            target.style.setProperty(prop, caseData.value);
            actual = target.style.getPropertyValue(prop);
          } else if (caseData.kind === "inherited" || caseData.kind === "not_inherited") {
            const before = computed(target);
            container.style.setProperty(prop, caseData.value);
            actual = computed(target);
            return { actual, containerActual: computed(container), before };
          }
          return { actual };
        });
      },
      { cases, setupCss },
    );
  }

  for (const { name, data } of loadVectorFiles()) {
    for (const fileEntry of data.files ?? []) {
      const cases = fileEntry.cases ?? [];
      if (cases.length === 0) continue;
      await page.setContent(
        `<!doctype html><html><head><style>html { font-size: 16px; }</style></head>` +
          `<body><div id="container"><div id="target"></div></div></body></html>`,
      );
      const results = await evaluateFileCases(cases, fileEntry.setup_css);
      for (let i = 0; i < cases.length; i++) {
        const caseData = cases[i];
        const result = results[i];
        checked += 1;
        const actual = normalize(result.actual);
        let ok = false;
        let reason = "";
        if (caseData.kind === "invalid") {
          ok = actual === "";
          reason = "invalid value was accepted by Chromium";
        } else if (caseData.kind === "computed") {
          const expected = (caseData.expected ?? [caseData.value]).map(normalize);
          ok = expected.includes(actual);
          reason = "computed value disagrees with Chromium";
        } else if (caseData.kind === "valid") {
          const expected = (caseData.expected ?? [caseData.value]).map(normalize);
          ok = actual !== "" && (expected.includes(actual) || actual === normalize(caseData.value));
          reason = "valid value was rejected or reserialized differently by Chromium";
        } else if (caseData.kind === "inherited") {
          ok = actual !== "" && actual === normalize(result.containerActual);
          reason = "target did not inherit the container computed value in Chromium";
        } else if (caseData.kind === "not_inherited") {
          ok = actual === normalize(result.before);
          reason = "target changed although the property is not inherited in Chromium";
        } else {
          ok = actual !== "";
          reason = "unknown kind";
        }
        if (ok) {
          agreed += 1;
        } else {
          mismatches.push({
            file: name,
            wpt_path: fileEntry.wpt_path,
            id: caseData.id,
            kind: caseData.kind,
            property: caseData.property,
            value: caseData.value ?? null,
            expected: caseData.expected ?? null,
            actual: result.actual,
            reason,
          });
        }
      }
    }
  }
} finally {
  await browser.close();
}

mkdirSync(dirname(mismatchPath), { recursive: true });
writeFileSync(mismatchPath, `${JSON.stringify(mismatches, null, 2)}\n`);

const mismatched = mismatches.length;
console.log(`checked=${checked} agreed=${agreed} mismatched=${mismatched}`);
console.log(`wrote ${mismatchPath}`);
process.exit(mismatched > 0 ? 1 : 0);
