"use strict";
function createPreview(){
  const area=$("previewArea"), modal=$("largePreview"), panel=$("previewContent");
  let version=0, timer, url="", zoom=100, enabled=false, step=null, local=false, pending=false;
  const main=document.querySelector("main"),divider=$("splitter");
  let fraction=Number(localStorage.getItem("fastzip.listWidth"))||.66;
  function layout(ratio=fraction,save=false){
    if(divider.hidden)return;
    const width=$("stage").offsetWidth+$("viewer").offsetWidth;
    if(!width)return;
    const min=Math.min(.5,360/width),max=1-Math.min(.45,260/width);
    const value=Math.max(min,Math.min(max,ratio));
    main.style.setProperty("--list",value+"fr");
    main.style.setProperty("--preview",(1-value)+"fr");
    divider.setAttribute("aria-valuemin",Math.round(min*100));
    divider.setAttribute("aria-valuemax",Math.round(max*100));
    divider.setAttribute("aria-valuenow",Math.round(value*100));
    if(save){
      fraction=value;
      localStorage.setItem("fastzip.listWidth",String(value));
    }
  }
  new ResizeObserver(()=>layout()).observe(main);
  divider.onpointerdown=e=>{if(e.button===0)divider.setPointerCapture(e.pointerId);};
  function drag(e){
    if(!divider.hasPointerCapture(e.pointerId))return;
    const x=e.clientX-$("stage").getBoundingClientRect().left-divider.offsetWidth/2;
    layout(x/($("stage").offsetWidth+$("viewer").offsetWidth),e.type==="pointerup");
  }
  divider.onpointermove=divider.onpointerup=drag;
  divider.ondblclick=()=>layout(.66,true);
  divider.onkeydown=e=>{
    if(!["ArrowLeft","ArrowRight","Home"].includes(e.key))return;
    e.preventDefault();
    const current=Number(divider.getAttribute("aria-valuenow"))/100;
    layout(e.key==="Home" ? .66 : current+(e.key==="ArrowLeft" ? -.04 : .04),true);
  };
  const images=/\.(png|jpe?g|gif|webp|bmp)$/i;
  const textFiles=/(\.(txt|log|md|markdown|ini|toml|cfg|conf|json|jsonl|xml|html?|css|jsx?|tsx?|csv|tsv|ya?ml|rs|py|go|java|c|cpp|h|hpp|cs|sh|bat|ps1|sql|svg|srt|vtt|rtf)|(^|\/)(readme|license|makefile))$/i;
  function reset(){
    version++;
    clearTimeout(timer);
    if(pending) invoke("stop_preview").catch(()=>{});
    pending=false;
    if(url) URL.revokeObjectURL(url);
    url="";
    area.replaceChildren();
    area.scrollTop=area.scrollLeft=0;
    resize(100);
  }
  function resize(value){
    zoom=Math.max(50,Math.min(400,value));
    $("scale").textContent=zoom+"%";
    area.style.setProperty("--zoom",String(zoom/100));
    $("smaller").disabled=zoom<=50||!area.querySelector("img,pre");
    $("larger").disabled=zoom>=400||!area.querySelector("img,pre");
    $("scale").disabled=!area.querySelector("img,pre");
  }
  function message(label,file){
    const box=document.createElement("div"),symbol=document.createElement("i"),info=document.createElement("p");
    box.className="placeholder";
    if(file) FZ.fileIcon(symbol,file.name,file.directory);
    else icon(symbol,"pane");
    info.textContent=label;
    box.append(symbol,info);
    area.replaceChildren(box);
  }
  function decode(bytes){
    const encoding=bytes[0]===255&&bytes[1]===254?"utf-16le":bytes[0]===254&&bytes[1]===255?"utf-16be":"utf-8";
    let result;
    try {result=new TextDecoder(encoding,{fatal:true}).decode(bytes,{stream:bytes.length===262144});}
    catch {result=new TextDecoder("shift_jis").decode(bytes);}
    if(result.includes("\0"))throw new Error("バイナリデータは表示できません");
    return result;
  }
  function imageType(data){
    const ascii=(pos,n)=>String.fromCharCode(...data.subarray(pos,pos+n));
    if(data[0]===137 && ascii(1,3)==="PNG")return "png";
    if(data[0]===255&&data[1]===216&&data[2]===255)return "jpeg";
    if(ascii(0,4)==="GIF8")return "gif";
    if(ascii(0,2)==="BM")return "bmp";
    if(ascii(0,4)==="RIFF"&&ascii(8,4)==="WEBP")return "webp";
    throw new Error("画像形式を確認できません");
  }
  async function load(file,token){
    pending=true;
    try{
      const bytes=new Uint8Array(await invoke("preview",{path:file.path,member:file.member||null}));
      if(token!==version)return;
      if(images.test(file.name)){
        const img=document.createElement("img");
        img.alt=file.name;
        url=URL.createObjectURL(new Blob([bytes],{type:"image/"+imageType(bytes)}));
        img.src=url;
        await img.decode();
        if(token!==version)return;
        $("previewMeta").textContent+="　"+img.naturalWidth+" × "+img.naturalHeight+" px";
        area.replaceChildren(img);
      }else{
        const pre=document.createElement("pre");
        pre.textContent=decode(bytes.subarray(0,262144))||"（空のファイル）";
        area.replaceChildren(pre);
        if(bytes.length>262144)$("previewMeta").textContent+="　先頭 256 KiB のみ";
      }
      resize(100);
    }catch(e){
      if(token===version)message(e instanceof Error?e.message:String(e),file);
    }finally{if(token===version)pending=false;}
  }
  function show(file,move=null,index=0,total=0){
    reset();
    if(!enabled&&!modal.open)return;
    step=move;
    $("previewName").textContent=file?file.name:"ファイルを選択";
    $("previewMeta").textContent=file?(file.directory?"フォルダー":file.name.split(".").pop().toUpperCase())+"　"+size(file.size):"写真やテキストをここで確認できます";
    $("previewDetails").hidden=!file;
    $("stepper").hidden=!move||total<2;
    $("enlarge").hidden=!file;
    $("previous").disabled=index<=0;
    $("next").disabled=index>=total-1;
    $("position").textContent=(index+1).toLocaleString()+" / "+total.toLocaleString();
    if(!file)return message("一覧からファイルを選んでください");
    if(file.directory)return message("フォルダーを開くと中の項目を確認できます",file);
    if(!images.test(file.name)&&!textFiles.test(file.name))return message("この形式は内容の表示に対応していません",file);
    if(images.test(file.name)&&file.size>12*1024*1024)return message("画像は 12 MiB まで表示できます",file);
    message("読み込み中…",file);
    const token=version;
    timer=setTimeout(()=>load(file,token),100);
  }
  function expand(){
    if(!modal.open){
      modal.append(panel);
      modal.showModal();
      $("closePreview").focus();
    }
  }
  function hide(){
    if(modal.open)modal.close();
    local=false;
    $("viewer").append(panel);
    visible(false);
    show(null);
  }
  function visible(on){
    divider.hidden=$("viewer").hidden=!on||!enabled;
    layout();
    $("previewToggle").setAttribute("aria-pressed",String(enabled));
  }
  $("previewToggle").onclick=()=>{
    enabled=!enabled;
    visible(true);
    if(enabled)screen==="browser"?browser.updatePreview():explorer.updatePreview();
    else reset();
  };
  $("smaller").onclick=()=>resize(zoom-25);
  $("larger").onclick=()=>resize(zoom+25);
  $("scale").onclick=()=>resize(100);
  $("previous").onclick=()=>step?.(-1);
  $("next").onclick=()=>step?.(1);
  $("enlarge").onclick=expand;
  $("closePreview").onclick=()=>modal.open?modal.close():$("previewToggle").click();
  modal.onclose=()=>{
    if(modal.open)return;
    $("viewer").append(panel);
    if(local&&enabled)explorer.updatePreview();
    else if(!enabled)show(null);
    local=false;
  };
  modal.onkeydown=e=>{
    if(e.key==="ArrowLeft"||e.key==="ArrowRight"){e.preventDefault();step?.(e.key==="ArrowLeft"?-1:1);}
    if(e.key==="+"||e.key==="-")resize(zoom+(e.key==="+"?25:-25));
  };
  return {show,hide,visible,expand,openFile(file){
    local=true;
    expand();
    show({...file,name:basename(file.path)});
  }};
}
