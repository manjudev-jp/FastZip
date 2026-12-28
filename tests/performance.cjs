// Run from the repository root. Only synthetic data reaches the production UI.
const {chromium}=require("playwright-core");
const {pathToFileURL}=require("node:url");
const {resolve}=require("node:path");
require("./ui.cjs");
(async()=>{
  const browser=await chromium.launch({channel:"chrome",chromiumSandbox:true});
  try{
    for(const mode of ["empty","list"]){
      const page=await browser.newPage();
      const cdp=await page.context().newCDPSession(page);
      await page.goto(pathToFileURL(resolve("target/fastzip-check.html")).href+"#"+mode);
      await page.waitForSelector(mode==="empty"?".localRow":".member");
      await page.evaluate(async mode=>{
        const files=Array.from({length:100000},(_,i)=>({
          path:"Report-資料-"+String(i).padStart(6,"0")+".txt",directory:false,size:123,modified:0
        }));
        if(mode==="empty"){
          window.largeFolder=files.map(({path,directory,size,modified})=>({name:path,directory,size,modified}));
          await explorer.visit("C:/Test");
          window.largeFolder=null;
        }else{
          window.largeArchive=files;
          await browser.show("C:/Test/large.zip");
          window.largeArchive=null;
          $("find").click();
        }
      },mode);
      const result=await page.evaluate(mode=>{
        const input=$(mode==="empty"?"localSearch":"search");
        const durations=[];
        for(let i=0;i<8;i++){
          for(const term of ["r","re","rep","report-資料-0","report-資料-01","report-資料-012","report-資料-0123",""]){
            const start=performance.now();
            input.value=term;
            input.dispatchEvent(new Event("input"));
            void document.body.offsetHeight;
            if(i)durations.push(performance.now()-start);
            if(term.endsWith("0123")&&!document.querySelector('[role=option][aria-setsize="100"]'))throw Error("Wrong count");
          }
        }
        durations.sort((a,b)=>a-b);
        return {median:durations[28],p95:durations[53]};
      },mode);
      await cdp.send("HeapProfiler.collectGarbage");
      const memory=await cdp.send("Runtime.getHeapUsage");
      console.log(mode,result, "retained JS MiB",memory.usedSize/1048576);
      await page.close();
    }
  }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
