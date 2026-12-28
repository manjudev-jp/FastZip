// Use the installed browser and a temporary profile for the offline UI test.
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("node:url");
const { resolve } = require("node:path");
require("./ui.cjs");

async function checkSelection(page) {
  const assert = require("node:assert/strict");
  const url = pathToFileURL(resolve("target/fastzip-check.html")).href;
  for (const [mode, id] of [["empty","localRows"], ["list","archiveRows"]]) {
    await page.goto("about:blank");
    await page.goto(url+"#"+mode);
    const rows = page.locator("#"+id);
    await rows.locator('[role="option"]').first().waitFor();
    const selected = rows.locator('[aria-selected="true"]');
    const bounds = await rows.boundingBox();
    const x = bounds.x + bounds.width - 38;
    const y = i => bounds.y + 22 + 44*i;
    async function drag(a,b,cancel=false) {
      await page.mouse.move(x,y(a));
      await page.mouse.down();
      await page.mouse.move(x-180,y(b),{steps:5});
      assert.equal(await page.locator(".selectionBox:visible").count(),1);
      if(cancel){
        await page.keyboard.press("Control+Enter");
        assert.equal(await page.locator("dialog[open]").count(),0);
        await page.keyboard.press("Escape");
      }
      await page.mouse.up();
    }
    assert.equal(await page.locator("#empty input[type=checkbox]").count(),0);
    await drag(1,3);
    assert.equal(await selected.count(),3);
    await drag(4,0,true);
    assert.equal(await selected.count(),3);
    await page.keyboard.down("Control");
    await drag(3,2);
    await page.keyboard.up("Control");
    assert.equal(await selected.count(),1);
    await drag(4,2);
    assert.equal(await selected.count(),3);
    await page.keyboard.press("Escape");
    assert.equal(await selected.count(),0);
    if(mode==="list"){
      await rows.getByTitle("はじめに.txt",{exact:true}).click();
      await rows.getByTitle("写真",{exact:true}).dblclick();
      await rows.getByTitle("海.jpg",{exact:true}).waitFor();
      assert.deepEqual(await page.evaluate(()=>browser.selected()),["はじめに.txt"]);
    }else{
      await page.locator("#shortcuts button").nth(1).click();
      await rows.getByTitle("item0.txt",{exact:true}).waitFor();
      await page.mouse.move(x,y(1));await page.mouse.down();
      await page.mouse.move(x-120,bounds.y+bounds.height+35);
      await page.waitForFunction(()=>document.getElementById("localRows").scrollTop>500);
      await page.mouse.up();
      assert.ok(await page.evaluate(()=>explorer.selection().length)>15);
    }
  }
  await page.goto("about:blank");
  await page.goto(url+"#direct");
  await page.locator(".member").first().waitFor();
  assert.equal(await page.evaluate(()=>window.folderReads||0),0);
  await page.locator("#archiveBack").click();
  await page.locator(".localRow").first().waitFor();
  assert.equal(await page.evaluate(()=>window.folderReads),1);
  console.log("PASS direct launch without background folder reads");
  console.log("PASS pointer selection, Ctrl, reverse, Escape, scroll, folder navigation");
}

async function check() {
  const browser = await chromium.launch({ channel: "chrome", chromiumSandbox: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
    const errors = [];
    page.on("pageerror", error => errors.push(error));
    await page.goto(pathToFileURL(resolve("target/fastzip-check.html")).href);
    const report = await page.locator("#audit").textContent({ timeout: 30000 });
    if (!report.startsWith("PASS ")) throw new Error(report);
    await checkSelection(page);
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
