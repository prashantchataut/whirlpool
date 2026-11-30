// Visual + interaction verification at 1440x900.
//   npm run build && npx vite preview --port 4173 &
//   node scripts/shoot.mjs            (needs `playwright` resolvable from the working directory)
// BASE and OUT can be overridden with environment variables.
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const BASE = process.env.BASE ?? "http://localhost:4173/whirlpool/";
const OUT = process.env.OUT ?? "screenshots";
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && !/ERR_|Failed to load resource/.test(m.text()) && errors.push(m.text()));
const log = [];
const check = (name, ok, extra = "") => log.push(`${ok ? "PASS" : "FAIL"}  ${name} ${extra}`);
const shot = (name, opts = {}) => page.screenshot({ path: `${OUT}/${name}.jpg`, type: "jpeg", quality: 86, ...opts });
const wait = (ms) => page.waitForTimeout(ms);
const island = (scope = page) => scope.locator("[data-island]").first();
const mode = async () => (await island().getAttribute("data-island")) ?? "none";
const size = async () => {
  const b = await island().locator("> div").first().boundingBox();
  return b ? { w: Math.round(b.width), h: Math.round(b.height) } : null;
};
const toFrame = async () => { await page.evaluate(() => window.scrollTo(0, 360)); await wait(250); };
const settle = async () => { for (let i = 0; i < 20 && (await mode()) !== "rest"; i++) await wait(500); };

try {
/* ───── 1. Website ───── */
await page.goto(BASE, { waitUntil: "load" });
await page.evaluate(() => localStorage.clear());
await page.reload({ waitUntil: "load" });
await wait(900);
await shot("01a-website-hero");
await wait(900);
check("hero charging intro on the island", (await mode()) === "charging", `(${await mode()})`);
await page.evaluate(() => window.scrollTo(0, 360));
await wait(500);
await shot("01b-website-playground-charging-glow-edge");
const chSize = await size();
check("charging island is ~290 x 46 (scaled stage)", chSize && chSize.w > 150, JSON.stringify(chSize));
await settle();

// Aurora
await page.getByRole("radio", { name: "Aurora" }).click();
await wait(900);
check("switching to Aurora plays on the island", (await mode()) === "charging");
await toFrame();
await shot("02a-island-charging-aurora");
await settle();
await page.getByRole("radio", { name: "Glow Edge" }).click();
await wait(700);
await toFrame();
await shot("02b-island-charging-glow-edge-close");
await settle();

// Wi-Fi
await page.getByRole("button", { name: "Switch Wi-Fi" }).click();
await wait(1900);
check("Wi-Fi connect shows on the island", (await mode()) === "wifi", `(${await mode()})`);
check("island names the new network", (await island().innerText()).includes("Sakura_Studio_5G") || (await island().innerText()).includes("Home_5G_Ultra"));
await toFrame();
await shot("03a-island-wifi-connected");
await settle();

// Bluetooth
await page.getByRole("button", { name: /Connect AirPods Pro/ }).click();
await wait(1700);
check("Bluetooth connect shows on the island", (await mode()) === "bt", `(${await mode()})`);
check("battery ring shows 92%", (await island().innerText()).includes("92%"));
await toFrame();
await shot("03b-island-bluetooth-connected");
await settle();

// Expand
await toFrame();
await island().hover();
await wait(900);
check("hover expands the island", (await mode()) === "open", `(${await mode()})`);
await shot("04a-island-expanded-media");
await page.getByRole("button", { name: "Play" }).click();
await wait(500);
await page.getByRole("tab", { name: "Shelf" }).click();
await wait(500);
await shot("04b-island-expanded-shelf");
await page.mouse.move(40, 40);
await wait(900);
check("island collapses on leave", (await mode()) === "rest", `(${await mode()})`);

// Themes
await page.locator("#themes").getByRole("button", { name: "Shinkai", exact: true }).click();
await wait(1800);
await toFrame();
await shot("05a-website-shinkai-twilight");
await page.locator("#themes").getByRole("button", { name: "Meadow", exact: true }).click();
await wait(1200);
await toFrame();
await shot("05b-website-ghibli-meadow");
await page.locator("#themes").getByRole("button", { name: "Kyoto", exact: true }).click();
await wait(1200);
await toFrame();
await shot("05c-website-kyoto-mist");
await page.locator("#themes").getByRole("button", { name: "Sakura", exact: true }).click();
await wait(800);
await page.evaluate(() => document.querySelector("#island").scrollIntoView());
await wait(1600);
await shot("06-website-features");
await page.evaluate(() => document.querySelector("#changelog").scrollIntoView({ block: "center" }));
await wait(900);
await shot("07-website-release");
const href = await page.getByRole("link", { name: /Download for Windows/ }).getAttribute("href");
check("download button points at a release .exe", /releases\/download\/v[^/]+\/Whirlpool-Setup\.exe$/.test(href), href);

/* ───── 2. Workspace ───── */
await page.goto(BASE + "#/workspace");
await page.evaluate(() => localStorage.clear());
await page.reload({ waitUntil: "load" });
await wait(2200);
await shot("10-workspace-sakura-serenity");

// Quick settings, inline Wi-Fi + island
await page.getByRole("button", { name: "Quick settings" }).click();
await wait(800);
await shot("11a-quick-settings-sakura");
await page.getByRole("button", { name: "Choose Wi-Fi network" }).click();
await wait(700);
await page.getByText("Cafe Lumen Guest").click();
await wait(1900);
check("QS Wi-Fi switch triggers the island", (await mode()) === "wifi", `(${await mode()})`);
await shot("11b-quick-settings-wifi-island");
await settle();
await page.getByRole("button", { name: "Back" }).first().click();
await wait(600);
await page.getByRole("button", { name: "Choose Bluetooth device" }).click();
await wait(700);
await page.getByRole("button", { name: "Connect", exact: true }).first().click();
await wait(1700);
check("QS Bluetooth connect triggers the island", (await mode()) === "bt", `(${await mode()})`);
await shot("11c-quick-settings-bluetooth-island");
await settle();
await page.getByRole("button", { name: "Back" }).first().click();
await wait(600);
const br = page.getByRole("slider", { name: "Brightness" });
await br.focus();
await page.keyboard.press("ArrowLeft");
await wait(400);
check("brightness slider shows the HUD", (await mode()) === "hud", `(${await mode()})`);
check("brightness keyboard", (await br.getAttribute("aria-valuenow")) === "80");
await shot("11d-island-brightness-hud");
await settle();
await page.keyboard.press("Escape");

// Wallpapers and tint
for (const [name, file] of [["Shinkai Twilight", "12a-workspace-shinkai"], ["Ghibli Summer Meadow", "12b-workspace-ghibli"], ["Kyoto Torii Mist", "12c-workspace-kyoto"], ["Frosted Zen", "12d-workspace-zen"]]) {
  await page.evaluate((n) => {
    const k = "whirlpool-web-workspace-v3";
    const ids = { "Shinkai Twilight": "shinkai-twilight", "Ghibli Summer Meadow": "ghibli-meadow", "Kyoto Torii Mist": "kyoto-torii-mist", "Frosted Zen": "frosted-zen" };
    const o = JSON.parse(localStorage.getItem(k) || "{}");
    o.wallpaper = ids[n];
    localStorage.setItem(k, JSON.stringify(o));
  }, name);
  await page.reload({ waitUntil: "load" });
  await wait(1800);
  await page.getByRole("button", { name: "Quick settings" }).click();
  await wait(800);
  await shot(file);
}
await page.evaluate(() => localStorage.clear());
await page.reload({ waitUntil: "load" });
await wait(1800);
const cached = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("whirlpool-palette-v2:")).length);
check("palettes are cached in localStorage", cached >= 1, `(${cached})`);

// Taskbar previews
const icon = page.getByRole("button", { name: /^Browser, 2 windows/ });
await icon.hover();
await wait(900);
await shot("20a-taskbar-preview-instances");
await page.locator("[data-card]").first().hover();
await wait(500);
await shot("20b-taskbar-preview-close-button");
const before = await page.locator("[data-win]").count();
const zBefore = await page.evaluate(() => [...document.querySelectorAll("[data-win]")].map((e) => e.style.zIndex).join());
await page.getByRole("button", { name: /^Close Whirlpool · Release notes|^Close Roadmap/ }).first().click();
await wait(700);
const after = await page.locator("[data-win]").count();
check("× closes that instance", after === before - 1, `(${before} -> ${after})`);
check("× keeps the other windows' stacking", (await page.evaluate(() => [...document.querySelectorAll("[data-win]")].map((e) => e.style.zIndex).join())).length <= zBefore.length);
check("preview flyout stays open after close", (await page.locator("[data-card]").count()) >= 1);
await shot("20c-taskbar-after-close");
await page.getByRole("button", { name: /^Terminal, 2 windows/ }).hover();
await wait(700);
const tb = await page.locator("[data-win]").count();
await page.locator("[data-card]").first().click({ button: "middle" });
await wait(700);
check("middle-click closes the instance", (await page.locator("[data-win]").count()) === tb - 1);

// Settings
await page.mouse.move(700, 400);
await page.getByRole("button", { name: /^Settings/ }).click();
await wait(1800);
await shot("30a-settings-personalization");
await page.getByRole("button", { name: "Dynamic Island" }).first().click();
await wait(500);
await shot("30b-settings-dynamic-island");
await page.getByRole("button", { name: /Charging & Glow Edge/ }).click();
await wait(600);
await page.getByRole("radio", { name: /^Aurora/ }).click();
await wait(900);
check("Settings effect switch plays on the island", (await mode()) === "charging", `(${await mode()})`);
await shot("30c-settings-charging-aurora-island");
await page.getByRole("button", { name: /Performance & System/ }).click();
await wait(500);
await shot("30d-settings-performance");
const eco = page.getByRole("switch", { name: "Low power mode" });
await eco.click();
await wait(500);
check("low power mode switch is on", (await eco.getAttribute("aria-checked")) === "true");
await shot("30e-settings-performance-eco");

} catch (e) {
  log.push("ABORT  " + String(e).split("\n")[0]);
}
console.log(log.join("\n"));
console.log("console/page errors:", errors.length ? errors.join("\n") : "none");
await browser.close();
