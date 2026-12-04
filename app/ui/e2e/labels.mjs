// Map labels test of the running desktop app (see edit.mjs for how to start it): the names
// of the nodes and links by default; per object type, the properties ticked in the style
// tab (names, input attributes, several lines); subcatchments; saved in the project.
//
//   node e2e/labels.mjs <copy of testdata/tiny.inp> [screenshot folder]

import { chromium } from "playwright-core";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

const [model, shots = "labels-shots"] = process.argv.slice(2);
if (!model) {
  console.error("usage: node e2e/labels.mjs <model.inp> [screenshot folder]");
  process.exit(2);
}
mkdirSync(shots, { recursive: true });

const browser = await chromium.connectOverCDP(`http://127.0.0.1:${process.env.CDP_PORT ?? 9222}`);
const page = browser.contexts().flatMap((c) => c.pages()).find((p) => !p.url().startsWith("devtools"));
if (!page) throw new Error("no app page found");
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

const S = (fn, arg) => page.evaluate(fn, arg);
const fail = (m) => {
  console.error(`FAILED: ${m}`);
  process.exit(1);
};
const step = async (name, fn) => {
  const r = await fn();
  console.log(`ok  ${name}${r !== undefined ? ` → ${JSON.stringify(r)}` : ""}`);
};
/** Texts of the labels drawn (null: no label layer). */
const texts = () =>
  S(() => {
    const l = window.swmmStudio.mapPerf.layers.find((l) => l.id === "labels");
    return l ? l.props.data.map((d) => d.t).sort() : null;
  });
/** Waits until the labels drawn are `want` (sorted). */
const expectTexts = async (want, what) => {
  const w = [...want].sort();
  const t0 = Date.now();
  let got = null;
  while (Date.now() - t0 < 5000) {
    got = await texts();
    if (JSON.stringify(got) === JSON.stringify(w)) return got;
    await page.waitForTimeout(100);
  }
  fail(`${what}: labels ${JSON.stringify(got)} instead of ${JSON.stringify(w)}`);
};
const tick = (title) => page.locator(`.label-table input[title="${title}"]`).click();
const open = async () => {
  await S((p) => window.swmmStudio.openModel(p), model);
  await page.waitForFunction(() => window.swmmStudio.getState().busy === null && window.swmmStudio.getState().model, null, { timeout: 30000 });
  await S(() => window.swmmStudio.setState({ crsDialog: false, sideTab: "style", selection: [] }));
};

await open();
if (await S(() => window.swmmStudio.getState().labels)) fail("the project of this copy turns map labels on: use a fresh copy of tiny.inp");

await step("by default the labels are the names of the nodes and links", async () => {
  await page.locator(".label-section .style-head input").click();
  await S(() => window.swmmStudio.setState((s) => ({ fitExtent: s.fitExtent + 1 })));
  return expectTexts(["J1", "J2", "J3", "Out1", "C1", "C2", "C3"], "default labels");
});

await step("the choice of properties is folded until unfolded", async () => {
  const tables = page.locator(".label-table");
  if ((await tables.count()) !== 0) fail("the label tables are shown before being unfolded");
  await page.locator(".label-choice-toggle").click();
  await tables.first().waitFor({ timeout: 3000 });
  return await tables.count();
});

await step("junctions: invert elevation instead of the name; outfalls keep theirs", async () => {
  await tick("Junction: Name");
  await tick("Junction: invert elevation");
  return expectTexts(["100", "99.2", "98.5", "Out1", "C1", "C2", "C3"], "junction inverts");
});

await step("conduits: name and length, on two lines", async () => {
  await tick("Conduit: length");
  return expectTexts(["100", "99.2", "98.5", "Out1", "C1\n120", "C2\n150", "C3\n90"], "conduit lengths");
});

await step("subcatchments: name and imperviousness; no label for an object type with nothing ticked", async () => {
  await tick("Outfall: Name");
  await tick("Subcatchment: Name");
  await tick("Subcatchment: imperviousness");
  await page.screenshot({ path: join(shots, "labels.png") });
  return expectTexts(["100", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90", "S1\n60", "S2\n35"], "subcatchment labels");
});

await step("a hidden layer has no labels", async () => {
  await S(() => window.swmmStudio.setState((s) => ({ styles: { ...s.styles, subcatchment: { ...s.styles.subcatchment, visible: false } } })));
  await expectTexts(["100", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90"], "hidden subcatchments");
  await S(() => window.swmmStudio.setState((s) => ({ styles: { ...s.styles, subcatchment: { ...s.styles.subcatchment, visible: true } } })));
});

await step("the choice is saved in the project and shown when the model is opened again", async () => {
  await page.waitForTimeout(2500);
  await open();
  const f = await S(() => window.swmmStudio.getState().labelFields);
  if (JSON.stringify(f.node[0]) !== '["invert_elevation"]' || JSON.stringify(f.link[0]) !== '["name","length"]') {
    fail(`label fields not restored: ${JSON.stringify(f)}`);
  }
  await S(() => window.swmmStudio.setState((s) => ({ fitExtent: s.fitExtent + 1 })));
  return expectTexts(["100", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90", "S1\n60", "S2\n35"], "reopened");
});

await step("an edit updates the values shown; undo brings them back", async () => {
  await S(() => window.swmmStudio.tryEdit({ op: "set_field", section: "JUNCTIONS", key: ["J1"], field: 1, value: "101.25" }));
  await expectTexts(["101.25", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90", "S1\n60", "S2\n35"], "after the edit");
  await S(() => window.swmmStudio.undo());
  return expectTexts(["100", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90", "S1\n60", "S2\n35"], "after undo");
});

await step("folded again: the tables go, the labels stay", async () => {
  await page.locator(".label-choice-toggle").click();
  await page.locator(".label-table").first().waitFor({ state: "detached", timeout: 3000 });
  return expectTexts(["100", "99.2", "98.5", "C1\n120", "C2\n150", "C3\n90", "S1\n60", "S2\n35"], "folded");
});

// Back to the defaults, saved, so the copy can be tested once more.
await S(() => {
  const st = window.swmmStudio;
  st.setState({
    labels: false,
    labelFields: { node: [["name"], ["name"], ["name"], ["name"]], link: [["name"], ["name"], ["name"], ["name"], ["name"]], subcatchment: [[]] },
  });
});
await page.waitForTimeout(1500);

if (errors.length) fail(`page errors: ${errors.join(" | ")}`);
console.log("all label checks passed");
await browser.close();
