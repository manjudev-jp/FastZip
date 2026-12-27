"use strict";
const $=s=>document.querySelector(s);
const root=document.documentElement;
function colors() {
  $("#colors").replaceChildren();
  for(const [key,label] of Object.entries({canvas:"背景",surface:"パネル",ink:"本文",muted:"補足",accent:"主要操作",success:"完了",danger:"エラー"})){
    const row=document.createElement("div");
    row.innerHTML='<i></i><span>'+label+'</span><code>--'+key+'</code>';
    row.firstChild.style.background="var(--"+key+")";
    $("#colors").append(row);
  }
}
colors();
document.querySelectorAll("[data-scheme]").forEach(b=>b.onclick=()=>FZ.theme(b.dataset.scheme));
document.querySelectorAll("[data-state]").forEach(b=>b.onclick=()=>{
  $(".scene").dataset.pose=b.dataset.state;
  document.querySelectorAll("[data-state]").forEach(x=>x.setAttribute("aria-pressed",String(x.dataset.state===b.dataset.state)));
});
document.querySelectorAll("#formats button").forEach(b=>b.onclick=()=>{
  FZ.select($("#formats"),b);
  $("#ext").textContent="."+b.textContent.toLowerCase();
});
const motion=matchMedia("(prefers-reduced-motion: reduce)");
let reduced=false;
function sync(){
  $("#reduce").disabled=motion.matches;
  $("#reduce").checked=motion.matches || reduced;
  root.dataset.motion=$("#reduce").checked?"off":"on";
  $("#preference").textContent=motion.matches?"Windows の設定により動きを省略中":"Windows の設定が優先されます";
}
sync();
motion.onchange=sync;
$("#reduce").onchange=()=>{reduced=$("#reduce").checked;sync();};
for(const [key,label] of Object.entries({press:"ボタンを押す",switch:"選択を切り替える",arrive:"項目を表示する",unfold:"圧縮ファイルを開閉する"})){
  const row=document.createElement("div");
  row.innerHTML="<dt>"+label+"</dt><dd>"+getComputedStyle(root).getPropertyValue("--"+key)+"</dd>";
  $("#timing").append(row);
}
let timer;
function reset(){
  clearInterval(timer);
  FZ.meter($(".track"),0);
  $(".status-icon").hidden=true;
  $("#status").textContent="待機中";
  $(".scene").dataset.pose=$("[data-state][aria-pressed=true]").dataset.state;
}
$("#clear").onclick=reset;
$("#play").onclick=()=>{
  reset();
  $(".scene").dataset.pose="closed";
  let pct=0;
  $("#status").textContent="処理中";
  timer=setInterval(()=>{
    pct+=10;
    FZ.meter($(".track"),pct);
    $("#status").textContent=pct+"%";
    if(pct===100){
      clearInterval(timer);
      $(".status-icon").hidden=false;
      $("#status").textContent="完了しました";
      $(".scene").dataset.pose=$("[data-state][aria-pressed=true]").dataset.state;
    }
  },160);
};
