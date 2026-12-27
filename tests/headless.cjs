// Use the installed browser and a temporary profile for the offline UI test.
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("node:url");
const { resolve } = require("node:path");
require("./ui.cjs");

async function check() {
  const browser = await chromium.launch({ channel: "chrome", chromiumSandbox: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    const errors = [];
    page.on("pageerror", error => errors.push(error));
    await page.goto(pathToFileURL(resolve("target/fastzip-check.html")).href);
    const report = await page.locator("#audit").textContent({ timeout: 30000 });
    if (!report.startsWith("PASS ")) throw new Error(report);
    if (errors.length) throw errors[0];
    console.log(report);
  } finally {
    await browser.close();
  }
}
check().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
