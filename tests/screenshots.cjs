// Capture the production UI with the same local fixtures as headless.cjs.
const {chromium}=require("playwright-core");
const {pathToFileURL}=require("node:url");
const {resolve}=require("node:path");
require("./ui.cjs");

async function capture(){
  const chrome=await chromium.launch({channel:"chrome",chromiumSandbox:true});
  try {
    const page=await chrome.newPage();
    const errors=[];
    page.on("pageerror",e=>errors.push(e));
    const url=pathToFileURL(resolve("target/fastzip-check.html")).href;
    for(const [width,height] of [[760,558],[1040,700]]){
      await page.setViewportSize({width,height});
      for(const [name,mode,ready] of [
        ["home","empty",".localRow"],
        ["list","list",".member"],
        ["preview","image","#previewArea img"],
        ["text","text","#previewArea pre"],
        ["extract","output","#outputDialog[open]"],
        ["compress","compress","#outputDialog[open]"],
        ["working","working","#working"],["done","done","#done"]
      ]){
        await page.goto("about:blank");
        await page.goto(url+"#"+mode);
        await page.locator(ready).first().waitFor({timeout:5000});
        await page.evaluate(async()=>{
          await document.fonts.ready;
          await Promise.all([...document.images].map(img=>img.decode()));
          if(document.documentElement.scrollWidth>innerWidth||document.documentElement.scrollHeight>innerHeight)
            throw Error("Window overflow");
          for(const el of document.querySelectorAll("header,.toolbar,dialog[open],.buttons")){
            if(el.clientWidth&&el.scrollWidth>el.clientWidth+1)throw Error("Overflow: "+el.outerHTML.slice(0,80));
          }
        });
        if(errors.length)throw errors[0];
        const dir=width===760||["compress","working","done"].includes(name)?"target":"docs/screenshots";
        if(name==="home"){
          const bounds=await page.locator("#localRows").boundingBox();
          await page.mouse.move(bounds.x+bounds.width-60,bounds.y+102);
          await page.mouse.down();
          await page.mouse.move(bounds.x+105,bounds.y+246,{steps:8});
        }
        await page.screenshot({path:dir+"/"+name+".png"});
        if(name==="home")await page.mouse.up();
        if(name==="home"){
          await page.locator(".localRow").filter({hasText:"配布資料.zip"}).click({button:"right"});
          await page.locator("#archiveMenu>button").hover();
          await page.locator("#chooseExtract").hover({timeout:3000});
          await page.screenshot({path:"target/menu.png"});
          await page.locator("#chooseExtract").click();
          await page.locator("#outputDialog[open]").waitFor({timeout:3000});
          await page.locator("#dismissOutput").click();
          await page.locator("#archiveBack").click();
          await page.locator("#localRows").press("Escape");
        }
        if(name==="home"||name==="compress"){
          await page.evaluate(()=>applyTheme("dark"));
          if(name==="compress"){
            await page.locator("#finishOptions summary").click();
            await page.locator("#autoOpen").click();
          }
          else {
            await page.locator("#localRows").focus();
            await page.keyboard.press("ArrowDown");
          }
          await page.screenshot({path:"target/"+name+"-dark-"+width+".png"});
        }
      }
    }
  }finally{await chrome.close();}
}
capture().catch(e=>{console.error(e);process.exitCode=1;});
