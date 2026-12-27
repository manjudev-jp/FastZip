"use strict";
// Three independent, rounded layers viewed from above. The slider belongs to the lid.
function archiveArt(){
  const plates=[
    ["base",54,"#6790fd","#1d4bcc","#5986ff","#234fe4","#113396"],
    ["middle",27,"#88eaff","#268eef","#5bcaff","#2387f7","#1457cf"],
    ["lid",0,"#bbf5ff","#3a96ff","#73c9ff","#378ffc","#2364e0"]
  ];
  const face="M29 58 99 23Q110 17.5 121 23L191 58Q205 65 191 72L121 107Q110 112.5 99 107L29 72Q15 65 29 58Z";
  const side="M22 65V81Q22 85 29 88L99 123Q110 128.5 121 123L191 88Q198 85 198 81V65Z";
  const layers=plates.map(([kind,y,top,low,a,b,c])=>`
    <g class="${kind}">
      <g transform="translate(0 ${y})">
        <linearGradient id="${kind}-wall">
          <stop stop-color="${a}"/><stop offset=".05" stop-color="${b}"/><stop offset=".43" stop-color="${b}"/>
          <stop offset=".49" stop-color="${a}"/><stop offset=".57" stop-color="${c}"/><stop offset=".93" stop-color="${b}"/><stop offset="1" stop-color="${c}"/>
        </linearGradient>
        <linearGradient id="${kind}-face" x1=".12" y1=".05" x2=".92" y2=".9">
          <stop stop-color="${top}"/><stop offset="1" stop-color="${low}"/>
        </linearGradient>
        <path d="${side}" fill="url(#${kind}-wall)"/>
        <path d="${face}" fill="url(#${kind}-face)" stroke="url(#glint)" stroke-width="1.7"/>
        <path d="M26 72 100 109Q110 114 120 109L194 72" stroke="#fff" stroke-opacity=".21"/>
        <path d="M139 32l20 10-92 49-21-10z" fill="#1241a0" opacity=".42"/>
        <path d="M143 34l16 8-92 49-16-8z" fill="url(#zipback)"/>
        <path d="M51 83l16 8v16l-16-8z" fill="#1e4d93"/>
        <g transform="matrix(-.94 .5 .94 .5 143 34)" fill="url(#teeth)">
          ${Array.from({length:10},(_,i)=>'<path transform="translate('+i*10+' 0)" d="M0 0h5v10H0z M5 7h5v10H5z"/>').join("")}
        </g>
        <path d="M52 84l9 4.5v4L52 88zm6 8 9 4.5v4L58 96zm-6 2 9 4.5v4L52 98z" fill="url(#chrome)"/>
        ${kind==="lid"?'<path d="M27 62 101 25Q110 21 118 25" stroke="white" stroke-opacity=".48" stroke-width="2" />':''}
      </g>
    </g>`).join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 235" class="archive-art" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="glint" x2=".8" y2=".7"><stop stop-color="white"/><stop offset=".55" stop-color="#e9faff" stop-opacity=".5"/><stop offset="1" stop-color="#f7ffff" stop-opacity=".15"/></linearGradient>
      <linearGradient id="zipback" x2="1" y2="1"><stop stop-color="#365aa5"/><stop offset="1" stop-color="#183975"/></linearGradient>
      <linearGradient id="teeth" x2="0" y2="1"><stop stop-color="#fff"/><stop offset=".4" stop-color="#b3d3ef"/><stop offset="1" stop-color="#f5fdff"/></linearGradient>
      <linearGradient id="chrome" x1=".08" y1=".1" x2=".9" y2=".8"><stop stop-color="#edf5ff"/><stop offset=".35" stop-color="#fff"/><stop offset=".65" stop-color="#c6d7ef"/><stop offset="1" stop-color="#a2badd"/></linearGradient>
      <radialGradient id="shade"><stop stop-color="#13356b" stop-opacity=".36"/><stop offset="1" stop-color="#13356b" stop-opacity="0"/></radialGradient>
      <filter id="deep" x="-.5" y="-.5" width="2" height="2"><feDropShadow dx="1" dy="4" stdDeviation="4" flood-color="#002b78" flood-opacity=".32"/></filter>
    </defs>
    <g class="accents">
      <g fill="#6e9aff"><path d="M40 97q1 10 10 11-9 1-10 11-1-10-10-11 9-1 10-11M265 38q1 8 8 9-7 1-8 9-1-8-8-9 7-1 8-9"/>
        <circle cx="59" cy="64" r="3"/><circle cx="261" cy="164" r="3.5"/></g>
      <path d="M272 108h12m-6-6v12M48 156h9m-4.5-4.5v9" stroke="#8cacf9" stroke-width="2.6" stroke-linecap="round"/>
      <path d="M60 132C-6 34 208-7 265 91S205 206 93 181" stroke="currentColor" opacity=".25" stroke-width="1.4" stroke-dasharray="4 6" stroke-linecap="round"/>
    </g>
    <g class="papers">
      <g transform="translate(68 48) rotate(-19 34 42)">
        <rect x="0" width="64" height="79" rx="8" fill="#b1ceff" stroke="#87aefa"/>
        <rect x="1" y="-2" width="62" height="78" rx="7" fill="#f8fcff" stroke="#c6dcff"/>
        <rect x="9" y="8" width="46" height="38" rx="4" fill="#bfe8ff"/>
        <circle cx="42" cy="18" r="5" fill="#ffbe51"/>
        <path d="M9 37 23 21Q25 19 27 22L39 37 46 30 55 39V43Q55 46 52 46H12Q9 46 9 43Z" fill="#4384f6"/>
      </g>
      <g transform="translate(173 31) rotate(17 35 45)">
        <path d="M1 84V8Q1 1 9 1H51L72 22V84Q72 92 64 92H9Q1 92 1 84" fill="#e8e7ff" stroke="#acafff" stroke-width="1.6"/>
        <path d="M51 1V16Q51 22 57 22H72" fill="#aaa3ff"/>
        <path d="M15 20h19m-19 12h41M15 44h41m-41 12h31" stroke="#867aeb" stroke-width="5" stroke-linecap="round"/>
      </g>
    </g>
    <g transform="translate(70 63) scale(.82)">
    <ellipse cx="110" cy="172" rx="103" ry="26" fill="url(#shade)"/>
    ${layers}
    <g class="pull">
      <g filter="url(#deep)">
        <path d="M48 80 74 67Q79 65 83 67L98 75Q102 79 98 84L74 98Q69 101 63 98L48 90Q44 86 48 80" fill="#637aa5"/>
        <path d="M48 80 74 66Q79 64 83 66L98 74Q103 77 98 81L74 94Q69 97 63 94L48 86Q43 83 48 80" fill="url(#chrome)" stroke="#fff" stroke-width="1.4"/>
        <path d="M58 85 76 75Q80 73 84 76L88 79 67 90Z" fill="#5278b5"/>
        <path d="M61 85Q66 77 72 77L83 71Q89 70 89 78L82 82Q81 78 77 81L69 86Z" fill="#eef6ff"/>
        <g transform="rotate(11 62 90)">
          <path d="M50 98Q50 90 56 88L65 86Q74 87 75 95L78 135Q78 144 70 143L50 140Q43 139 44 132Z" fill="#657ca5"/>
          <path fill-rule="evenodd" d="M47 97Q48 89 54 87L63 86Q71 86 71 94L74 132Q75 141 67 140L47 137Q40 136 41 129ZM51 115Q49 115 49 117L48 128Q48 130 50 130L64 132Q67 132 67 130L66 119Q66 117 64 117Z" fill="url(#chrome)" stroke="#eff7ff" stroke-width="1.3"/>
          <path d="M50 118 65 120 66 131 49 129Z" fill="#355893"/>
          <path d="M52 122 65 124 65 131 51 129Z" fill="#347fea"/>
          <path d="M59 92Q58 81 65 80" stroke="#7c98bf" stroke-width="6" stroke-linecap="round"/>
          <path d="M57 92Q56 81 63 79" stroke="white" stroke-width="4" stroke-linecap="round"/>
        </g>
      </g>
    </g>
    </g>
  </svg>`;
}
