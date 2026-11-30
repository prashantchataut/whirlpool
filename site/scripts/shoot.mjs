// Visual + interaction verification. Run after `npm run build`:  node scripts/shoot.mjs
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";

mkdirSync("screenshots", { recursive: true });
const url = "file://" + resolve("dist/index.html");
const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && !/fonts\.g|ERR_|Failed to load resource/.test(m.text()) && errors.push(m.text()));
const log = [];
const check = (name, ok, extra = "") => { log.push(`${ok ? "PASS" : "FAIL"}  ${name} ${extra}`); };

// 1. Showcase
await page.goto(url, { waitUntil: "domcontentloaded" });
await page.waitForTimeout(2500);
await page.screenshot({ path: "screenshots/01-showcase-hero.png" });
await page.evaluate(() => document.querySelector("#features").scrollIntoView());
await page.waitForTimeout(1800);
await page.screenshot({ path: "screenshots/01b-showcase-bento.png" });
await page.evaluate(() => document.querySelector("#vault").scrollIntoView({ block: "center" }));
await page.waitForTimeout(1500);
await page.screenshot({ path: "screenshots/01c-showcase-vault.png" });
await page.evaluate(() => document.querySelector("#captures").scrollIntoView());
await page.waitForTimeout(1200);
await page.screenshot({ path: "screenshots/01d-showcase-captures.png" });
// Hero switcher
await page.evaluate(() => window.scrollTo(0, 0));
await page.getByRole("tab", { name: "Spider-Verse" }).click();
await page.waitForTimeout(1500);
await page.screenshot({ path: "screenshots/01e-showcase-spiderverse.png" });
await page.getByRole("tab", { name: "Whirlpool Settings" }).click();
await page.waitForTimeout(1500);
await page.screenshot({ path: "screenshots/01f-showcase-settings-tab.png" });

// 2. Workspace
await page.goto(url + "#/workspace");
await page.reload({ waitUntil: "domcontentloaded" });
await page.evaluate(() => localStorage.clear());
await page.reload({ waitUntil: "domcontentloaded" });
await page.waitForTimeout(2200);
await page.screenshot({ path: "screenshots/02-desktop-gotham-live.png" });
for (const [id, file] of [["live-verse", "02b-desktop-verse-live"], ["live-aurora", "02c-desktop-aurora-live"], ["noir-crimson", "02d-desktop-crimson"]]) {
  await page.evaluate((id) => { const k = "whirlpool-web-workspace-v2"; const o = JSON.parse(localStorage.getItem(k) || "{}"); o.wallpaper = id; localStorage.setItem(k, JSON.stringify(o)); }, id);
  await page.reload({ waitUntil: "domcontentloaded" });
  await page.waitForTimeout(2200);
  await page.screenshot({ path: `screenshots/${file}.png` });
}
await page.evaluate(() => localStorage.clear());
await page.reload({ waitUntil: "domcontentloaded" });
await page.waitForTimeout(1500);

// 3. Quick settings
await page.getByRole("button", { name: "Quick settings" }).click();
await page.waitForTimeout(900);
await page.screenshot({ path: "screenshots/03a-quick-settings-main.png" });
await page.getByRole("button", { name: "Choose Wi-Fi network" }).click();
await page.waitForTimeout(900);
await page.screenshot({ path: "screenshots/03b-quick-settings-wifi.png" });
await page.getByText("Cafe Lumen Guest").click(); // open network: connects directly
await page.waitForTimeout(600);
await page.screenshot({ path: "screenshots/03b2-wifi-connecting.png" });
await page.waitForTimeout(1500);
check("wifi inline connect to open network", (await page.getByText("Cafe Lumen Guest").first().isVisible()) && (await page.locator("text=Connected, secured").count()) === 1);
await page.getByText("NEPAL-FIBER-2G").click();
await page.waitForTimeout(500);
await page.screenshot({ path: "screenshots/03b3-wifi-password.png" });
await page.getByRole("button", { name: "Back" }).first().click();
await page.waitForTimeout(800);
const wifiSub = await page.locator("[data-qs] >> text=Cafe Lumen Guest").count();
check("wifi tile sub-label reflects new connection", wifiSub > 0);
await page.getByRole("button", { name: "Choose Bluetooth device" }).click();
await page.waitForTimeout(900);
await page.screenshot({ path: "screenshots/03c-quick-settings-bluetooth.png" });
await page.getByRole("button", { name: "Connect", exact: true }).first().click();
await page.waitForTimeout(1600);
await page.screenshot({ path: "screenshots/03d-bluetooth-connected.png" });
await page.getByRole("button", { name: "Back" }).first().click();
await page.waitForTimeout(700);
// slider
const br = page.getByRole("slider", { name: "Brightness" });
await br.focus();
await page.keyboard.press("ArrowLeft");
check("slider keyboard", (await br.getAttribute("aria-valuenow")) === "80");
await page.screenshot({ path: "screenshots/03e-sliders.png", clip: { x: 1060, y: 400, width: 380, height: 440 } });
await page.keyboard.press("Escape");
await page.mouse.click(400, 300);
await page.waitForTimeout(500);

// 4. Taskbar previews
const icon = page.getByRole("button", { name: /^Browser, 2 windows/ });
await icon.hover();
await page.waitForTimeout(900);
await page.screenshot({ path: "screenshots/04a-taskbar-preview.png" });
const card = page.locator("[data-card]").first();
await card.hover();
await page.waitForTimeout(500);
await page.screenshot({ path: "screenshots/04b-preview-close-hover.png" });
const focusBefore = await page.evaluate(() => document.querySelector("[data-win]") && [...document.querySelectorAll("[data-win]")].map((e) => e.style.zIndex).join());
const before = await page.locator("[data-win]").count();
await page.getByRole("button", { name: /^Close Whirlpool · Release notes|^Close Roadmap/ }).first().click();
await page.waitForTimeout(700);
const after = await page.locator("[data-win]").count();
check("× closes that instance", after === before - 1, `(${before} -> ${after})`);
const focusAfter = await page.evaluate(() => [...document.querySelectorAll("[data-win]")].map((e) => e.style.zIndex).join());
check("× does not raise/focus any window", !focusAfter.includes("9000"));
check("flyout stays open after close", (await page.locator("[data-card]").count()) >= 1);
await page.screenshot({ path: "screenshots/04c-after-close.png" });
// middle click on a terminal card
await page.getByRole("button", { name: /^Terminal, 2 windows/ }).hover();
await page.waitForTimeout(700);
const tb = await page.locator("[data-win]").count();
await page.locator("[data-card]").first().click({ button: "middle" });
await page.waitForTimeout(700);
check("middle-click closes instance", (await page.locator("[data-win]").count()) === tb - 1);

// 5. Settings
await page.mouse.move(700, 400);
await page.getByRole("button", { name: /^Settings/ }).click();
await page.waitForTimeout(1800);
await page.screenshot({ path: "screenshots/05a-settings-personalization.png" });
await page.getByRole("button", { name: "Network & Wi-Fi" }).click().catch(() => {});
await page.getByRole("button", { name: /Network & Wi-Fi/ }).first().click();
await page.waitForTimeout(600);
await page.screenshot({ path: "screenshots/05b-settings-network.png" });
await page.getByRole("button", { name: /Multitasking/ }).click();
await page.waitForTimeout(500);
await page.screenshot({ path: "screenshots/05c-settings-multitasking.png" });
await page.getByRole("button", { name: /Battery & Charging/ }).click();
await page.waitForTimeout(800);
await page.screenshot({ path: "screenshots/05d-settings-battery.png" });
await page.getByRole("button", { name: /Display & Sound/ }).click();
await page.waitForTimeout(500);
await page.screenshot({ path: "screenshots/05e-settings-display.png" });

console.log(log.join("\n"));
console.log("console/page errors:", errors.length ? errors.join("\n") : "none");
await browser.close();
