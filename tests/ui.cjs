// node tests/ui.cjs, then open target/fastzip-check.html in Edge.
// These tests use the production frontend and synthetic Tauri responses.
const fs=require("node:fs");
const html=fs.readFileSync("ui/index.html","utf8")
  .replace("<head>",'<head><base href="../ui/">')
  .replace('<html lang="ja">','<html lang="ja" data-motion="off">');
const setup='<script>const sample="'+fs.readFileSync("ui/brand.png","base64")+'";</script>';
function mock(){
  const list=["写真/海.jpg","資料/4月.pdf","見積書.xlsx","はじめに.txt","ロゴ.png","2026年度_新製品リリースのお知らせ_配布資料.pdf","設定.json"];
  window.effects=[];window.jobs=[];window.pick=[];
  window.__TAURI__={
    event:{listen:async()=>{}},
    webview:{getCurrentWebview:()=>({onDragDropEvent:async f=>window.drop=f})},
    core:{invoke:async(name,args)=>{
      if(name==="launch") return location.hash==="#direct"?["open",["C:/Test/one.zip"]]:["auto",[]];
      if(name==="choose")return window.pick;
      if(name==="places")return ["downloads","desktop","documents","pictures","home"].map(k=>[k,"C:/Users/Test/"+k]);
      if(name==="folder"){
        window.folderReads=(window.folderReads||0)+1;
        if(window.largeFolder)return {path:args.path,items:window.largeFolder,skipped:0};
        const files=args.path.endsWith("desktop")?Array.from({length:500},(_,i)=>"item"+i+".txt"):["プロジェクト資料","写真","配布資料.zip","デザイン素材.7z","会議メモ.txt","売上レポート.xlsx","旅行の記録.jpg","請求書.pdf","バックアップ.tar.gz","ロゴ.png","契約書.docx","仕様書.pdf"];
        return {path:args.path,parent:"C:/Users/Test",skipped:0,items:files.map((n,i)=>({
          name:n,directory:i<2,size:(i+1)*231374,modified:1797540000-i*162540
        }))};
      }
      if(name==="browse"){
        if(window.largeArchive)return window.largeArchive;
        if(args.path.endsWith("bad.zip"))throw "破損しています";
        return (args.path.endsWith("many.zip")?Array.from({length:500},(_,i)=>"image"+i+".jpg"):list)
          .map((path,i)=>({path,size:path.endsWith(".png")?atob(sample).length:34567*(i+1),directory:false}));
      }
      if(name==="inspect"&&args.paths[0]==="missing")throw "見つかりません";
      if(name==="inspect")return args.paths.map(path=>({path,directory:false,size:124567}));
      if(name==="preview"){
        if((args.member||args.path).endsWith(".png"))return Uint8Array.from(atob(sample),c=>c.charCodeAt(0)).buffer;
        return new TextEncoder().encode("配布資料について\n\nこのフォルダーには、製品の写真、ロゴ、説明資料が含まれています。\n\n■ 写真\n印刷用の画像は「写真」にあります。\n\n■ ロゴ\n背景が透明な PNG 形式です。\n\n更新日　2026年12月26日").buffer;
      }
      if(name==="open_folder"||name==="close_after_success")effects.push(name);
      if(name==="process"){if(window.failure)throw window.failure;jobs.push(args);return {path:"C:/Test/out",items:1,bytes:1024,packed:512};}
    }}
  };
}
async function run(){
  const tick=(n=20)=>new Promise(r=>setTimeout(r,n));
  const send=async(...paths)=>{drop({payload:{type:"drop",paths}});await tick();};
  const key=(el,key,extra={})=>el.dispatchEvent(new KeyboardEvent("keydown",{key,bubbles:true,cancelable:true,...extra}));
  const row=name=>[...document.querySelectorAll(".member")].find(n=>n.title===name);
  const filter=term=>{$("search").value=term;$("search").dispatchEvent(new Event("input"));};
  const steps=[];
  const ok=(value,title)=>{if(!value)throw new Error(title);steps.push(title);};
  try{
    await tick();
    const mode=location.hash.slice(1);
    await applyTheme(mode==="text"?"dark":"light");
    if(mode==="empty"||mode==="direct")return;
    if(["compress","working","done"].includes(mode)){
      await send("C:/Users/Test/Documents/企画書.pdf","C:/Users/Test/Documents/見積書.xlsx");
      $("packStart").click();
      if(mode==="compress")return;
      if(mode==="working"){
        $("dismissOutput").click();render("working");
        $("state").textContent="圧縮しています";
        progress({name:"企画書.pdf",items:2,bytes:754032,total:1600234});
      }else $("applyOutput").click();
      return;
    }
    if(!mode){
      const local=name=>[...document.querySelectorAll(".localRow")].find(el=>el.title===name);
      $("shortcuts").children[1].click();await tick();
      key($("localRows"),"End");ok(local("item499.txt")?.getAttribute("aria-selected")==="true"&&$("localRows").clientHeight<innerHeight,"virtual folder end");
      document.querySelector('[data-sort="name"]').click();ok(local("item499.txt")?.getAttribute("aria-selected")==="true","keep sorted selection");
      document.querySelector('[data-sort="name"]').click();key($("localRows"),"Home");ok(local("item0.txt")?.getAttribute("aria-selected")==="true","virtual folder home");
      $("back").click();await tick();
      ok(local("写真")&&local("配布資料.zip"),"local files");
      $("previewToggle").click();local("会議メモ.txt").click();await tick(180);
      ok(!$("viewer").hidden&&$("previewArea").querySelector("pre"),"local preview");
      $("previewToggle").click();$("addMenuButton").click();$("addSelected").click();await tick();
      ok($("localRows").clientHeight>0&&$("selection").clientHeight>0&&pack.items.length===1,"shared compression tray");
      $("clear").click();
      local("写真").dispatchEvent(new MouseEvent("dblclick"));await tick();
      ok($("crumbs").lastChild.textContent==="写真","folder navigation");
      $("back").click();await tick();
      ok($("back").disabled,"back");
      $("localSearch").value=".ZIP";$("localSearch").dispatchEvent(new Event("input"));
      ok(document.querySelectorAll(".localRow").length===1,"filter local files");
      for(const [query,count] of [[".zipx",0],[".Zi",1],[".txt",1],[".ZIP",1]]){
        $("localSearch").value=query;$("localSearch").dispatchEvent(new Event("input"));
        ok(document.querySelectorAll(".localRow").length===count,"refine "+query);
      }
      local("配布資料.zip").click();$("unpack").click();await tick();
      ok(screen==="browser"&&$("outputDialog").open&&$("scope").value==="all","direct extraction");
      $("dismissOutput").click();ok($("places").clientWidth&&$("archiveAddress").clientWidth,"shared navigation");$("archiveBack").click();
      ok(!$("localFiles").hidden&&$("localSearch").value===".ZIP","preserve local filter");
      $("refresh").click();await tick();
      local("写真").click();local("会議メモ.txt").dispatchEvent(new MouseEvent("click",{ctrlKey:true}));$("pack").click();
      ok(current.items.length===2&&$("outputDialog").open,"direct compression");
      $("dismissOutput").click();$("clear").click();
      window.pick=["C:/a/sample.txt"];
      $("files").click();await tick();
      ok(pack.items.length===1&&screen==="selection","file picker");
      local("会議メモ.txt").click();$("pack").click();
      ok(current.direct&&current.items[0].name==="会議メモ.txt","toolbar uses current selection");
      $("dismissOutput").click();ok(pack.items[0].path.endsWith("sample.txt"),"tray restored");
      $("home").click();await tick();
      local("写真").click();$("pack").click();
      ok(current.items.length===1&&current.items[0].directory&&pack.items[0].path.endsWith("sample.txt"),"new selection excludes old list");
      $("dismissOutput").click();$("clear").click();window.pick=[];
      window.pick=["C:/a/data.zip"];$("files").click();await tick();
      ok(screen==="selection"&&pack.items[0].path.endsWith("data.zip"),"explicit zip addition");
      $("clear").click();window.pick=[];
      await add(Array.from({length:205},(_,i)=>"C:/a/file"+i+".txt"));
      ok($("list").children.length===100,"bounded tray");
      $("nextTray").click();$("nextTray").click();$("list").querySelector(".icon").click();
      ok($("list").children.length===4&&pack.items[200].path.endsWith("201.txt"),"remove from last page");
      $("clear").click();
      $("history").click();ok($("dialog").open,"header history");$("close").click();
    }
    await send("C:/Users/Test/Downloads/配布資料.zip");
    ok($("viewer").hidden&&$("searchBox").hidden&&!$("outputDialog").open,"list first");
    if(mode==="list")return;
    if(!mode){
      window.pick=["missing"];await choose("file");window.pick=[];
      ok($("dialog").open&&current===unpack&&screen==="browser","failed addition preserves extraction");$("close").click();
      $("sortSize").click();$("sortSize").click();
      ok($("sortSize").dataset.order==="降順"&&!$("sortName").dataset.order,"sort state");
      $("sortName").click();
    }
    row(mode==="text"?"はじめに.txt":"ロゴ.png").click();
    if(mode==="output"){$("unpack").click();return;}
    $("previewToggle").click();
    ok(!$("viewer").hidden&&$("stage").offsetWidth>$("viewer").offsetWidth,"wide list");
    if(!mode){
      const width=$("stage").offsetWidth;
      key($("splitter"),"ArrowLeft");
      ok($("stage").offsetWidth<width,"adjust split");
      key($("splitter"),"Home");
    }
    const area=$("previewArea");
    if(!area.querySelector("img,pre"))await new Promise(resolve=>{
      const observer=new MutationObserver(()=>{
        if(area.querySelector("img,pre")){observer.disconnect();resolve();}
      });
      observer.observe(area,{childList:true});
    });
    if(mode)return;
    ok($("previewArea").querySelector("img")?.naturalWidth>0,"image");
    $("enlarge").click();$("larger").click();ok($("largePreview").open&&$("scale").textContent==="125%","zoom");
    $("closePreview").click();await tick();
    key(document.body,"f",{ctrlKey:true});ok(!$("searchBox").hidden,"search shortcut");
    filter("no-result");ok(browser.selected()?.[0]==="ロゴ.png"&&$("itemsLabel").textContent.includes("表示外"),"filter");
    $("unselect").click();key($("search"),"Enter",{ctrlKey:true});await tick();
    ok(!jobs.length&&$("unpack").disabled,"zero results");
    filter(".TXT");
    ok($("matchCount").textContent==="1 件"&&row("はじめに.txt").querySelector("mark").textContent===".txt","search matches");
    key($("search"),"Enter");
    ok(document.activeElement===$("archiveRows")&&!browser.selected()&&row("はじめに.txt").classList.contains("pointed"),"focus without selection");
    key($("archiveRows"),"Escape");ok($("searchBox").hidden&&row("写真"),"cancel filter from results");
    row("はじめに.txt").click();await tick(180);
    ok($("previewArea").querySelector("pre")?.textContent.includes("配布資料"),"utf8");
    row("写真").dispatchEvent(new MouseEvent("dblclick"));ok(browser.selected()?.[0]==="はじめに.txt","navigate");
    $("unpack").click();await tick();
    ok(!jobs.length&&$("outputDialog").open&&$("scope").value==="normal","extract settings first");
    $("dismissOutput").click();ok(!jobs.length&&!$("outputDialog").open,"cancel settings");
    key(document.body,"Enter",{ctrlKey:true});
    $("applyOutput").click();await tick();
    ok(jobs.pop().selected.join()==="はじめに.txt","selective extraction");
    $("returnArchive").click();await tick();
    ok(row("海.jpg")&&!browser.selected(),"restore directory");
    $("unpack").click();ok($("applyOutput").disabled,"no implicit full extraction");$("dismissOutput").click();
    $("up").click();$("unpack").click();window.pick=["D:/old"];await choose("destination");
    ok($("scope").value==="all"&&$("destination").title==="D:/old","all selected");
    $("dismissOutput").click();ok(!unpack.destination,"restore output");
    unpack.destination="D:/old";
    $("closeArchive").click();window.pick=[];await send("C:/a/one.txt");await send("C:/x/test.zip");
    ok(pack.items.length===2&&screen==="selection","zip added");
    window.pick=["C:/x/one.zip"];$("unpack").click();await tick();window.pick=[];await send("C:/b/b.zip","C:/c/c.zip");
    ok($("dialog").open&&pack.items.length===2&&current===unpack,"multiple zip rejected");
    $("close").click();$("pack").click();
    $("list").lastChild.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));
    const root=$("archiveMenu").firstElementChild;
    ok(root.textContent==="FastZip"&&$("archiveMenuActions").hidden,"single menu");
    root.dispatchEvent(new Event("pointerenter"));
    ok(!$("archiveMenuActions").hidden,"hover actions");
    $("extractArchive").click();await tick();
    ok(jobs.pop().job.directory==="C:/x/","context output");
    await send("C:/x/after.txt");
    ok(screen==="selection"&&pack.items.some(f=>f.path.endsWith("after.txt")),"drop after extraction");
    $("clear").click();await send("C:/x/test.txt","D:/a/test.txt");
    ok(!$("conflict").hidden&&$("packStart").disabled,"name collision");
    $("clear").click();await send("C:/x/bad.zip");key(document.body,"Enter",{ctrlKey:true});await tick();
    ok(!jobs.length&&$("unpack").disabled,"failed archive");
    await send("C:/x/many.zip");$("archiveRows").focus();key($("archiveRows"),"End");key($("archiveRows")," ");
    ok(document.activeElement===$("archiveRows")&&browser.selected().length===1,"virtual focus");
    key($("archiveRows"),"a",{ctrlKey:true});ok(browser.selected().length===500,"select all");
    $("unselect").click();key($("archiveRows"),"Enter",{ctrlKey:true,isComposing:true});
    ok(!jobs.length,"ime");
    $("home").click();await send("C:/a/test.txt");$("list").querySelector(".sourceName").click();await tick(200);
    ok($("largePreview").open&&$("previewArea").querySelector("pre"),"source preview");
    const closed=new Promise(resolve=>$("largePreview").addEventListener("close",resolve,{once:true}));
    $("closePreview").click();await closed;
    $("packStart").click();ok($("outputDialog").open&&!$("compression").hidden,"compression options");
    for(const value of [".zip","a:b","CON.txt"]){
      $("name").value=value;$("name").dispatchEvent(new Event("input"));
      key($("name"),"Enter");
      ok($("outputDialog").open&&!$("name").validity.valid,"invalid "+value);
    }
    $("name").value="sample";$("name").dispatchEvent(new Event("input"));
    key($("name"),"Enter",{isComposing:true});ok($("outputDialog").open,"IME confirmation");
    $("formats").children[1].click();$("level").children[2].click();
    $("autoClose").click();$("autoOpen").click();$("remember").click();
    for(const failure of ["cancelled","error"]){
      effects.length=0;window.failure=failure;
      $("applyOutput").click();await tick();
      ok(!effects.length&&screen==="selection","stay open "+failure);
      if($("dialog").open)$("close").click();
      $("packStart").click();
    }
    window.failure=null;
    $("applyOutput").click();await tick();
    ok(effects.join()==="open_folder,close_after_success","close after success");
    ok(draft(pack.key).format==="7z"&&draft(pack.key).autoClose&&!draft(unpack.key).autoClose,"independent preferences");
    const job=jobs.pop().job;
    ok(job.format==="7z"&&job.level===9,"confirmed settings");
    document.body.innerHTML='<pre id="audit"></pre>';
    $("audit").textContent="PASS "+steps.length+" "+steps.join(", ");
  }catch(e){
    document.body.innerHTML='<pre id="audit"></pre>';
    $("audit").textContent="FAIL "+steps.join(", ")+" "+e.stack;
  }
}
fs.mkdirSync("target",{recursive:true});
fs.writeFileSync("target/fastzip-check.html",html.replace("<head>","<head>"+setup+"<script>("+mock+")();</script>").replace("</body>",'<script>addEventListener("load",'+run+');</script></body>'));
