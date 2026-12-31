import fs from "node:fs";
import fsp from "node:fs/promises";
import path from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";

import {
  assert,
  assertComfyGraphValid,
  createSuiteContext,
  findBrowserExecutable,
  openStudioPage,
  startMockComfy,
  startMockLlama,
  withWorkspace,
} from "./lib/harness_client.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPORTS_DIR = path.join(__dirname, "reports");

const TIER_FILES = {
  1: path.join(__dirname, "tiers", "tier1_feature_coverage.mjs"),
  2: path.join(__dirname, "tiers", "tier2_boundary_negative.mjs"),
  3: path.join(__dirname, "tiers", "tier3_cross_feature.mjs"),
  4: path.join(__dirname, "tiers", "tier4_real_world.mjs"),
};

function parseCliArgs(argv) {
  const opts = {
    tier: "all",
    json: false,
    selfCheck: false,
    filter: null,
  };

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--tier" && i + 1 < argv.length) {
      opts.tier = argv[++i].toLowerCase();
    } else if (a.startsWith("--tier=")) {
      opts.tier = a.slice("--tier=".length).toLowerCase();
    } else if (a === "--json") {
      opts.json = true;
    } else if (a === "--self-check") {
      opts.selfCheck = true;
    } else if (a === "--filter" && i + 1 < argv.length) {
      opts.filter = argv[++i];
    } else if (a.startsWith("--filter=")) {
      opts.filter = a.slice("--filter=".length);
    } else if (a === "--help" || a === "-h") {
      console.log(
        "Usage: node tests/e2e_suite/run.mjs [--tier 1|2|3|4|all] [--json] [--self-check] [--filter <pattern>]",
      );
      process.exit(0);
    }
  }
  return opts;
}

async function runSingleTest(testDef, ctx, jsonMode) {
  const started = Date.now();
  try {
    await testDef.fn(ctx);
    const durationMs = Date.now() - started;
    if (!jsonMode) {
      console.log(`  [PASS] ${testDef.id}: ${testDef.name} (${durationMs}ms)`);
    }
    return {
      id: testDef.id,
      name: testDef.name,
      group: testDef.group || null,
      status: "PASS",
      durationMs,
      error: null,
    };
  } catch (err) {
    const durationMs = Date.now() - started;
    const message = err?.stack || err?.message || String(err);
    if (!jsonMode) {
      console.error(`  [FAIL] ${testDef.id}: ${testDef.name} (${durationMs}ms)\n         ${err?.message || err}`);
    }
    return {
      id: testDef.id,
      name: testDef.name,
      group: testDef.group || null,
      status: "FAIL",
      durationMs,
      error: message,
    };
  }
}

async function runSelfCheck(ctx, jsonMode) {
  const tests = [
    {
      id: "SELF-01",
      name: "Node.js v22+ & built-in WebSocket/fetch",
      fn: async () => {
        const major = Number(process.versions.node.split(".")[0]);
        assert.ok(major >= 22, `Expected Node >= 22, got ${process.versions.node}`);
        assert.equal(typeof globalThis.WebSocket, "function");
        assert.equal(typeof globalThis.fetch, "function");
      },
    },
    {
      id: "SELF-02",
      name: "CDP browser executable discovery",
      fn: async () => {
        const exe = findBrowserExecutable();
        assert.ok(exe, "No headless Chromium/Chrome/Edge executable found");
      },
    },
    {
      id: "SELF-03",
      name: "rust_harness build, /health, get_system_specs & build_image_workflow",
      fn: async () => {
        const rh = await ctx.getRustHarness();
        const health = await rh.health();
        assert.equal(health.ok, true);
        assert.ok(health.capabilities && typeof health.capabilities === "object");

        const specs = await rh.invoke("get_system_specs");
        assert.ok(specs.gpu && typeof specs.gpu.name === "string");
        assert.ok(specs.recommended_path && specs.recommended_path.length > 0);

        const graph = await rh.invoke("build_image_workflow", {
          mode: "txt2img",
          prompt: "self check scenic portrait",
          width: 1024,
          height: 1024,
        });
        assertComfyGraphValid(graph);
      },
    },
    {
      id: "SELF-04",
      name: "mock_llama + workspace_fx + rust_harness enhance_prompt end-to-end",
      fn: async () => {
        const llama = await startMockLlama();
        try {
          await withWorkspace(
            async (ws) => {
              const rh = await ctx.getRustHarness();
              const pngPath = await ws.createPng("ref.png");
              const wavPath = await ws.createWav("tone.wav", { durationSec: 0.25 });
              const mp4Path = await ws.createMp4("clip.mp4", { durationSec: 0.4 });
              assert.ok(fs.existsSync(pngPath));
              assert.ok(fs.existsSync(wavPath));
              assert.ok(fs.existsSync(mp4Path));

              const res = await rh.invoke("enhance_prompt", {
                prompt: "девушка на закате",
                category: "image",
                tab: "txt2img",
                lora_mode: "off",
                workspace_path: ws.workspacePath,
              });
              assert.ok(res.prompt_en && res.prompt_en.length > 20);
              assert.equal(llama.requests.length, 1);
              assert.ok(llama.lastRequest().body.messages.length >= 2);
            },
            { llamaPort: llama.port },
          );
        } finally {
          await llama.close();
        }
      },
    },
    {
      id: "SELF-05",
      name: "mock_comfy HTTP + WS + ComfyClient comfy_submit_test",
      fn: async () => {
        const comfy = await startMockComfy();
        try {
          const rh = await ctx.getRustHarness();
          const graph = await rh.invoke("build_image_workflow", {
            mode: "txt2img",
            prompt: "comfy self check",
          });
          assertComfyGraphValid(graph);

          const submit = await rh.invoke("comfy_submit_test", {
            base_url: comfy.url,
            graph,
          });
          assert.equal(submit.available, true);
          assert.ok(submit.prompt?.prompt_id);
          assert.equal(comfy.submittedPrompts.length, 1);

          const viewRes = await fetch(`${comfy.url}/view?filename=out.png`);
          assert.equal(viewRes.status, 200);
          const buf = Buffer.from(await viewRes.arrayBuffer());
          assert.equal(buf.slice(0, 4).toString("latin1"), "\x89PNG");
        } finally {
          await comfy.close();
        }
      },
    },
    {
      id: "SELF-06",
      name: "vite_server + CDP headless browser + tauri_shim React UI mount",
      fn: async () => {
        const vite = await ctx.getViteServer();
        const rh = await ctx.getRustHarness();
        const comfy = await startMockComfy();
        await withWorkspace(async (ws) => {
          const studio = await openStudioPage({
            viteUrl: vite.url,
            tauriMode: "rust",
            rustHarness: rh,
            mockComfy: comfy,
            workspacePath: ws.workspacePath,
            enterStudio: true,
          });
          try {
            await studio.page.waitForCondition(
              `window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs")`,
              10000,
            );
            const bodyText = await studio.page.textContent();
            assert.ok(bodyText.includes("XAXiX") || bodyText.includes("Изображения"), "Studio UI did not render expected Russian labels");
            const invokes = await studio.getInvokes();
            assert.ok(invokes.some((i) => i.cmd === "get_system_specs"), "Expected get_system_specs Tauri invoke from UI");
            assert.equal(studio.page.errors().length, 0, `Unexpected browser errors: ${studio.page.errors().join("; ")}`);
          } finally {
            await studio.close();
            await comfy.close();
          }
        });
      },
    },
  ];

  if (!jsonMode) console.log("\n=== Self-Check ===");
  const results = [];
  for (const t of tests) {
    results.push(await runSingleTest(t, ctx, jsonMode));
  }
  return results;
}

async function loadTierTests(tierNum) {
  const tierPath = TIER_FILES[tierNum];
  if (!tierPath || !fs.existsSync(tierPath)) {
    throw new Error(`Missing tier test file for Tier ${tierNum}: ${tierPath}`);
  }
  const mod = await import(pathToFileURL(tierPath).href);
  const collected = [];
  const addTest = (idOrDef, nameOrFn, maybeFn) => {
    if (typeof idOrDef === "object" && idOrDef !== null) {
      collected.push(idOrDef);
    } else if (typeof nameOrFn === "function") {
      collected.push({ id: idOrDef, name: idOrDef, fn: nameOrFn });
    } else {
      collected.push({ id: idOrDef, name: nameOrFn, fn: maybeFn });
    }
  };

  if (typeof mod.registerTests === "function") {
    await mod.registerTests(addTest);
  } else if (Array.isArray(mod.tests)) {
    for (const t of mod.tests) collected.push(t);
  } else if (typeof mod.default === "function") {
    await mod.default(addTest);
  } else {
    throw new Error(`Tier module ${tierPath} must export registerTests(addTest) or tests[]`);
  }
  return collected;
}

async function main() {
  const opts = parseCliArgs(process.argv.slice(2));
  const ctx = createSuiteContext();
  const startedAt = new Date().toISOString();
  const suiteStartMs = Date.now();
  const report = {
    startedAt,
    finishedAt: null,
    durationMs: 0,
    mode: opts.selfCheck ? "self-check" : `tier:${opts.tier}`,
    filter: opts.filter,
    tiers: {},
    summary: { total: 0, passed: 0, failed: 0 },
  };

  let harnessError = null;

  try {
    if (opts.selfCheck) {
      const results = await runSelfCheck(ctx, opts.json);
      const passed = results.filter((r) => r.status === "PASS").length;
      const failed = results.length - passed;
      report.tiers["self-check"] = { total: results.length, passed, failed, tests: results };
      report.summary.total += results.length;
      report.summary.passed += passed;
      report.summary.failed += failed;
    } else {
      const selectedTiers =
        opts.tier === "all"
          ? [1, 2, 3, 4]
          : opts.tier
              .split(",")
              .map((s) => Number(s.trim()))
              .filter((n) => [1, 2, 3, 4].includes(n));

      if (selectedTiers.length === 0) {
        throw new Error(`Invalid --tier value '${opts.tier}'. Use 1|2|3|4|all`);
      }

      const filterRe = opts.filter ? new RegExp(opts.filter, "i") : null;

      for (const tierNum of selectedTiers) {
        let tests = await loadTierTests(tierNum);
        if (filterRe) {
          tests = tests.filter((t) => filterRe.test(t.id) || filterRe.test(t.name));
        }

        if (!opts.json) {
          console.log(`\n=== Tier ${tierNum} (${tests.length} tests) ===`);
        }

        const results = [];
        for (const t of tests) {
          results.push(await runSingleTest(t, ctx, opts.json));
        }

        const passed = results.filter((r) => r.status === "PASS").length;
        const failed = results.length - passed;
        report.tiers[`tier${tierNum}`] = { total: results.length, passed, failed, tests: results };
        report.summary.total += results.length;
        report.summary.passed += passed;
        report.summary.failed += failed;
      }
    }
  } catch (err) {
    harnessError = err?.stack || err?.message || String(err);
    report.harnessError = harnessError;
    if (!opts.json) {
      console.error(`\n[HARNESS ERROR] ${harnessError}`);
    }
  } finally {
    await ctx.close();
  }

  report.finishedAt = new Date().toISOString();
  report.durationMs = Date.now() - suiteStartMs;

  await fsp.mkdir(REPORTS_DIR, { recursive: true });
  await fsp.writeFile(path.join(REPORTS_DIR, "latest.json"), JSON.stringify(report, null, 2), "utf8");

  if (opts.json) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log("\n=== Summary ===");
    for (const [k, v] of Object.entries(report.tiers)) {
      const badge = v.failed === 0 ? "PASS" : "FAIL";
      console.log(`  ${k}: ${badge} (${v.passed}/${v.total} passed, ${v.failed} failed)`);
    }
    console.log(
      `  TOTAL: ${report.summary.passed}/${report.summary.total} passed, ${report.summary.failed} failed (${report.durationMs}ms)`,
    );
    console.log(`  Report: ${path.join(REPORTS_DIR, "latest.json")}`);
  }

  const exitOk = !harnessError && report.summary.failed === 0 && report.summary.total > 0;
  process.exit(exitOk ? 0 : 1);
}

main();
