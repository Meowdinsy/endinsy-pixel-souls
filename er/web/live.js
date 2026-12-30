'use strict';
const $=id=>document.getElementById(id);
const query=new URLSearchParams(location.search);
const overlay=location.pathname==='/obs';
const embedded=!overlay&&query.get('embedded')==='1'&&window.parent!==window;
const DS_ORIGIN='http://127.0.0.1:17847';
let embeddedVisible=!embedded,readyPosted=false;
const vertical=overlay&&query.get('part')==='vertical';
const seal=overlay&&query.get('part')==='seal';
const sealDemo=seal&&query.get('demo')==='1';
if(overlay){document.body.classList.add('overlay',query.get('part')==='head'?'head':seal?'seal':vertical?'vertical':'row')}
const pool=['O01','O02','O03','O04','O05','O07','O08','O09','O10','O11','O12','O14','O15','A01','A04','A06','A10','A11','A14','B01','D04','E03','G07','H10','I11'];
const rune='<svg viewBox="0 0 74 58" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="runeGold" x1="0" y1="0" x2="0.22" y2="1"><stop stop-color="#fff0b6"/><stop offset=".23" stop-color="#e4c078"/><stop offset=".48" stop-color="#b58a43"/><stop offset=".62" stop-color="#77511e"/><stop offset="1" stop-color="#d5aa5e"/></linearGradient><linearGradient id="runeGem" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#f8dfa3"/><stop offset=".55" stop-color="#b88a43"/><stop offset="1" stop-color="#795520"/></linearGradient></defs><path d="M4 29 18 15 32 29 18 43Z" fill="url(#runeGem)" stroke="#382915" stroke-width="1"/><path d="M34 6 68 29 34 52 46 29Z" fill="url(#runeGold)" stroke="#493417" stroke-width="1" stroke-linejoin="round"/><path d="M34 6 65 29" fill="none" stroke="#f8dda0" stroke-opacity=".85" stroke-width=".75" stroke-linecap="round"/><path d="M18 24 l5 5 -5 5 -5 -5Z" fill="#ffe5a0" opacity=".8"/></svg>';
let previous=null, busy=false,lastResponseRaw=null,writePending=false,pollController=null,requestEpoch=0,connectionLost=false; const domSlots=[],domArrows=[];
/* Arena totals are authoritative from Rust. This is a portrait-only projection of
   already observed phases; no unknown boss is inferred from the randomizer. */
function portraitPhases(g){
 const p=Array.isArray(g?.phases)?g.phases.filter(x=>x&&typeof x.name==='string'):[];
 return p.length?p:(g?.displayName?[{code:g.display||null,name:g.displayName,entity:g.entity,variant:g.variant,region:g.region,arena:g.arena}]:[]);
}
// Exact original phase entity families. Distinct enemies in the same arena (Radagon/Elden Beast,
// the two Tree Sentinels or the two Night's Cavalry) deliberately do not share a family key.
const SAME_BOSS_SOURCES=new Map([
 [1052520800,'fire-giant'],[1052520801,'fire-giant'],
 [11050800,'godfrey'],[11050801,'godfrey'],
 [13000800,'maliketh'],[13000801,'maliketh'],
 [14000800,'rennala'],[14000801,'rennala'],
 [15000800,'malenia'],
 [16000800,'rykard'],[16000801,'rykard'],
 [20010800,'consort-radahn'],[20010801,'consort-radahn'],
 [21010800,'messmer'],[21010801,'messmer']
]);
function sameBossKey(p){
 const source=Number(p.sourceId)||0;if(source&&SAME_BOSS_SOURCES.has(source))return 'family:'+SAME_BOSS_SOURCES.get(source);
 // For older state or synthetic fixtures, recognize only unambiguous transformation families.
 const n=String(p.name||'').toLowerCase().trim();
 if(!source){
  if(/^rennala(?:\s|$)/.test(n))return 'family:rennala';
  if(/^fire giant(?:\s|$)/.test(n))return 'family:fire-giant';
  if(/^malenia(?:\s|,|$)/.test(n))return 'family:malenia';
  if(/^messmer(?:\s|$)/.test(n)||n==='base serpent messmer')return 'family:messmer';
  if(n.startsWith('god-devouring serpent')||n.startsWith('rykard'))return 'family:rykard';
  if(n==='beast clergyman'||n.startsWith('maliketh'))return 'family:maliketh';
  if(n.startsWith('godfrey, first elden lord')||n.startsWith('hoarah loux'))return 'family:godfrey';
  if(n==='promised consort radahn'||n==='radahn, consort of miquella')return 'family:consort-radahn';
 }
 // One source may contain two different art codes for a genuine duo: keep both.
 return 'boss:'+String(source||p.entity||n)+':'+String(p.code||n);
}
function groupPhaseEntries(g,phases=portraitPhases(g)){
 let activeIndex=-1;
 if(g.active&&!g.won)for(let i=phases.length-1;i>=0;i--)if(phases[i].code===g.display&&phases[i].name===g.displayName){activeIndex=i;break}
 if(g.active&&!g.won&&activeIndex<0)activeIndex=phases.length-1;
 const exactActive=phases.some(p=>typeof p.active==='boolean'),groups=[],byKey=new Map();
 phases.forEach((p,i)=>{
  const key=sameBossKey(p),active=g.active&&!g.won&&(exactActive?p.active===true:i===activeIndex);
  let visual=byKey.get(key);
  if(!visual){visual={p,active,span:1};byKey.set(key,visual);groups.push(visual)}
  else{visual.active=visual.active||active;visual.span++}
 });
 return groups.map((v,i)=>{const p=v.p;return {...g,...p,id:g.id,phaseKey:String(g.id)+':'+i,phaseOrdinal:i+1,phaseNumber:groups.length>1?i+1:null,phaseSpan:v.span,distinctPortraits:groups.length,display:p.code||null,displayName:p.name,entity:p.entity??g.entity,variant:p.variant??g.variant,variantRegion:p.region??g.variantRegion,sourceLocation:p.arena??g.sourceLocation,region:p.region??g.region,arena:p.arena??g.arena,active:v.active,won:!!g.won}});
}
function currentVisual(s){const c=s.current;if(!c)return null;const p=groupPhaseEntries(c);return p.find(x=>x.active)||p.find(x=>sameBossKey({name:c.displayName,sourceId:c.sourceId,entity:c.entity,code:c.display})===sameBossKey({name:x.displayName,sourceId:x.sourceId,entity:x.entity,code:x.display}))||p.at(-1)||c}
function phaseEntries(s){return (s.slots||[]).flatMap(g=>groupPhaseEntries(g))}
function hasNextArena(s){return s.offset+(s.slots||[]).length<s.total}
// Chronological discovery remains authoritative. Promote an earlier active
// arena to the end of the displayed trail without duplicating any phase.
function presentationEntries(s){
 const entries=phaseEntries(s),c=s.current?.active?s.current:s.trailFocus;
 if(!c||(s.mode==='main'&&!c.main))return entries;
 return entries.filter(e=>e.id!==c.id).concat(groupPhaseEntries(c));
}
function rowPhaseEntries(s){const e=presentationEntries(s),cap=Math.max(0,s.visible_total-(hasNextArena(s)?1:0));return cap?e.slice(-cap):[]}
function setPhaseBadge(el,data){
 if(data){el.dataset.groupId=String(data.id);el.dataset.phaseKey=data.phaseKey;if(data.phaseNumber)el.dataset.phaseNumber=String(data.phaseNumber);else delete el.dataset.phaseNumber}
 else{delete el.dataset.groupId;delete el.dataset.phaseKey;delete el.dataset.phaseNumber}
}
/* Retain seen phases when an arena falls outside the server's 12-arena window.
   Persist only observed data, and invalidate strictly on a different run. An
   authoritative optional catalog[].phases array takes precedence if supplied. */
/* Keep each observed history isolated by its existing stable run key. The
   bounded multi-run cache retains A after switching A -> B -> A, and migrates
   the previous single-record cache. Never infer unseen portraits from seeds. */
const scopedHistoryLimit=1500000,scopedHistoryRuns=24,scopedHistoryEntries=650;
function scopedHistoryRecords(kind){
 const oldKey='eps-er-'+kind+'-v1',newKey='eps-er-'+kind+'-v2';let records=[];
 try{const saved=JSON.parse(localStorage.getItem(newKey)||'null');if(Array.isArray(saved))records=saved.filter(r=>typeof r?.key==='string'&&Array.isArray(r.entries));}catch{}
 try{const old=JSON.parse(localStorage.getItem(oldKey)||'null');if(typeof old?.key==='string'&&Array.isArray(old.entries)&&!records.some(r=>r.key===old.key))records.push(old);}catch{}
 return records;
}
function loadScopedHistory(kind,key){return scopedHistoryRecords(kind).find(r=>r.key===key)?.entries||[];}
function saveScopedHistory(kind,key,entries){
 let records=scopedHistoryRecords(kind).filter(r=>r.key!==key);
 records.unshift({key,entries:entries.slice(-scopedHistoryEntries)});records=records.slice(0,scopedHistoryRuns);
 let data=JSON.stringify(records);while(records.length>1&&data.length>scopedHistoryLimit){records.pop();data=JSON.stringify(records)}
 try{localStorage.setItem('eps-er-'+kind+'-v2',data);localStorage.removeItem('eps-er-'+kind+'-v1');}catch{}
}
let phaseHistory=new Map(),phaseHistoryKey='';
function updatePhaseHistory(s){
 const key=JSON.stringify([s.run,s.source,s.seed]);
 if(key!==phaseHistoryKey){
  phaseHistoryKey=key;phaseHistory=new Map();
  try{phaseHistory=new Map(loadScopedHistory('phase-history',key))}catch{}
 }
 let changed=false;
 const update=(g,p)=>{if(!p.length)return;const id=String(g.id),old=phaseHistory.get(id);if(JSON.stringify(old)!==JSON.stringify(p)){phaseHistory.set(id,p);changed=true}}
 for(const g of s.slots||[])update(g,portraitPhases(g));
 if(s.current)update(s.current,portraitPhases(s.current));
 for(const c of s.catalog||[])if(Array.isArray(c.phases))update(c,c.phases.filter(x=>x&&typeof x.name==='string'));
 if(changed)saveScopedHistory('phase-history',key,[...phaseHistory]);
}
function observedPhases(c){return Array.isArray(c.phases)?c.phases.filter(x=>x&&typeof x.name==='string'):(phaseHistory.get(String(c.id))||[])}


/* Dedicated pixel artwork follows its original source encounter.
   No badges, filters or composited decoration. Original portraits are safe fallback. */
const portraitVariantAssets=new Set();
let portraitVariantAssetsLoaded=false,variantManifestReady=false,variantManifestInFlight=false,variantManifestRetryAt=0,variantManifestFailures=0;
async function loadPortraitVariantAssets(){
 if(variantManifestInFlight)return;
 variantManifestInFlight=true;
 const controller=new AbortController(),timeout=setTimeout(()=>controller.abort(),3500);
 try{
  const r=await fetch('/art-variants',{cache:'no-store',signal:controller.signal});
  if(!r.ok)throw Error('art manifest unavailable');
  const list=await r.json();if(!Array.isArray(list))throw Error('invalid art manifest');
  for(const f of list)if(typeof f==='string'&&/^[A-IO][0-9]{2}-[0-9]{1,10}$/.test(f))portraitVariantAssets.add(f);
  variantManifestReady=true;
  // State can be byte-identical while dedicated art has become available.
  // Bust portrait projection keys; the next poll refreshes all affected images.
  lastResponseRaw=null;
  if(!overlay){catalogKey='';$('dashboardRow').dataset.key=''}
 }catch{variantManifestRetryAt=performance.now()+Math.min(30000,1000*Math.pow(2,Math.min(variantManifestFailures++,5)))}
 finally{clearTimeout(timeout);variantManifestInFlight=false;portraitVariantAssetsLoaded=true}
}
function retryVariantManifest(){
 // A retry is tied to successful state polling. No timer spam, no retries
 // while the dashboard is hidden, and no new manifest requests after success.
 if(!variantManifestReady&&!variantManifestInFlight&&performance.now()>=variantManifestRetryAt)void loadPortraitVariantAssets();
}
function variantArtKey(code,data){
 const id=Number(data?.sourceId);
 if(!code||!Number.isInteger(id)||id<=0||id>4294967295)return '';
 const key=code+'-'+id;
 return portraitVariantAssets.has(key)?key:'';
}
const artUrl=asset=>'/art/'+asset+'.png?v=rc-098-obs-art';
function img(code,data,lazy=false){
 const i=document.createElement('img');i.dataset.art=code;const custom=variantArtKey(code,data);let asset=custom||code;
 if(custom)i.dataset.variantArt=custom;
 if(lazy){i.loading='lazy';i.decoding='async'}
 i.src=artUrl(asset);i.alt='';let retry=0;
 i.onerror=()=>{if(retry<3){retry++;setTimeout(()=>{if(i.isConnected)i.src=artUrl(asset)+'&retry='+retry},250*retry)}
 else if(asset!==code){asset=code;delete i.dataset.variantArt;retry=0;i.src=artUrl(code)}};
 return i
}
function obsPortraitTile(code,data){
 if(!overlay)return img(code,data);
 const card=document.createElement('div');card.className='obs-portrait-card';
 const square=document.createElement('div');square.className='obs-portrait-square';square.append(img(code,data));card.append(square);return card;
}
function portrait(el,code,active,data){
 const newCode=code||'',key=variantArtKey(code,data)||'';
 if(el.dataset.code!==newCode||el.dataset.assetVariant!==key){el.dataset.code=newCode;el.dataset.assetVariant=key;el.replaceChildren(code?(el.id==='obsPortrait'?obsPortraitTile(code,data):img(code,data)):document.createTextNode('?'))}
 el.classList.toggle('active',!!active)
}
function setup(total){
 const row=$('obsrow');for(const slot of domSlots)slot.anim?.cancel();row.replaceChildren();domSlots.length=0;domArrows.length=0;
 for(let i=0;i<total;i++){
  if(i){const a=document.createElement('div');a.className='arrow';a.innerHTML=rune;
  // Unique gradient IDs are essential when many symbols share one document.
  for(const g of a.querySelectorAll('linearGradient')){const old=g.id;g.id=old+i;
   a.querySelectorAll('[fill],[stroke]').forEach(x=>{for(const k of ['fill','stroke'])if(x.getAttribute(k)==='url(#'+old+')')x.setAttribute(k,'url(#'+g.id+')')});}
  row.append(a);domArrows.push(a)}
  const s=document.createElement('div');s.className='slot';const v=document.createElement('div');v.className='viewport';const reel=document.createElement('div');reel.className='reel';v.append(reel);s.append(v);
  const q=document.createElement('div');q.className='q';q.textContent='?';s.append(q);
  const check=document.createElement('span');check.className='check';check.textContent='✓';s.append(check);row.append(s);domSlots.push({s,v,reel,q,code:'',anim:null});
 }
}
// Keep every selected main-mode portrait inside its fixed OBS source even
// when all 44 bosses are discovered or the user chooses a narrower source.
function fitERObsRow(){
 if(!overlay||vertical||seal||query.get('part')==='head')return;
 const row=$('obsrow'),n=domSlots.length;if(!n)return;
 const available=Math.min(1840,document.documentElement.clientWidth),height=Math.min(66,document.documentElement.clientHeight);
 const sw=parseFloat(getComputedStyle(domSlots[0].s).width),aw=domArrows.length?parseFloat(getComputedStyle(domArrows[0]).width):0;
 const width=12+n*sw+Math.max(0,n-1)*aw,z=Math.min(1,available/width,height/66);
 if(!(z>0))return;
 row.style.zoom=String(z);row.style.width=(available/z)+'px';row.style.marginTop=Math.max(0,(height/z-66)/2)+'px';
}
window.addEventListener('resize',fitERObsRow,{passive:true});
function reveal(slot, code, animate,data){
 const vk=variantArtKey(code,data)||'';if(slot.code===code&&slot.variantKey===vk)return;slot.code=code;slot.variantKey=vk;slot.q.hidden=!!code;if(slot.anim){slot.anim.cancel();slot.anim=null}slot.reel.replaceChildren();
 if(!code){slot.reel.style.transform='';return}
 if(!animate){slot.reel.append(obsPortraitTile(code,data));return}
 // Decoy portraits independent from the run's secret layout, 13 different plus final.
 const decoys=pool.filter(x=>x!==code);
 for(let i=decoys.length-1;i>0;i--){const a=new Uint32Array(1);crypto.getRandomValues(a);let j=a[0]%(i+1);[decoys[i],decoys[j]]=[decoys[j],decoys[i]]}
 const cards=decoys.slice(0,13).concat(code);slot.reel.append(...cards.map((c,i)=>obsPortraitTile(c,i===cards.length-1?data:null)));
 const keys=Array.from({length:61},(_,i)=>{const u=i/60;const p=u<=.55?1.38*u:1-.241*Math.pow((1-u)/.45,2.577);return {offset:u,transform:'translateY('+(-100*(cards.length-1)*p)+'%)'}});
 const anim=slot.reel.animate(keys,{duration:1600,easing:'linear',fill:'forwards'});slot.anim=anim;
 anim.onfinish=()=>{if(slot.anim!==anim)return;anim.cancel();slot.anim=null;slot.reel.replaceChildren(obsPortraitTile(code,data));}
}


const V_CAP=8,V_STEP=82;
let vTrack=null,vNodes=new Map(),vTarget=-1,vFirst=0,vShiftTimer=0,vPruneTimer=0;
function makeVerticalNode(index){
 const el=document.createElement('div');el.className='v-entry';el.style.top=(index*V_STEP)+'px';
 const s=document.createElement('div');s.className='slot';
 const v=document.createElement('div');v.className='viewport';const reel=document.createElement('div');reel.className='reel';v.append(reel);s.append(v);
 const q=document.createElement('div');q.className='q';q.textContent='?';s.append(q);
 const check=document.createElement('span');check.className='check';check.textContent='✓';s.append(check);
 const a=document.createElement('div');a.className='arrow v-arrow';a.innerHTML=rune;
 for(const g of a.querySelectorAll('linearGradient')){const old=g.id;g.id=old+'v'+index;
   a.querySelectorAll('[fill],[stroke]').forEach(x=>{for(const k of ['fill','stroke'])if(x.getAttribute(k)==='url(#'+old+')')x.setAttribute(k,'url(#'+g.id+')')});}
 el.append(s,a);vTrack.append(el);return {el,s,v,reel,q,a,code:'',anim:null};
}
function vPrune(first,end){
 for(const [index,n] of vNodes){if(index<first||index>=end){n.anim?.cancel();n.el.remove();vNodes.delete(index)}}
}
function vReset(){
 clearTimeout(vShiftTimer);clearTimeout(vPruneTimer);vShiftTimer=0;vPruneTimer=0;vTarget=-1;vFirst=0;for(const n of vNodes.values())n.anim?.cancel();vNodes.clear();
 vTrack=document.createElement('div');vTrack.className='v-track';$('obsrow').replaceChildren(vTrack);
}
let vProjection=null;
function renderVertical(s){
 const old=vProjection;
 const reset=!old||s.run!==old.run||s.source!==old.source||s.mode!==old.mode||s.offset<old.groupOffset||!vTrack;
 if(reset)vReset();
 // Convert the server's arena offset into a local monotonically increasing
 // portrait offset. Removed arenas keep their known observed phase counts.
 const hasExactOffset=Number.isInteger(s.phaseOffset)&&s.phaseOffset>=0;
 let base=reset?(hasExactOffset?s.phaseOffset:0):old.base;
 if(!reset&&s.offset>old.groupOffset){
  const delta=s.offset-old.groupOffset,known=old.groups.slice(0,delta);
  const knownPortraits=known.reduce((n,g)=>n+Math.max(1,groupPhaseEntries(g).length),0);
  const knownRaw=known.reduce((n,g)=>n+Math.max(1,portraitPhases(g).length),0);
  const unknown=hasExactOffset&&Number.isInteger(old.rawOffset)?Math.max(delta-known.length,s.phaseOffset-old.rawOffset-knownRaw):Math.max(0,delta-known.length);
  base+=knownPortraits+unknown;
 }
 const entries=presentationEntries(s),count=entries.length,hasNext=hasNextArena(s),end=base+count+(hasNext?1:0);
 const first=Math.max(base,end-V_CAP);
 const previousTotal=reset?0:old.base+old.entries.length;
 const previousPhases=new Map(reset?[]:old.entries.map(g=>[g.phaseKey,g]));
 let freshReveal=false;
 for(let index=Math.max(base,Math.min(vFirst,first));index<end;index++){
  const data=entries[index-base];
  let node=vNodes.get(index),created=!node;if(!node){node=makeVerticalNode(index);vNodes.set(index,node)}
  const code=data?.display||'',oldData=previousPhases.get(data?.phaseKey),known=!!oldData;
  const animate=!reset&&!!data&&!data.won&&!known;
  if(animate&&node.s.dataset.phaseKey!==data.phaseKey){node.code='';freshReveal=true}
  reveal(node,code,animate,data);
  setPhaseBadge(node.s,data);
  node.s.classList.toggle('active',!!data?.active);node.s.classList.toggle('won',!!data?.won);
  node.s.title=[data?.displayName?displayName(data.displayName):'',data?.variant?locationName(data.arena):''].filter(Boolean).join(' · ')||tr('Неизвестно','Unknown');
  if(!reset&&data?.won&&!oldData?.won){node.s.classList.add('newwin');setTimeout(()=>node.s.classList.remove('newwin'),650)}
  node.a.hidden=index>=end-1;node.a.classList.toggle('open',index+1<base+count);
  if(!reset&&created&&!data&&index>=previousTotal&&count>0){node.s.classList.add('next-question');}
 }
 if(reset){
  vFirst=first;vTarget=first;vTrack.style.transition='none';vTrack.style.transform='translateY('+(-first*V_STEP)+'px)';
  vPrune(first,end);const track=vTrack;requestAnimationFrame(()=>{if(vTrack===track)track.style.transition=''});
 }else if(first!==vTarget){
  vTarget=first;clearTimeout(vShiftTimer);clearTimeout(vPruneTimer);
  const track=vTrack;
  vShiftTimer=setTimeout(()=>{if(track!==vTrack)return;vShiftTimer=0;vFirst=vTarget;track.style.transform='translateY('+(-vFirst*V_STEP)+'px)';
   vPruneTimer=setTimeout(()=>{if(track===vTrack){vPruneTimer=0;vPrune(vFirst,vProjection.base+vProjection.entries.length+(vProjection.hasNext?1:0))}},540)
  },freshReveal?1600:0);
 }else if(!vShiftTimer&&!vPruneTimer){vPrune(first,end)}
 vProjection={run:s.run,source:s.source,mode:s.mode,groupOffset:s.offset,rawOffset:s.phaseOffset,groups:s.slots,base,entries,hasNext};
}



const mainOrder=[10000800,14000800,1052380800,12090800,12040800,16000800,11000800,12030850,12050800,1052520800,15000800,13000800,13000830,11050800,19000800,20000800,2048440800,21010800,2044450800,22000800,2049480800,2050480800,25000800,28000800,20010800,2054390800];
const canonicalMain={"10000800":{"code":"O02","ru":"Годрик Сторукий","en":"Godrick the Grafted"},"11000800":{"code":"O07","ru":"Морготт, король знамений","en":"Morgott, the Omen King"},"11050800":{"code":"O10","ru":"Годфри, первый повелитель","en":"Godfrey, First Elden Lord"},"12030850":{"code":"A09","ru":"Дракон-лич Фортисакс","en":"Lichdragon Fortissax"},"12040800":{"code":"A10","ru":"Астель, Рождённый Бездной","en":"Astel, Naturalborn of the Void"},"12050800":{"code":"A11","ru":"Мог, Повелитель Крови","en":"Mohg, Lord of Blood"},"12090800":{"code":"A13","ru":"Дух величавого предка","en":"Regal Ancestor Spirit"},"13000800":{"code":"O09","ru":"Маликет Чёрный Клинок","en":"Maliketh, the Black Blade"},"13000830":{"code":"A14","ru":"Владыка драконов Пласидусакс","en":"Dragonlord Placidusax"},"14000800":{"code":"O04","ru":"Реннала Полнолунная","en":"Rennala, Queen of the Full Moon"},"15000800":{"code":"H15","ru":"Маления, клинок Микеллы","en":"Malenia, Blade of Miquella"},"16000800":{"code":"I05","ru":"Рикард, богохульный владыка","en":"Rykard, Lord of Blasphemy"},"19000800":{"code":"O13","ru":"Зверь Элдена","en":"Elden Beast"},"20000800":{"code":"O14","ru":"Священный зверь-лев","en":"Divine Beast Dancing Lion"},"20010800":{"code":"I11","ru":"Радан, обещанный супруг","en":"Promised Consort Radahn"},"21010800":{"code":"O15","ru":"Мессмер Колосажатель","en":"Messmer the Impaler"},"22000800":{"code":"H05","ru":"Гниющий рыцарь","en":"Putrescent Knight"},"25000800":{"code":"G13","ru":"Метир, Матерь Пальцев","en":"Metyr, Mother of Fingers"},"28000800":{"code":"H14","ru":"Мидра, Владыка Яростного Пламени","en":"Midra, Lord of Frenzied Flame"},"1052380800":{"code":"O05","ru":"Радан, Бич Звёзд","en":"Starscourge Radahn"},"1052520800":{"code":"O08","ru":"Огненный великан","en":"Fire Giant"},"2044450800":{"code":"H03","ru":"Ромина, святая бутона","en":"Romina, Saint of the Bud"},"2048440800":{"code":"G07","ru":"Реллана","en":"Rellana, Twin Moon Knight"},"2049480800":{"code":"H11","ru":"Командующий Гай","en":"Commander Gaius"},"2050480800":{"code":"H12","ru":"Аватар Древа Упадка","en":"Scadutree Avatar"},"2054390800":{"code":"H10","ru":"Бейл Ужасный","en":"Bayle the Dread"}};
const ruNames={"Godrick the Grafted":"Годрик Сторукий","Rennala 1":"Реннала Полнолунная · I фаза","Rennala 2":"Реннала Полнолунная · II фаза","Starscourge Radahn":"Радан, Бич Звёзд","Rykard, Lord of Blasphemy":"Рикард, богохульный владыка","Morgott, the Omen King":"Морготт, король знамений","Fire Giant 2":"Огненный великан · II фаза","Fire Giant 1":"Огненный великан · I фаза","Maliketh, the Black Blade":"Маликет Чёрный Клинок","Beast Clergyman":"Зверь-священнослужитель","Godfrey, First Elden Lord":"Годфри, первый повелитель","Hoarah Loux, Warrior":"Хоара Лукс, воин","Malenia, Blade of Miquella":"Маления, клинок Микеллы","Elden Beast":"Зверь Элдена","Radagon of the Golden Order":"Радагон из Золотого порядка","Mohg, Lord of Blood":"Мог, Повелитель Крови","Lichdragon Fortissax":"Дракон-лич Фортисакс","Astel, Naturalborn of the Void":"Астель, Рождённый Бездной","Regal Ancestor Spirit":"Дух величавого предка","Dragonlord Placidusax":"Владыка драконов Пласидусакс","Divine Beast Dancing Lion":"Священный зверь-лев","Rellana, Twin Moon Knight":"Реллана, рыцарь Двойной Луны","Putrescent Knight":"Гниющий рыцарь","Commander Gaius":"Командующий Гай","Scadutree Avatar":"Аватар Древа Упадка","Messmer the Impaler":"Мессмер Колосажатель","Romina, Saint of the Bud":"Ромина, святая бутона","Metyr, Mother of Fingers":"Метир, Матерь Пальцев","Midra, Lord of Frenzied Flame":"Мидра, Владыка Яростного Пламени","Promised Consort Radahn":"Радан, обещанный супруг","Bayle the Dread":"Бейл Ужасный","Tree Sentinel":"Страж Древа","Ringblade Crystalian Boss":"Кристалиан с кольцевым клинком","Bloodhound Knight Boss":"Рыцарь-ищейка","Bloodhound Knight Darriwil":"Рыцарь-ищейка Дарривил","Demi-Human Queen Marigga":"Королева полулюдей Маригга","Margit, the Fell Omen":"Маргит, Ужасное Знамение","Grafted Scion Boss":"Приращённый отпрыск","Soldier of Godrick":"Солдат Годрика","Red Wolf of Radagon":"Алый волк Радагона","Royal Knight Loretta":"Королевский рыцарь Лоретта","Loretta, Knight of the Haligtree":"Лоретта, рыцарь Святого Древа","Dragonkin Soldier of Nokstella":"Драконий солдат Нокстеллы","Dragonkin Soldier Boss":"Драконий солдат","Ancestor Spirit":"Дух предка","Valiant Gargoyles":"Доблестные горгульи","Mimic Tear":"Ложная слеза","Golden Hippopotamus":"Золотой гиппопотам","Godskin Duo":"Двое из божественной кожи","Godskin Noble Boss":"Аристократ божественной кожи","Leonine Misbegotten Boss":"Леонин-бастард","Magma Wyrm Makar":"Магмовый змей Макар","Draconic Tree Sentinel Boss":"Драконий Страж Древа","Black Knight Garrew":"Чёрный рыцарь Гаррю","Frenzied Duelist":"Безумный дуэлянт"};
const regions=[['all','Все регионы','All regions'],['limgrave','Замогилье и Плачущий полуостров','Limgrave & Weeping Peninsula'],['liurnia','Лиурния','Liurnia'],['caelid','Звёздные пустоши','Caelid'],['altus','Плато Альтус и Лейнделл','Altus Plateau & Leyndell'],['mountains','Вершины великанов','Mountaintops'],['underground','Подземные области','Underground'],['haligtree','Святое Древо','Haligtree'],['farum','Фарум-Азула','Farum Azula'],['dlc','Царство Теней · DLC','Realm of Shadow · DLC'],['other','Другие области','Other']];
let english=overlay&&['en','ru'].includes(query.get('lang'))?query.get('lang')==='en':localStorage.getItem('eps-lang')==='en',region='limgrave',catalogKey='',filterDlc=localStorage.getItem('eps-er-dlc')!=='0',latestDashboard=null;
function tr(ru,en){return english?en:ru}
if(overlay)document.documentElement.lang=english?'en':'ru';
const ruBossNames={"abductor virgin (swinging sickle)":"Дева-похитительница с маятником","abductor virgin (wheel)":"Дева-похитительница с колесом","abductor virgin duo":"Дева-похитительница с маятником и Дева-похитительница с колесом","adan, thief of fire":"Адан, вор огня","alecto, black knife ringleader":"Алекто, главарь Чёрных ножей","ancestor spirit":"Дух предка","ancient dragon lansseax":"Древний дракон Лансеакс","ancient dragon senessax":"Древний дракон Сенессакс","ancient dragon-man":"Древний человек-дракон","ancient hero of zamor boss":"Древний герой Замора","astel, naturalborn of the void":"Астель, Рождённый Бездной","astel, stars of darkness":"Астель Звёзды Тьмы","base serpent messmer":"Змеиное Начало Мессмера","battlemage hugues":"Гуго, боевой маг","bayle the dread":"Бейл Ужасный","beast clergyman":"Жрец-зверь","beastman of farum azula boss":"Зверочеловек из Фарум-Азулы","beastman of farum azula duo":"Зверочеловек из Фарум-Азулы (двое)","bell bearing hunter":"Охотник за колокольными сферами","black blade kindred":"Родич Чёрного Клинка","black knife assassin boss":"Убийца из Чёрных ножей","black knight edredd":"Чёрный рыцарь Эдред","black knight garrew":"Чёрный рыцарь Гэрью","bloodhound knight boss":"Рыцарь-ищейка","bloodhound knight darriwil":"Рыцарь-ищейка Дарривил","bols, carian knight":"Болс, карианский рыцарь","borealis the freezing fog":"Борелис Леденящий Туман","cemetery shade and skeletons":"Тень кладбища и скелеты","cemetery shade boss":"Тень кладбища","chief bloodfiend boss":"Вождь кровопускателей","cleanrot knight boss":"Рыцарь чистой гнили","cleanrot knight duo":"Рыцарь чистой гнили (двое)","commander gaius":"Командующий Гай","commander niall":"Командир Найлл","commander o'neil":"Командир О'Нил","count ymir, mother of fingers":"Граф Имир, матерь Пальцев","crucible knight":"Рыцарь Горнила","crucible knight boss":"Рыцарь Горнила","crucible knight duo":"Рыцарь Горнила Ордовис и Рыцарь Горнила","crucible knight ordovis":"Рыцарь Горнила Ордовис","crucible knight siluria":"Рыцарь Горнила Силурия","crucible misbegotten duo":"Рыцарь Горнила и Воин-бастард","crucible spiritcaller snail":"Улитка-призывательница духов (рыцари Горнила)","crystalian ringblade spear duo":"Кристалиец с круглым клинком и Кристалиец с копьём","crystalian staff spear duo":"Кристалиец с посохом и Кристалиец с копьём","curseblade labirith":"Лабирит, проклятый клинок","dancer of ranah":"Танцовщица Ранаха","death knight":"Рыцарь Смерти","death rite bird":"Погребальная птица","deathbird":"Птица смерти","decaying ekzykes":"Гниющий Экзикес","demi-human chief duo":"Предводитель полулюдей (двое)","demi-human queen gilika":"Королева полулюдей Гилика","demi-human queen maggie":"Королева полулюдей Мэгги","demi-human queen margot":"Королева полулюдей Марго","demi-human queen marigga":"Королева полулюдей Маригга","demi-human swordmaster onze":"Мечник-получеловек Онзе","divine beast dancing lion":"Священный танцующий лев","divine beast dancing lion and basilisks":"Священный танцующий лев и василиски","draconic tree sentinel boss":"Драконий Страж Древа","dragonkin soldier boss":"Драконий солдат","dragonkin soldier of nokstella":"Драконий солдат Нокстеллы","dragonlord placidusax":"Владыка драконов Пласидусакс","dryleaf dane":"Дейн Сухой Лист","elden beast":"Зверь Элдена","elemer of the briar":"Элемер из Шипов","erdtree avatar boss":"Воплощение Древа Эрд","erdtree avatar duo":"Воплощение Древа Эрд (двое)","erdtree burial watchdog and imps":"Цербер кладбища Древа Эрд и бесы","erdtree burial watchdog duo":"Цербер кладбища Древа Эрд (двое)","esgar, priest of blood":"Жрец крови Эсгар","fell twin duo":"Ужасный близнец (двое)","fia's champion":"Герой Фии","fia's champions":"Герои Фии","fire erdtree burial watchdog boss":"Цербер кладбища Древа Эрд (огонь)","fire giant":"Огненный великан","fire giant 1":"Огненный великан · I фаза","fire giant 2":"Огненный великан · II фаза","flying dragon agheel":"Эгхил, крылатый дракон","flying dragon greyll":"Греил, крылатый дракон","frenzied duelist":"Яростный дуэлянт","full-grown fallingstar beast":"Взрослый зверь Падающей звезды","ghostflame dragon and skeletons":"Дракон смерти и скелеты","ghostflame dragon boss":"Дракон смерти","glintstone dragon adula":"Адула, дракон блестящих камней","glintstone dragon smarag":"Смараг, дракон блестящих камней","god-devouring serpent":"Змей-пожиратель богов","godefroy the grafted":"Годфрой Сторукий","godfrey, first elden lord":"Годфри, первый повелитель Элдена","godrick the grafted":"Годрик Сторукий","godskin apostle":"Апостол божественной кожи","godskin duo":"Двое из божественной кожи","godskin noble boss":"Аристократ божественной кожи","godskin spiritcaller snail":"Улитка-призывательница духов (божественная кожа)","golden hippopotamus":"Золотой гиппопотам","goldfrey, first elden lord":"Годфри, первый повелитель Элдена (золотая тень)","grafted scion boss":"Приращенный отпрыск","grave warden duelist boss":"Дуэлянт, хранитель могил","great wyrm theodorix":"Великий змей Теодорикс","guardian golem boss":"Страж-голем","hoarah loux, warrior":"Хоара Лукс, воитель","invisible black knife assassin boss":"Убийца из Чёрных ножей (невидимый)","jagged peak drake boss":"Дракон зубатой горы","jori, elder inquisitor":"Главный инквизитор Йори","kindred of rot duo":"Родич гнили (двое)","knight of the solitary gaol":"Рыцарь Одиночной тюрьмы","lamenter":"Плакальщик","leonine misbegotten boss":"Бастард Леонин","lichdragon fortissax":"Дракон-лич Фортисакс","lightning erdtree burial watchdog boss":"Цербер кладбища Древа Эрд (молния)","longhaft death knight":"Рыцарь Смерти (длинная секира)","loretta, knight of the haligtree":"Лоретта, рыцарь Святого Древа","mad pumpkin head boss":"Тыквоголовый безумец","mad pumpkin head duo":"Тыквоголовый безумец (двое)","magma wyrm boss":"Магмовый змей","magma wyrm makar":"Магмовый змей Макар","malenia, blade of miquella":"Маления, Клинок Микеллы","malenia, goddess of rot":"Маления, Богиня гнили","maliketh, the black blade":"Маликет Чёрный Клинок","margit, the fell omen":"Маргит, Ужасное Знамение","messmer the impaler":"Мессмер Колосажатель","metyr, mother of fingers":"Матерь Пальцев Метир","midra, lord of frenzied flame":"Мидра, Владыка Яростного Пламени","mimic tear":"Ложная Слеза","miranda blossom and sprouts":"Цветок миранды и ростки","miranda omenkiller duo":"Миранда Смертоцвет и Убийца знамений","misbegotten crusader":"Крестоносец-бастард","misbegotten perfumer duo":"Воин-бастард и Парфюмерша Триша","mohg, lord of blood":"Мог Повелитель Крови","mohg, the omen":"Мог, Знамение","morgott, the omen king":"Морготт, король знамений","necromancer garris":"Некромант Гаррис","night's cavalry":"Ночной всадник","nox duo":"Монах-нокс и Мечница-нокс","nox monk":"Монах-нокс","nox swordstress":"Мечница-нокс","omenkiller boss":"Убийца знамений","onyx lord boss":"Ониксовый повелитель","perfumer tricia":"Парфюмерша Триша","promised consort radahn":"Будущий консорт Радан","putrescent knight":"Гниющий рыцарь","putrid avatar boss":"Гнилостное воплощение","putrid crystalian trio":"Гнилостные кристалийцы (посох, копьё, круглый клинок)","putrid grave warden duelist":"Гнилостный дуэлянт, хранитель могил","putrid tree spirit boss":"Гнилостный древесный дух","radagon of the golden order":"Радагон из Золотого порядка","radahn, consort of miquella":"Радан, консорт Микеллы","rakshasa":"Ракшаса","ralva the great red bear":"Великий красный медведь Ральва","red bear":"Красный медведь","red wolf of radagon":"Алый волк Радагона","red wolf of the champion":"Алый волк чемпиона","regal ancestor spirit":"Дух величавого предка","regular fallingstar beast":"Зверь Падающей звезды","rellana, twin moon knight":"Реллана, Рыцарь Двойной Луны","rennala 1":"Королева Реннала Полнолунная · I фаза","rennala 2":"Королева Реннала Полнолунная · II фаза","rennala, queen of the full moon":"Королева Реннала Полнолунная","ringblade crystalian boss":"Кристалиец с круглым клинком","romina, saint of the bud":"Ромина, Святая Цветочных Бутонов","roundtable knight vyke":"Вик, рыцарь Круглого стола","royal knight loretta":"Лоретта, королевский рыцарь","royal revenant boss":"Королевский призрак","rugalea the great red bear":"Великий красный медведь Ругали","runebear boss":"Медведь рун","rykard, lord of blasphemy":"Рикард, богохульный владыка","sanguine noble boss":"Кровавый аристократ","scadutree avatar":"Воплощение Древа Упадка","scaly misbegotten boss":"Чешуйчатый бастард","scepter erdtree burial watchdog boss":"Цербер кладбища Древа Эрд со скипетром","sir gideon ofnir, the all-knowing":"Сэр Гидеон Офнир Всеведущий","soldier of godrick":"Солдат Годрика","starscourge radahn":"Радан Бич Звёзд","stonedigger troll":"Тролль-камнекоп","stray mimic tear":"Блуждающая Ложная Слеза","tibia mariner boss":"Лодочник Тибия","tree sentinel":"Страж Древа","twin axe death knight":"Рыцарь Смерти (парные топоры)","ulcerated tree spirit boss":"Изъязвлённый древесный дух","valiant gargoyle":"Отважная горгулья","valiant gargoyle (twinblade)":"Отважная горгулья с парным клинком","valiant gargoyles":"Отважная горгулья и Отважная горгулья с парным клинком","wormface boss":"Червемордый"};
const ruArenaLocations={"abandoned cave":"Заброшенная пещера","abyssal woods - forsaken graveyard, darklight catacombs exit":"Лес бездны — Забытое кладбище, Выход: Сумрачные катакомбы","academy crystal cave":"Кристальная пещера академии","academy of raya lucaria":"Академия Райи Лукарии","ainsel river":"Река Ансель","ainsel river - boss":"Река Ансель — Арена босса","altus plateau - abandoned coffin, ruin-strewn precipice exit":"Плато Альтус — Одинокий гроб, Выход: Усыпанный руинами обрыв","altus plateau - altus highway junction":"Плато Альтус — Распутье тракта Альтуса","altus plateau - bower of bounty, writheblood ruins":"Плато Альтус — Чаща плодородия, Кровавые руины","altus plateau - erdtree-gazing hill, lux ruins":"Плато Альтус — Холм с видом на Древо Эрд, Руины Люкса","altus plateau - forest-spanning greatbridge, st. trina's hideaway, sainted hero's grave entrance":"Плато Альтус — Великий мост, пересекающий лес, Убежище св. Трины, Вход: Могила героя-святого","altus plateau - golden lineage evergaol":"Плато Альтус — Узилище золотой династии","altus plateau - rampartside path, altus tunnel entrance":"Плато Альтус — Тропа со стороны бастиона, Вход: Туннель Альтуса","altus plateau - shaded castle":"Плато Альтус — Сумрачный замок","altus plateau - south of tree sentinel duo":"Плато Альтус — К югу от двух Стражей Древа","altus plateau - tree sentinel duo, perfumer's grotto entrance":"Плато Альтус — Два Стража Древа, Вход: Грот парфюмера","altus plateau - windmill heights":"Плато Альтус — Высоты ветряной мельницы","altus plateau - woodfolk ruins, minor erdtree":"Плато Альтус — Руины лесного народа, Малое Древо Эрд","altus plateau - wyndham ruins, wyndham catacombs entrance":"Плато Альтус — Руины Виндхэма, Вход: Катакомбы Виндхэма","altus tunnel":"Туннель Альтуса","ancient ruins of rauh - divine beast pantheon":"Руины древней обители Рауха — Пантеон священного зверя","ancient ruins of rauh - south church of the bud, sealing tree":"Руины древней обители Рауха — Юг храма Цветочных бутонов, Запечатывающее дерево","auriza hero's grave":"Могила героя Аурицы","auriza side tomb":"Боковая гробница Аурицы","bellum highway - east raya lucaria gate":"Тракт Беллума — Восточные ворота Райи Лукарии","bellum highway - frenzied flame village, minor erdtree":"Тракт Беллума — Деревня Яростного Пламени, Малое Древо Эрд","belurat gaol":"Тюрьма в Белурате","belurat, tower settlement":"Белурат, поселение у башни","black knife catacombs":"Катакомбы Чёрного ножа","bonny gaol":"Тюрьма в Бонни","caelid - caelem ruins, forsaken ruins, minor erdtree, minor erdtree catacombs entrance":"Звёздные пустоши — Руины Калема, Отверженные руины, Малое Древо Эрд, Вход: Катакомбы малого Древа Эрд","caelid - caelid highway south":"Звёздные пустоши — Южный тракт Звёздных пустошей","caelid - deep siofra well; greyoll's dragonbarrow - dragonbarrow west":"Звёздные пустоши — Глубины реки Сиофра; Драконий курган Грейолл — Запад Драконьего кургана","caelid - east aeonia swamp":"Звёздные пустоши — Восток болота Эония","caelid - redmane castle":"Звёздные пустоши — Замок Рыжей Гривы","caelid - southern aeonia swamp bank":"Звёздные пустоши — Южная отмель болота Эония","caelid - west sellia, sellia crystal tunnel entrance":"Звёздные пустоши — Запад Селлии, Вход: Кристальный туннель Селлии","caelid catacombs":"Катакомбы Звёздных пустошей","capital outskirts - capital rampart, auriza side tomb entrance":"Окраины столицы — Бастион столицы, Вход: Боковая гробница Аурицы","capital outskirts - minor erdtree":"Окраины столицы — Малое Древо Эрд","capital outskirts - northeast outer wall battleground, hermit merchant's shack":"Окраины столицы — Северо-восток поля битвы за внешней стеной, Лачуга торговца-отшельника","cave of the forlorn":"Пещера забытых","cerulean coast - demi-human beach, ravine north":"Лазурное побережье — Побережье полулюдей, Север ущелья","cerulean coast - dragon area, beach-facing coffin":"Лазурное побережье — Место обитания дракона, Гроб у побережья","cerulean coast - southern nameless mausoleum, far southwest coast":"Лазурное побережье — Безымянный южный мавзолей, Дальнее юго-западное побережье","chapel of anticipation":"Часовня ожидания","charo's hidden grave - south central lake":"Тайная могила Харо — Южная часть центрального озера","cliffbottom catacombs":"Катакомбы под утёсом","coastal cave":"Прибрежная пещера","consecrated snowfield - ordina, liturgical town":"Священное заснеженное поле — Ордина, литургический город","consecrated snowfield catacombs":"Катакомбы под священным полем","crumbling farum azula":"Разрушающийся Фарум-Азула","deathtouched catacombs":"Помертвелые катакомбы","deeproot depths":"Низовье Глубокого Корня","divine tower of caelid":"Священная башня Звёздных пустошей","divine tower of east altus":"Священная башня Восточного Альтуса","divine tower of west altus":"Священная башня Западного Альтуса","dragon's pit":"Драконья яма","dragonbarrow cave":"Пещера Драконьего кургана","earthbore cave":"Подземная пещера","enir-ilim":"Энир-Илим","finger birthing grounds":"Земли новорожденных Пальцев","fog rift catacombs":"Катакомбы туманного разлома","foot of the jagged peak - drake lake":"Подножие зубатой горы — Озеро драконов","foot of the jagged peak - foot of the jagged peak, drake duo area":"Подножие зубатой горы — Подножие зубатой горы, Место обитания двух драконов","gael tunnel":"Туннель Гаэля","gaol cave":"Тюремная пещера","gelmir hero's grave":"Могила героя Гельмира","giant-conquering hero's grave":"Могила героя, победителя великанов","giants' mountaintop catacombs":"Катакомбы гиганта на вершине горы","gravesite plain - dragon lake, belurat gaol entrance":"Равнина Надгробий — Озеро дракона, Вход: Тюрьма в Белурате","gravesite plain - east castle ensis":"Равнина Надгробий — Восток замка Энсис","gravesite plain - north fog rift fort":"Равнина Надгробий — Север форта в туманном разломе","gravesite plain - northern nameless mausoleum":"Равнина Надгробий — Безымянный северный мавзолей","gravesite plain - western nameless mausoleum, east of prospect town, west of scorched ruins":"Равнина Надгробий — Безымянный западный мавзолей, К востоку от Проспектного города, К западу от Обугленных руин","greyoll's dragonbarrow - bestial sanctum":"Драконий курган Грейолл — Звериное прибежище","greyoll's dragonbarrow - isolated merchant's shack":"Драконий курган Грейолл — Лачуга торговца-затворника","greyoll's dragonbarrow - minor erdtree, dragonbarrow cave entrance":"Драконий курган Грейолл — Малое Древо Эрд, Вход: Пещера Драконьего кургана","greyoll's dragonbarrow - southeast farum greatbridge, lenne's rise":"Драконий курган Грейолл — Юго-восток Великого моста Фарума, Башня Ленне","groveside cave":"Лесная пещера","hidden path to the haligtree":"Тайный путь к Святому Древу","highroad cave":"Пещера под дорогой","impaler's catacombs":"Катакомбы Колосажателя","jagged peak - jagged peak summit, bayle arena":"Зубатая гора — Вершина зубатой горы, Арена Бейла","jagged peak - senessax lake":"Зубатая гора — Озеро Сенессакса","lake of rot":"Озеро Гнили","lakeside crystal cave":"Кристальная береговая пещера","lamenter's gaol":"Тюрьма плакальщика","leyndell, ashen capital":"Лейнделл, столица пепла","leyndell, royal capital":"Лейнделл, столица королевства","limgrave - agheel lake north, murkwater cave entrance":"Замогилье — Северный берег озера, Вход: Грязная пещера","limgrave - agheel lake south, forlorn hound evergaol":"Замогилье — Южный берег озера, Узилище одинокой ищейки","limgrave - agheel lake, dragon-burnt ruins":"Замогилье — Озеро Эгхила, Сожжённые руины","limgrave - church of elleh, stranded graveyard exit":"Замогилье — Храм Элле, Выход: Плавучее кладбище","limgrave - gatefront, stormhill evergaol, groveside cave entrance, limgrave tunnels entrance":"Замогилье — Близ ворот, Узилище на Грозовом холме, Вход: Лесная пещера, Вход: Туннель Замогилья","limgrave - summonwater village":"Замогилье — Деревня у вод призыва","limgrave - waypoint ruins":"Замогилье — Руины поселения","limgrave tunnels":"Туннель Замогилья","liurnia of the lakes - behind caria manor, royal grave evergaol, part of ravine":"Озёрная Лиурния — Позади поместья Карии, Узилище королевской могилы, Часть ущелья","liurnia of the lakes - caria manor":"Озёрная Лиурния — Поместье Карии","liurnia of the lakes - church of vows":"Озёрная Лиурния — Храм клятв","liurnia of the lakes - cuckoo's evergaol, west of meeting place":"Озёрная Лиурния — Узилище Кукушки, К западу от места встречи","liurnia of the lakes - gate town northwest":"Озёрная Лиурния — Северо-запад предместья","liurnia of the lakes - jarburg, divine tower of liurnia entrance":"Озёрная Лиурния — Кувшинград, Вход: Священная башня Лиурнии","liurnia of the lakes - laskyar ruins, malefactor's evergaol":"Озёрная Лиурния — Руины Ласкьяра, Узилище лиходея","liurnia of the lakes - liurnia highway far north":"Озёрная Лиурния — Крайний север тракта Лиурнии","liurnia of the lakes - meeting place, academy crystal cave entrance":"Озёрная Лиурния — Место встречи, Вход: Кристальная пещера академии","liurnia of the lakes - minor erdtree, road's end catacombs entrance":"Озёрная Лиурния — Малое Древо Эрд, Вход: Катакомбы у тупика","liurnia of the lakes - northern liurnia lake shore, kingsrealm ruins":"Озёрная Лиурния — Северный берег озера Лиурнии, Руины королевских владений","liurnia of the lakes - ranni's rise, seluvis's rise":"Озёрная Лиурния — Башня Ренни, Башня Селувиса","liurnia of the lakes - scenic isle, laskyar ruins":"Озёрная Лиурния — Живописный остров, Руины Ласкьяра","liurnia of the lakes - west albinauric village":"Озёрная Лиурния — Запад деревни альбиноров","midra's manse":"Поместье Мидры","minor erdtree catacombs":"Катакомбы малого Древа Эрд","miquella's haligtree":"Святое Древо Микеллы","miquella's haligtree - elphael":"Святое Древо Микеллы — Эльфаэль","mohgwyn palace":"Дворец Могвинов","moonlight altar - moonfolk ruins":"Алтарь лунного света — Руины лунного народа","moonlight altar - ringleader's evergaol":"Алтарь лунного света — Узилище главаря","morne tunnel":"Туннель Морна","mountaintops of the giants - before grand lift of rold":"Вершины великанов — Перед Большим подъёмником Рольда","mountaintops of the giants - forbidden lands midway":"Вершины великанов — Центр Запретных земель","mountaintops of the giants - shack of the lofty; consecrated snowfield - minor erdtree, albinauric rise, cave of the forlorn entrance":"Вершины великанов — Лачуга гигантов; Священное заснеженное поле — Малое Древо Эрд, Альбинорская башня, Вход: Пещера забытых","mountaintops of the giants - south castle sol, snow valley ruins overlook":"Вершины великанов — Юг замка Сол, Возвышение у руин снежной долины","mountaintops of the giants - southwest freezing lake, lord contender's evergaol, spiritcaller cave entrance":"Вершины великанов — Юго-запад Ледяного озера, Узилище соперника владыки, Вход: Пещера призывателя душ","mountaintops of the giants - west of castle sol; consecrated snowfield - north of minor erdtree":"Вершины великанов — К западу от замка Сол; Священное заснеженное поле — К северу от малого Древа Эрд","mountaintops of the giants - whiteridge road, minor erdtree":"Вершины великанов — Дорога белой гряды, Малое Древо Эрд","mt. gelmir - minor erdtree, seethewater cave entrance":"Вулкан Гельмир — Малое Древо Эрд, Вход: Пещера Кипящей реки","mt. gelmir - ninth mt. gelmir campsite, road of iniquity, volcano manor entrance":"Вулкан Гельмир — Девятый лагерь вулкана Гельмир, Дорога беззакония, Вход: Вулканово поместье","mt. gelmir - primeval sorcerer azur, gelmir hero's grave entrance":"Вулкан Гельмир — Первородный чародей Азур, Вход: Могила героя Гельмира","mt. gelmir - seethewater terminus":"Вулкан Гельмир — Конец Кипящей реки","murkwater catacombs":"Грязные катакомбы","nokron":"Нокрон, Вечный город","nokron, eternal city - boss":"Нокрон, Вечный город — Арена босса","northeast mountaintops":"Северо-восток Вершин великанов","old altus tunnel":"Старый туннель Альтуса","perfumer's grotto":"Грот парфюмера","rauh base - west scorpion river":"Прибежище Рауха — Запад Скорпионовой реки","raya lucaria crystal tunnel":"Кристальный туннель Райи Лукарии","rivermouth cave":"Пещера у речного устья","road's end catacombs":"Катакомбы у тупика","ruin-strewn precipice":"Усыпанный руинами обрыв","sage's cave":"Пещера мудреца","sainted hero's grave":"Могила героя-святого","scadu altus - cathedral of manus metyr":"Теневой Альтус — Собор Манус Метир","scadu altus - eastern nameless mausoleum, hippo duo pond":"Теневой Альтус — Безымянный восточный мавзолей, Пруд двух бегемотов","scadu altus - moorth highway camp, south bear woods":"Теневой Альтус — Лагерь на тракте Мурта, Юг медвежьего леса","scadu altus - moorth highway south, fort of reprimand":"Теневой Альтус — Тракт Мурта, юг, Форт порицания","scadu altus - moorth ruins, bonny village west entrance":"Теневой Альтус — Руины Мурта, Западный вход в деревню Бонни","scaduview - fingerstone hill crater":"Вид на Древо Упадка — Кратер холма каменных пальцев","scaduview - north hinterland":"Вид на Древо Упадка — Север Внутренних земель","scaduview - south hinterland":"Вид на Древо Упадка — Юг Внутренних земель","scaduview - south scadutree base, lower shadow keep exit":"Вид на Древо Упадка — Юг привала у Древа Упадка, Нижний выход из Пристанища Теней","scaduview - specimen storehouse exit, commander gaius' arena":"Вид на Древо Упадка — Выход: Хранилище образцов, Арена командующего Гая","scorpion river catacombs":"Катакомбы под Скорпионовой рекой","seethewater cave":"Пещера Кипящей реки","sellia crystal tunnel":"Кристальный туннель Селлии","sellia hideaway":"Убежище в Селлии","shadow keep":"Пристанище Теней","siofra river":"Река Сиофра","siofra river - boss":"Река Сиофра — Арена босса","southeast caelid":"Юго-восток Звёздных пустошей","southeast mountaintops":"Юго-восток Вершин великанов","southwest mountaintops":"Юго-запад Вершин великанов","specimen storehouse - shadow tower":"Хранилище образцов — Башня Теней","spiritcaller cave":"Пещера призывателя душ","stillwater cave":"Пещера тихого омута","stone coffin fissure":"Разлом в каменном саркофаге","stone platform":"Каменная платформа","stormfoot catacombs":"Катакомбы под скалой","stormhill - warmaster's shack, stormgate":"Грозовой холм — Лачуга воителя, Грозовые врата","stormveil castle":"Замок Грозовой Завесы","stranded graveyard":"Плавучее кладбище","subterranean shunning-grounds":"Подземелье отчуждения","tombsward catacombs":"Ведущие в гробницу катакомбы","tombsward cave":"Ведущая к гробнице пещера","unsightly catacombs":"Отвратительные катакомбы","volcano cave":"Вулканическая пещера","volcano manor":"Вулканово поместье","war-dead catacombs":"Катакомбы мёртвых воинов","weeping peninsula - castle morne approach north":"Плачущий полуостров — Северный подход к замку Морн","weeping peninsula - minor erdtree, tombsward catacombs entrance, morne tunnel entrance":"Плачущий полуостров — Малое Древо Эрд, Вход: Ведущие в гробницу катакомбы, Вход: Туннель Морна","weeping peninsula - morne moangrave":"Плачущий полуостров — Воющая могила Морна","weeping peninsula - tombsward; weeping evergaol; tombsward cave entrance":"Плачущий полуостров — На пути к гробнице; Плачущее узилище; Вход: Ведущая к гробнице пещера","wyndham catacombs":"Катакомбы Виндхэма","yelough anix tunnel":"Туннель жёлтого аникса"};
function localizationKey(n){return String(n||"").replaceAll("’", "\u0027").trim().replace(/\s+/g," ").toLowerCase()}
function displayName(n){if(!n)return tr("Неизвестно","Unknown");return english?n:(ruBossNames[localizationKey(n)]||ruArenaLocations[localizationKey(n)]||ruNames[n]||n)}
function locationName(n){if(!n)return "";return english?n:(ruArenaLocations[localizationKey(n)]||ruBossNames[localizationKey(n)]||n)}
function localize(){if(overlay)return;document.documentElement.lang=english?'en':'ru';for(const a of document.querySelectorAll('.er-obs-links a, #timerLink')){const u=new URL(a.href,location.href);u.searchParams.delete('lang');a.href=u.pathname+u.search;}document.querySelectorAll('[data-ru]').forEach(x=>{x.textContent=english?x.dataset.en:x.dataset.ru});$('lang').value=english?'en':'ru';$('searchBoss').placeholder=tr('Поиск босса / арены...','Find boss / arena...')}
function createCard(c,s){
 const active=!!c.active&&!connectionLost;const b=document.createElement('button');b.className='er-card'+(c.won?' won':'')+(active?' active':'');b.dataset.id=c.id;
 const canon=s.source==='vanilla'&&c.main&&!c.active&&!c.phaseOrdinal?canonicalMain[c.id]:null;const name=canon?displayName(canon.en):c.displayName?displayName(c.displayName):tr('Арена: ','Arena: ')+displayName(c.arena||'');
 const frame=document.createElement('div');frame.className='er-art';if(c.display||canon){frame.append(img(canon?.code||c.display,c,true))}else{const art=document.createElement('div');art.className='unknown-art';art.textContent='?';frame.append(art)}b.append(frame)
 const label=document.createElement('span');label.className='card-name';label.textContent=name;b.append(label);
 const loc=document.createElement('span');loc.className='arena-location';loc.textContent=locationName(c.location)||displayName(c.arena);b.append(loc);
 if(c.won||active){const mark=document.createElement('span');mark.className='status-mark';mark.textContent=c.won?'✓':'◆';b.append(mark)}
 if(c.phaseCount>1){const mark=document.createElement('span');mark.className='phase-mark';mark.textContent=c.phaseSpan>1&&c.distinctPortraits===1?String(c.phaseSpan)+' '+tr('фазы','phases'):c.distinctPortraits>1?(['I','II','III','IV','V'][c.phaseOrdinal-1]||String(c.phaseOrdinal)):c.phaseCount+' '+tr('фазы','phases');b.append(mark)}
 b.title=[name,c.variant?locationName(c.sourceLocation||c.arena):'',locationName(c.location),c.verifiedFlag?'':tr('Флаг ещё не подтверждён','Flag not confirmed')].filter(Boolean).join(' · ');
 b.onclick=()=>{const q=c.won?tr('Снять отметку победы?','Remove victory mark?'):tr('Отметить арену побеждённой вручную?','Mark this arena defeated manually?');if(confirm(q))request('mark',String(c.id)+':'+(c.won?'0':'1'))};return b
}
function createPhaseCards(c,s){
 const phases=observedPhases(c);
 if(!phases.length)return [createCard(c,s)];
 if(phases.length===1&&c.phaseCount<=1)return [createCard(c,s)];
 return groupPhaseEntries(c,phases).map(p=>createCard({...p,phaseCount:Math.max(c.phaseCount,phases.length)},s));
}
function roster(s){
 if(!s.catalog)return;
 const cards=s.catalog.filter(c=>filterDlc||c.region!=='dlc');
 const key=JSON.stringify([s.run,s.source,s.mode,english,region,filterDlc,$('searchBoss').value,cards.map(c=>[c.id,c.display,c.won,c.active,c.displayName,c.sourceId,c.arena,c.location,c.variant,c.main,observedPhases(c)])]);if(key===catalogKey)return;catalogKey=key;
 const isMain=s.mode==='main';$('gridMain').hidden=!isMain;$('gridAll').hidden=isMain;$('regionList').hidden=isMain;
 if(isMain){
  $('gridMain').replaceChildren();for(const dlc of [false,true]){
   if(dlc&&!filterDlc)continue;const list=cards.filter(c=>c.main&&(c.region==='dlc')===dlc).sort((a,b)=>(mainOrder.includes(a.id)?mainOrder.indexOf(a.id):100+a.id)-(mainOrder.includes(b.id)?mainOrder.indexOf(b.id):100+b.id));
   const sec=document.createElement('section');sec.className='er-section '+(dlc?'dlc':'base');const h=document.createElement('h3');h.textContent=dlc?tr('Царство Теней','Realm of Shadow'):tr('Междуземье','Lands Between');const total=document.createElement('small');total.textContent=list.filter(c=>c.won).length+' / '+list.length;h.append(total);const grid=document.createElement('div');grid.className='er-cards';grid.append(...list.flatMap(c=>createPhaseCards(c,s)));sec.append(h,grid);$('gridMain').append(sec)
  }
 }else{
  if(region==='dlc'&&!filterDlc)region='all';const side=$('regionList');side.replaceChildren();const h=document.createElement('h3');h.textContent=tr('Регионы','Regions');side.append(h);
  for(const [id,ru,en] of regions){const list=cards.filter(c=>id==='all'||c.region===id);if(!list.length)continue;const b=document.createElement('button');b.className='er-region'+(region===id?' active':'')+(id==='dlc'?' dlc':'');const name=document.createElement('span');name.textContent=english?en:ru;const count=document.createElement('span');count.textContent=list.filter(c=>c.won).length+'/'+list.length;b.append(name,count);b.onclick=()=>{region=id;catalogKey='';roster(s)};side.append(b)}
  if(region==='dlc'&&!filterDlc)region='all';
  const label=regions.find(x=>x[0]===region)||regions[0];$('regionTitle').textContent=english?label[2]:label[1];
  const q=$('searchBoss').value.trim().toLowerCase();
  const list=cards.filter(c=>(region==='all'||c.region===region)&&(!q||[c.arena,c.location,locationName(c.location),c.sourceLocation,locationName(c.sourceLocation),c.displayName,displayName(c.displayName),displayName(c.arena),...observedPhases(c).flatMap(p=>[p.name,displayName(p.name)])].some(x=>x?.toLowerCase().includes(q))));
  const sc=document.createElement('small');sc.textContent=list.filter(c=>c.won).length+' / '+list.length;$('regionTitle').append(sc);$('regionCards').replaceChildren(...list.flatMap(c=>createPhaseCards(c,s)))
 }
}
function discovery(s){
 const entries=phaseEntries(s),desired=entries.length+(hasNextArena(s)?1:0);
 const key=JSON.stringify([s.run,s.source,s.seed,english,entries.map(c=>[c.phaseKey,c.display,c.displayName,c.sourceId,c.arena,c.won,c.active]),desired]);if($('dashboardRow').dataset.key===key)return;$('dashboardRow').dataset.key=key;
 const row=$('dashboardRow');row.replaceChildren();for(let i=0;i<desired;i++){if(i){const a=document.createElement('div');a.className='arrow'+(entries[i]?' open':'');a.innerHTML=rune;for(const g of a.querySelectorAll('linearGradient')){const old=g.id;g.id=old+'dash'+i;a.querySelectorAll('[fill],[stroke]').forEach(x=>{for(const k of ['fill','stroke'])if(x.getAttribute(k)==='url(#'+old+')')x.setAttribute(k,'url(#'+g.id+')')})}row.append(a)}const c=entries[i],box=document.createElement('div');box.className='slot'+(c?.active?' active':'')+(c?.won?' won':'');setPhaseBadge(box,c);box.title=[c?.displayName?displayName(c.displayName):'',c?.variant?locationName(c.arena):''].filter(Boolean).join(' · ')||tr('Неизвестно','Unknown');if(c?.display){box.append(img(c.display,c))}else box.textContent='?';if(c?.won){const check=document.createElement('span');check.className='check';check.textContent='✓';box.append(check)}row.append(box)}
}
function lastVisibleWin(s){return s.current?.won?s.current:[...(s.slots||[])].reverse().find(c=>c.won)}

/* Dashboard-only pixel-exact progress. 26 reference positions mean DS3's
   25 blocks have exactly the same dimensions and spacing as DS1/ER.
   All drawing coordinates are whole physical/device pixels. */
let exactMeterModel=null,exactMeterFrame=0,exactMeterObservers=false,exactMeterDprWatch=null;
function exactMeterGeometry(pixelWidth,pixelHeight,cssWidth,dpr,total,wins){
 const budget=Math.max(1,Math.min(pixelWidth,Math.floor(cssWidth*dpr+1e-7)-1));
 const reference=Math.min(total>26&&total<=44?total:26,budget),count=Math.min(reference,Math.max(0,total));
 if(count===0)return {count:0,segments:[],width:pixelWidth,height:pixelHeight,gap:0,block:0};
 const desiredGap=Math.max(1,Math.round(2*dpr));
 const gap=reference>1?Math.max(0,Math.min(desiredGap,Math.floor((budget-reference)/(reference-1)))):0;
 const block=Math.max(1,Math.floor((budget-gap*(reference-1))/reference));
 const full=reference*block+(reference-1)*gap;
 const left=Math.max(0,Math.floor((pixelWidth-full)/2));
 const progress=total?Math.max(0,Math.min(count,wins/total*count)):0;
 const segments=Array.from({length:count},(_,i)=>{const fraction=Math.max(0,Math.min(1,progress-i));const filled=fraction<=0?0:fraction>=1?block:block>1?Math.max(1,Math.min(block-1,Math.round(block*fraction))):Math.round(block*fraction);return {x:left+i*(block+gap),width:block,filled}});
 return {count,segments,width:pixelWidth,height:pixelHeight,gap,block};
}
function exactMeterScoreSize(score,total,wins){
 if(!score)return;
 const css=getComputedStyle(score),ceiling=parseFloat(css.getPropertyValue('--eps-score-ceiling'))||48;
 const available=score.clientWidth,digits=Math.max(2,String(total).length,String(wins).length);
 if(!(available>0))return;
 const key=[available,ceiling,digits,css.fontFamily,css.fontWeight,css.fontStyle].join('|');
 if(score.dataset.epsFitKey===key)return;
 const measure=document.createElement('span');measure.className='eps-score-measure';measure.style.fontSize=ceiling+'px';
 score.append(measure);
 let widest=0;
 for(let digit=0;digit<10;digit++){
  const group=String(digit).repeat(digits);
  measure.textContent=group+' / '+group;
  widest=Math.max(widest,measure.getBoundingClientRect().width);
 }
 measure.remove();
 if(widest>0){
  const fit=Math.max(1,Math.floor(Math.min(ceiling,ceiling*(available-1)/widest)*100)/100);
  score.style.setProperty('--eps-score-fit',fit+'px');
  score.dataset.epsFitKey=key;
 }
}
function epsFitDeathCount(){
 const el=$('deaths');if(!el||!el.clientWidth)return;
 el.style.removeProperty('font-size');const available=el.clientWidth,base=parseFloat(getComputedStyle(el).fontSize);if(!(base>0))return;
 const range=document.createRange();range.selectNodeContents(el);const width=range.getBoundingClientRect().width;
 if(width>available-1)el.style.fontSize=Math.max(1,Math.floor(base*(available-1)/width*100)/100)+'px';
}
function paintExactMeter(){
 exactMeterFrame=0;epsFitDeathCount();
 if(!exactMeterModel)return;
 const {meter,canvas,total,wins,score}=exactMeterModel;
 if(!meter.isConnected)return;
 exactMeterScoreSize(score,total,wins);
 const rect=meter.getBoundingClientRect();
 if(!(rect.width>0&&rect.height>0))return;
 const vv=window.visualViewport,dpr=(window.devicePixelRatio||1)*(vv?.scale||1);
 const x=(rect.left-(vv?.offsetLeft||0))*dpr,y=(rect.top-(vv?.offsetTop||0))*dpr;
 const left=Math.ceil(x-1e-7),top=Math.ceil(y-1e-7),right=Math.floor(x+rect.width*dpr+1e-7),bottom=Math.floor(y+rect.height*dpr+1e-7);
 const availableWidth=Math.max(1,right-left),height=Math.max(1,bottom-top);
 // Chromium may rasterize a fractional CSS canvas width to the next CSS
 // pixel before device scaling (e.g. 123.5px at DPR 2), duplicating one
 // physical pixel halfway across. Restrict the horizontal bitmap to an
 // exactly representable whole CSS width at ordinary rational browser DPRs.
 let width=availableWidth;
 if(Number.isInteger(dpr)&&dpr>=2){const candidate=Math.floor(availableWidth/dpr)*dpr;if(candidate>0)width=candidate}
 const startX=left+Math.floor((availableWidth-width)/2);
 const geometry=exactMeterGeometry(width,height,rect.width,dpr,total,wins);
 const css=getComputedStyle(meter),track=css.getPropertyValue('--eps-meter-track').trim()||'#7a7262a0',fill=css.getPropertyValue('--eps-meter-fill').trim()||'#e8bc69';
 const offsetX=(startX-x)/dpr,offsetY=(top-y)/dpr;
 const key=JSON.stringify([total,wins,width,height,geometry.block,geometry.gap,track,fill,dpr,Math.round(offsetX*10000),Math.round(offsetY*10000)]);
 if(canvas.dataset.epsDrawKey===key)return;
 canvas.width=width;canvas.height=height;
 canvas.style.left=offsetX+'px';canvas.style.top=offsetY+'px';canvas.style.width=width/dpr+'px';canvas.style.height=height/dpr+'px';
 const ctx=canvas.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.clearRect(0,0,width,height);
 ctx.fillStyle=track;for(const seg of geometry.segments)ctx.fillRect(seg.x,0,seg.width,height);
 ctx.fillStyle=fill;for(const seg of geometry.segments)if(seg.filled>0)ctx.fillRect(seg.x,0,seg.filled,height);
 canvas.dataset.epsDrawKey=key;
 canvas.dataset.segmentCount=String(geometry.count);canvas.dataset.segmentWidth=String(geometry.block);canvas.dataset.segmentGap=String(geometry.gap);
}
function scheduleExactMeter(){if(!exactMeterFrame)exactMeterFrame=requestAnimationFrame(paintExactMeter)}
function watchExactMeterDpr(){
 if(!window.matchMedia)return;
 if(exactMeterDprWatch)exactMeterDprWatch.removeEventListener('change',exactMeterDprChanged);
 exactMeterDprWatch=matchMedia('(resolution: '+(window.devicePixelRatio||1)+'dppx)');
 exactMeterDprWatch.addEventListener('change',exactMeterDprChanged,{once:true});
}
function exactMeterDprChanged(){watchExactMeterDpr();scheduleExactMeter()}
function renderExactMeter(total,wins){
 const meter=document.getElementById('meter');
 if(!meter)return;
 const score=document.getElementById('score')||document.getElementById('wins');
 if(!exactMeterModel||exactMeterModel.meter!==meter){
  const canvas=document.createElement('canvas');canvas.setAttribute('aria-hidden','true');
  meter.classList.add('eps-exact-meter');meter.replaceChildren(canvas);
  exactMeterModel={meter,canvas,total:0,wins:0,score};
 }
 exactMeterModel.total=Math.max(0,Math.trunc(Number(total)||0));exactMeterModel.wins=Math.max(0,Math.trunc(Number(wins)||0));
 if(!exactMeterObservers){
  exactMeterObservers=true;
  if(window.ResizeObserver){const observer=new ResizeObserver(scheduleExactMeter);observer.observe(meter);if(score)observer.observe(score)}
  window.addEventListener('resize',scheduleExactMeter,{passive:true});window.addEventListener('scroll',scheduleExactMeter,{passive:true,capture:true});
  window.visualViewport?.addEventListener('resize',scheduleExactMeter,{passive:true});window.visualViewport?.addEventListener('scroll',scheduleExactMeter,{passive:true});
  watchExactMeterDpr();
  document.fonts?.ready.then(()=>{if(score)delete score.dataset.epsFitKey;scheduleExactMeter()});
 }
 // Paint immediately during a dashboard update; resize/zoom/scroll repaint
 // on the next animation frame, without repainting unchanged state.
 paintExactMeter();
}

function counters(s){
 const random=s.source==='random';
 const valid=Number.isFinite(s.mainTotal)&&Number.isFinite(s.mainWins)&&Number.isFinite(s.allTotal)&&Number.isFinite(s.allWins);
 return {dual:random&&valid,mainTotal:random&&valid?s.mainTotal:s.total,mainWins:random&&valid?s.mainWins:s.wins,allTotal:valid?s.allTotal:s.total,allWins:valid?s.allWins:s.wins};
}
function scoreText(n,total){return String(n||0).padStart(2,'0')+' / '+total}
// Exact localized backend status values; leave unknown/detailed errors unchanged.
const erStatusEn=new Map([
 ["Ожидание игры","Waiting for game"],
 ["Ожидание офлайн-игры","Waiting for offline game"],
 ["Ожидание подтверждённого персонажа","Waiting for confirmed character"],
 ["Игра закрыта; ожидаю перезапуска","Game closed; waiting for restart"],
 ["Игра загружается / нет данных","Game loading / no data"],
 ["Изменился игровой мир; проверяю заново","Game world changed; checking again"],
 ["Загружаю последний сид…","Loading latest seed…"],
 ["Переключаю режим…","Switching mode…"],
 ["Автосчёт выключен","Auto tracking off"],
 ["Трекер выключен","Tracker stopped"],
 ["Новый сид загружен; перезапусти игру (трекер закрывать не нужно)","New seed loaded; restart the game (leave the tracker open)"],
 ["Полоски босса недоступны; счётчик смертей активен","Boss gauges unavailable; death counter active"],
 ["Старый прогресс явно импортирован; оригинал сохранён","Legacy progress imported; original preserved"],
 ["Выбери персонажа и цикл; непривязанный прогресс только для просмотра","Choose character and journey; unassigned progress is read-only"],
 ["Не удалось сохранить прогресс","Could not save progress"],
 ["Не удалось сохранить счётчик смертей","Could not save death counter"]
]);
function localizedTrackerStatus(value){return english?(erStatusEn.get(value)??value):value}

function dashboardRender(s){
 latestDashboard=s;updatePhaseHistory(s);const counts=counters(s);
 const focus=s.current?.active?s.current:(s.trailFocus||s.current);const active=!!focus?.active,won=!!focus?.won,source=s.source||'random',autoOff=s.trackerStatus.includes('выключен'),status=s.connected?tr('Автосчёт активен','Auto tracking active'):localizedTrackerStatus(s.trackerStatus);
 $('topStatus').textContent=status;$('topStatus').parentElement.classList.toggle('connected',s.connected);$('topInfo').textContent=autoOff?tr('Нажмите «Автосчёт Windows», затем переключитесь в игру.','Click Windows auto tracking, then switch to the game.'):tr('Автосчёт активен · чтение памяти игры','Auto tracking active · game memory');
 $('subtitle').textContent=(source==='vanilla'?tr('Обычная игра','Vanilla'):tr('Рандомайзер · Сид ','Randomizer · Seed ')+s.seed)+' / '+tr('Зачёт ','Progress ')+scoreText(counts.mainWins,counts.mainTotal);
 $('sourceVanilla').classList.toggle('gold',source==='vanilla');$('sourceRandom').classList.toggle('gold',source==='random');$('reloadSeed').disabled=source==='vanilla';
 $('heroName').textContent=focus?displayName(focus.displayName):tr('Междуземье','Lands Between');$('heroTag').textContent=active?tr('СЕЙЧАС В БОЮ','IN BATTLE'):won?tr('ПОБЕЖДЁН','DEFEATED'):'ELDEN RING';$('heroStatus').textContent=active?tr('Обнаружена активная полоса здоровья','Active boss gauge detected'):won?tr('Последняя победа','Last victory'):focus?tr('Встреча открыта','Encounter discovered'):tr('Нет активного боя','No active battle');$('heroIcon').parentElement.classList.toggle('fighting',active);
 const visual=currentVisual({current:focus});portrait($('heroIcon'),visual?.display,active,visual);$('bossMetricLabel').textContent=counts.dual?tr('ОСНОВНЫЕ БОССЫ','MAJOR BOSSES'):s.arenaMode?tr('АРЕНЫ','ARENAS'):tr('БОССЫ','BOSSES');$('allProgress').hidden=!counts.dual;$('allProgressLabel').textContent=tr('ВСЕ ВСТРЕЧИ','ALL ENCOUNTERS');$('allWins').textContent=scoreText(counts.allWins,counts.allTotal);$('wins').textContent=scoreText(counts.mainWins,counts.mainTotal);renderExactMeter(counts.mainTotal,counts.mainWins);$('deaths').textContent=s.deaths;epsFitDeathCount();$('deathMetric').hidden=!s.showDeaths;$('showDeath').checked=s.showDeaths;$('markWin').disabled=!s.current||!!s.current.won||focus?.id!==s.current.id;const undo=lastVisibleWin(s);$('undoWin').disabled=!undo;$('undoWin').title=undo?displayName(undo.displayName):tr('Нет недавних побед для отмены','No recent victories to undo');
 $('auto').textContent=autoOff?tr('Автосчёт Windows','Windows auto tracking'):tr('Остановить автосчёт','Stop auto tracking');$('auto').classList.toggle('gold',!autoOff);const flagTotal=s.catalog?.length||0,flagKnown=s.catalog?.filter(c=>c.verifiedFlag).length||0;$('flagInfo').textContent=tr('Арены с известным флагом: ','Arenas with known flags: ')+flagKnown+' / '+flagTotal+' · '+status;
 $('modeMain').textContent=tr('Главные боссы · ','Main bosses · ')+(counts.dual?counts.mainTotal:26);$('modeMain').classList.toggle('gold',s.mode==='main');$('modeAll').classList.toggle('gold',s.mode==='all');$('pathHint').textContent=s.mode==='main'?(counts.dual?tr('Основные арены рандомайзера · без дублей фаз','Randomizer major arenas · one victory per arena'):tr('Воспоминания + Бейл · без дублей фаз','Remembrances + Bayle · one victory per arena')):tr('Одна арена = одна победа · повторяющиеся боссы отдельно','Each arena counts once · repeat bosses separate');
 roster(s);discovery(s);
 if(connectionLost)epsErDisconnected();
 if(embedded&&!readyPosted){
  readyPosted=true;
  const imgs=[...document.querySelectorAll('#heroIcon img,#rosterContent img,#dashboardRow img')].filter(i=>{if(i.loading!=='lazy')return true;const r=i.getBoundingClientRect();return r.top<innerHeight&&r.bottom>0});
  Promise.race([Promise.allSettled(imgs.map(i=>i.decode())),new Promise(r=>setTimeout(r,900))]).then(()=>window.parent.postMessage({type:'eps-er-ready'},DS_ORIGIN));
 }
}


/* Seal of battle: a keyed, animated portrait trail. No game state mutations. */
const SEAL_CAP=10,SEAL_SIZE=104,SEAL_BASE=96,SEAL_FOCUS=900,SEAL_NEXT=984,SEAL_VISIBLE=70,SEAL_STEP=84,SEAL_STACK=54;
let sealRoot=null,sealNodes=new Map(),sealArrows=new Map(),sealArchive=new Map(),sealRun='',sealLastKeys=new Set(),sealPrevFocus='',sealStackCount=0,sealArrowID=0,sealFirst=true,sealLastState=null,sealDirty=false;
function sealReset(s){
 for(const n of sealNodes.values()){clearTimeout(n.timer);n.anim?.cancel()}
 sealRun=JSON.stringify([s.run,s.source,s.mode,s.seed]);sealNodes.clear();sealArrows.clear();sealArchive=new Map();sealLastKeys=new Set();sealPrevFocus='';sealStackCount=0;sealFirst=true;sealDirty=false;
 if(!sealDemo)try{for(const e of loadScopedHistory('seal-archive',sealRun))if(e?.phaseKey&&e.displayName)sealArchive.set(e.phaseKey,e)}catch{}
 sealRoot=document.createElement('div');sealRoot.className='seal-root';
 sealRoot.innerHTML='<div class="seal-shade"></div><div class="seal-line"></div><div class="seal-stack-label" hidden></div><div class="seal-stats"><span class="seal-stat"><small>ПОБЕДЫ</small><span class="seal-score"><b class="seal-win">00</b><span class="seal-total"> / 208</span></span></span><span class="seal-all" hidden><small>ВСЕ ВСТРЕЧИ</small><b class="seal-all-score">00 / 208</b></span><span class="seal-dot">◆</span><span class="seal-stat seal-death"><small>СМЕРТИ</small><b class="seal-deaths">0</b></span></div><div class="seal-info"><span class="seal-status"></span><strong class="seal-name"></strong></div>';
 $('obsrow').replaceChildren(sealRoot);
}
let sealCoronaId=0;
const sealCoronaMarkup='<svg class="seal-corona-flare" aria-hidden="true" focusable="false" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><defs><linearGradient id="sealFireId" x1="0" y1="100%" x2="0" y2="0"><stop offset="0" stop-color="#fff5c3"/><stop offset=".34" stop-color="#ffce55"/><stop offset=".72" stop-color="#ff8b16"/><stop offset="1" stop-color="#f3680a" stop-opacity=".05"/></linearGradient><g id="sealFlareId"><path fill="url(#sealFireId)" d="M12 12Q18 7 28 11Q23 6 27 3Q27 8 38 11Q45 11 49 9Q54 6 54 1Q60 5 58 11Q67 7 76 10Q83 10 87 5Q91 0 90 5Q90 8 96 10Q108 11 116 12Z"/><path fill="#fff1a8" opacity=".8" d="M15 12Q28 9 39 12H54Q58 8 59 12H93Q99 9 105 12Z"/><path fill="none" stroke="#ffb132" stroke-width="1.1" stroke-linecap="round" opacity=".85" d="M17 7Q21 3 19 1 M45 5Q47 4 48 2 M74 7Q76 5 75 3 M104 5Q107 3 106 1"/></g></defs><use href="#sealFlareId"/><use href="#sealFlareId" transform="rotate(90 64 64)"/><use href="#sealFlareId" transform="rotate(180 64 64)"/><use href="#sealFlareId" transform="rotate(270 64 64)"/></svg><svg class="seal-corona-sparks" aria-hidden="true" focusable="false" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 132 132"><g fill="#ffda76"><path d="M4 23h2v3H4z M17 6h2v2h-2z M48 4h1v3h-1z M103 2h2v3h-2z M125 25h2v2h-2z M129 63h1v3h-1z M125 97h2v3h-2z M108 125h2v2h-2z M69 129h2v2h-2z M30 126h2v2h-2z M5 104h2v2H5z M3 72h1v3H3z"/><path fill="#fff8d5" d="M10 10h2v2h-2z M117 9h2v2h-2z M119 119h2v2h-2z M11 116h2v2h-2z"/></g></svg>';
function sealNew(key){
 const el=document.createElement('div');el.className='seal-node';el.dataset.key=key;
 const s=document.createElement('div');s.className='slot';const v=document.createElement('div');v.className='viewport';const reel=document.createElement('div');reel.className='reel';v.append(reel);s.append(v);
 const q=document.createElement('div');q.className='q';q.textContent='?';s.append(q);
 const check=document.createElement('span');check.className='check';check.textContent='✓';s.append(check);const coronaId=++sealCoronaId;s.insertAdjacentHTML("beforeend",sealCoronaMarkup.replaceAll("sealFireId","sealFire"+coronaId).replaceAll("sealFlareId","sealFlare"+coronaId));el.append(s);sealRoot.append(el);
 const n={el,s,v,reel,q,code:'',anim:null,where:'',timer:0};sealNodes.set(key,n);return n;
}
function sealPlace(node,x,y,size,rot=0){
 node.el.style.setProperty('--seal-stroke',Math.max(1.15,1.25*SEAL_SIZE/size)+'px');
 node.el.style.transform='translate3d('+(x-SEAL_SIZE/2)+'px,'+(y-SEAL_SIZE)+'px,0) scale('+(size/SEAL_SIZE)+') rotate('+rot+'deg)';
}
function sealRune(key){
 const el=document.createElement('div');el.className='seal-arrow arrow open';el.innerHTML=rune;
 for(const g of el.querySelectorAll('linearGradient')){const old=g.id;g.id=old+'seal'+(++sealArrowID);el.querySelectorAll('[fill],[stroke]').forEach(x=>{for(const k of ['fill','stroke'])if(x.getAttribute(k)==='url(#'+old+')')x.setAttribute(k,'url(#'+g.id+')')})}
 sealRoot.append(el);sealArrows.set(key,el);return el
}
// The OBS source is fixed at 1040x184. Keep normal names at 20px and
// shrink only text that would lose a line, only when its content changes.
function fitSealName(value){
 const el=sealRoot.querySelector('.seal-name');
 const raw=String(value),label=raw.length>160?raw.slice(0,157)+'…':raw;
 if(el.textContent===label)return;
 el.textContent=label;el.title=label;el.style.fontSize='';
 for(let px=19;px>=14&&(el.scrollHeight>el.clientHeight+1||el.scrollWidth>el.clientWidth+1);px--)el.style.fontSize=px+'px';
}

function sealRender(s){
 const key=JSON.stringify([s.run,s.source,s.mode,s.seed]);
 if(!sealRoot||key!==sealRun||(sealLastState&&s.offset<sealLastState.offset))sealReset(s);
 const reset=sealFirst,entries=phaseEntries(s),liveKeys=new Set(entries.map(e=>e.phaseKey));
 const priorWins=new Map([...sealArchive].map(([k,e])=>[k,e.won]));
 const statusRows=Array.isArray(s.seenStatus)?s.seenStatus:Number(s.offset)===0?(s.slots||[]).map(g=>[g.id,g.won,g.active]):null;
 const seenStatus=statusRows?new Map(statusRows.map(([id,won,active],i)=>[String(id),{won:!!won,active:!!active,i}])):null;
 if(seenStatus){
  // Authoritative observations prune rolled-back/stale cached groups, including
  // groups outside the latest eleven. Cached art never implies a victory.
  for(const [k,e] of sealArchive){
   const state=seenStatus.get(String(e.id));
   if(!state){sealArchive.delete(k);sealDirty=true;continue}
   const active=e.active&&state.active&&!state.won;
   if(e.won!==state.won||e.active!==active){sealArchive.set(k,{...e,won:state.won,active});sealDirty=true}
  }
 }
 const groups=[...(s.pastPhases||[]),...(s.slots||[])];
 for(const c of [s.current?.active?s.current:null,s.trailFocus])if(c&&(s.mode!=='main'||c.main)&&!groups.some(g=>g.id===c.id))groups.push(c);
 // Every authoritative group has the complete set of observed phases. Remove
 // cached superseded phases before merging; no unseen replacement is invented.
 for(const g of groups){
  const observed=groupPhaseEntries(g),keys=new Set(observed.map(e=>e.phaseKey));
  for(const [k,e] of sealArchive)if(e.id===g.id&&!keys.has(k)){sealArchive.delete(k);sealDirty=true}
  for(const e of observed)if(e.display){const before=sealArchive.get(e.phaseKey);if(!before||before.won!==e.won||before.active!==e.active||before.display!==e.display||before.sourceId!==e.sourceId||before.displayName!==e.displayName||before.main!==e.main||before.phaseSpan!==e.phaseSpan||before.phaseNumber!==e.phaseNumber){sealArchive.set(e.phaseKey,e);sealDirty=true}}
 }
 const archived=[...sealArchive.values()].filter(e=>!liveKeys.has(e.phaseKey));
 if(seenStatus)archived.sort((a,b)=>(seenStatus.get(String(a.id))?.i??0)-(seenStatus.get(String(b.id))?.i??0)||a.phaseOrdinal-b.phaseOrdinal);
 const priorGroups=new Set(archived.map(e=>String(e.id))).size;
 const unknownPrior=Math.max(0,(Number(s.offset)||0)-priorGroups);
 const ordered=archived.concat(entries.filter(e=>e.display));
 const cv=currentVisual(s);
 // Active old encounter is promoted rather than duplicated; otherwise focus latest revealed.
 const held=s.trailFocus&&s.trailFocus.won&&(s.mode!=='main'||s.trailFocus.main)?currentVisual({current:s.trailFocus}):null;
 let focus=(cv?.active&&cv.display&&(s.mode!=='main'||cv.main))?cv:(held?.display?held:ordered.at(-1));
 const path=ordered.filter(e=>e.phaseKey!==focus?.phaseKey);
 if(focus?.display)path.push(focus);
 const visible=path.slice(-SEAL_CAP),hidden=path.slice(0,-SEAL_CAP);
 const stack=hidden.slice(-3),stackCount=unknownPrior+hidden.length;
 const hasNext=hasNextArena(s),target=new Map(),orderedVisible=[],focusKey=focus?.phaseKey;
 // Every revealed card has the same geometry; only the overflow pile is compact.
 let x=SEAL_FOCUS;
 for(let age=0;age<visible.length;age++){
  const e=visible[visible.length-1-age],size=SEAL_VISIBLE;
  if(age)x-=SEAL_STEP;
  target.set(e.phaseKey,{e,x,y:SEAL_BASE,size,where:age===0?'focus':'history',rot:0,z:age===0?40:10+age,age});
  orderedVisible.unshift({key:e.phaseKey,x,size});
 }
 // Three last overflow portraits physically overlap; incoming card joins the front of the stack.
 const sx=64;
 stack.forEach((e,i)=>{const d=stack.length-1-i;target.set(e.phaseKey,{e,x:sx-d*11,y:SEAL_BASE-d*5,size:SEAL_STACK,where:'stack',rot:-d*6,z:3+i,age:9+d})});
 if(hasNext||!focus){
  const qx=focus?SEAL_NEXT:SEAL_FOCUS;
  target.set('__next',{e:null,x:qx,y:SEAL_BASE,size:SEAL_VISIBLE,where:'question',rot:0,z:8,age:-1});
  orderedVisible.push({key:'__next',x:qx,size:SEAL_VISIBLE});
 }
 const oldQuestion=sealNodes.get('__next'),oldQuestionX=sealPrevFocus?SEAL_NEXT:SEAL_FOCUS;
 let fresh=false;
 for(const [k,p] of target){
  let n=sealNodes.get(k),created=!n;
  const e=p.e,known=sealLastKeys.has(k)||!!(e&&seenStatus&&seenStatus.get(String(e.id))?.i<seenStatus.size-1);
  if(created){n=sealNew(k);if(!reset){if(k==='__next'){sealPlace(n,p.x,p.y,p.size);n.el.style.opacity='0'}else if(p.where==='focus'&&known){
   // Older than the three displayed stack cards: emerge from the stack, never replay the discovery reel.
   sealPlace(n,sx-12,SEAL_BASE-8,SEAL_STACK,-6);n.el.style.opacity='1';
  }else if(!known&&p.where==='focus'){sealPlace(n,oldQuestionX,SEAL_BASE,SEAL_VISIBLE);n.el.style.opacity='1';fresh=true}else{sealPlace(n,p.x,p.y,p.size,p.rot);n.el.style.opacity='0'}}}
  clearTimeout(n.timer);
  const animate=created&&!reset&&!known&&!!e&&!e.won&&p.where==='focus';
  // Keep the reel animation when the same node moves; do not restart it on polls.
  reveal(n,e?.display||'',animate,e);setPhaseBadge(n.s,e);
  const wasWon=n.s.classList.contains('won');n.s.classList.toggle('won',!!e?.won);n.s.classList.toggle('active',!!e?.active);n.s.classList.toggle('seal-focus-slot',p.where==='focus');n.s.classList.toggle('seal-major',!!e?.main);n.el.dataset.where=p.where;n.el.dataset.age=p.age;
  if(!reset&&e?.won&&!wasWon&&(!created||priorWins.get(k)===false)){n.s.classList.add('newwin');setTimeout(()=>n.s.classList.remove('newwin'),650)}
  n.s.title=displayName(e?.displayName);n.el.style.zIndex=String(p.z);n.where=p.where;
  const place=()=>{if(sealNodes.get(k)!==n)return;sealPlace(n,p.x,p.y,p.size,p.rot);n.el.style.opacity='1'};
  if(reset||!created)place();else requestAnimationFrame(()=>requestAnimationFrame(place));
 }
 for(const [k,n] of sealNodes)if(!target.has(k)){
  // Oldest of the three stack cards slips into the pile and then disappears.
  if(n.where!=='exiting'){n.where='exiting';sealPlace(n,sx-25,SEAL_BASE-11,30,-14);n.el.style.opacity='0';n.timer=setTimeout(()=>{if(n.where==='exiting'){n.anim?.cancel();n.el.remove();sealNodes.delete(k)}},760)}
 }
 if(stackCount&&!stack.length){ // fresh browser opened late: the unknown archival stack is symbolic, not a spoiler
  let p=sealRoot.querySelector('.seal-empty-stack');if(!p){p=document.createElement('div');p.className='seal-empty-stack';p.textContent='◇';sealRoot.append(p)}p.hidden=false;
 }else{const p=sealRoot.querySelector('.seal-empty-stack');if(p)p.hidden=true}
 const lbl=sealRoot.querySelector('.seal-stack-label');lbl.hidden=!stackCount;lbl.textContent=(unknownPrior?'≥':'+')+stackCount;lbl.style.opacity=stackCount?'1':'0';
 const links=[];if(stackCount&&orderedVisible.length)links.push({key:'stack>'+orderedVisible[0].key,x:(sx+orderedVisible[0].x)/2,y:SEAL_BASE-SEAL_VISIBLE/2,dim:false});
 for(let i=1;i<orderedVisible.length;i++){const a=orderedVisible[i-1],b=orderedVisible[i];links.push({key:a.key+'>'+b.key,x:(a.x+a.size/2+b.x-b.size/2)/2,y:SEAL_BASE-Math.min(a.size,b.size)/2,dim:b.key==='__next'})}
 const linkKeys=new Set(links.map(x=>x.key));for(const p of links){let el=sealArrows.get(p.key);if(!el)el=sealRune(p.key);el.style.left=(p.x-13)+'px';el.style.top=(p.y-10)+'px';el.style.opacity=p.dim?'.46':'1'}
 for(const [k,el] of sealArrows)if(!linkKeys.has(k)){el.remove();sealArrows.delete(k)}
 const left=stackCount?33:Math.max(0,(orderedVisible[0]?.x||SEAL_FOCUS)-((orderedVisible[0]?.size||64)/2)-12);
 const shade=sealRoot.querySelector('.seal-shade');shade.style.left=left+'px';const line=sealRoot.querySelector('.seal-line');line.style.left=Math.min(left,SEAL_FOCUS-166)+'px';
 const stats=sealRoot.querySelector('.seal-stats');stats.style.left='auto';
 const counts=counters(s);sealRoot.classList.toggle('seal-dual',counts.dual);sealRoot.querySelector('.seal-stat small').textContent=counts.dual?tr('ОСНОВНЫЕ','MAJOR'):tr('ПОБЕДЫ','VICTORIES');sealRoot.querySelector('.seal-all small').textContent=tr('ВСЕ ВСТРЕЧИ','ALL ENCOUNTERS');sealRoot.querySelector('.seal-death small').textContent=tr('СМЕРТИ','DEATHS');sealRoot.querySelector('.seal-all').hidden=!counts.dual;sealRoot.querySelector('.seal-all-score').textContent=scoreText(counts.allWins,counts.allTotal);sealRoot.querySelector('.seal-win').textContent=String(counts.mainWins||0).padStart(2,'0');sealRoot.querySelector('.seal-total').textContent=' / '+counts.mainTotal;sealRoot.querySelector('.seal-deaths').textContent=String(s.deaths||0);
 sealRoot.querySelector('.seal-death').hidden=!s.showDeaths;sealRoot.querySelector('.seal-dot').hidden=!s.showDeaths;
 const info=sealRoot.querySelector('.seal-info'),status=sealRoot.querySelector('.seal-status');
 const active=!!focus?.active;status.textContent=focus?(active?tr('◆ СЕЙЧАС В БОЮ','◆ IN BATTLE'):focus.won?tr('✓ ПОСЛЕДНЯЯ ПОБЕДА','✓ LAST VICTORY'):tr('◇ ВСТРЕЧА ОТКРЫТА','◇ ENCOUNTER DISCOVERED')):tr('ОЖИДАНИЕ БОЯ','AWAITING BATTLE');status.classList.toggle('fight',active);
 fitSealName(focus?displayName(focus.displayName):tr('Неизвестно','Unknown'));info.classList.toggle('fight',active);
 // Never push synthetic data into the persistent real history.
 if(!sealDemo&&sealDirty){saveScopedHistory('seal-archive',sealRun,[...sealArchive.values()]);sealDirty=false;}
 sealLastKeys=new Set(path.map(e=>e.phaseKey));sealPrevFocus=focusKey||'';sealStackCount=stackCount;sealFirst=false;sealLastState=s;
}
function sealExample(){
 const sample=[['D05',32050800,'Crystalian'],['B09',30020800,'Fire Erdtree Burial Watchdog Boss'],['D14',1036480340,"Night's Cavalry"],['C11',1044350800,'Bloodhound Knight'],['E11',1049370850,'Death Rite Bird'],['D08',1035530800,'Magma Wyrm'],['E03',1041510800,'Tree Sentinel'],['E15',1041520800,'Ancient Dragon Lansseax'],['O02',10000800,'Godrick the Grafted'],['H10',2054390800,'Bayle the Dread'],['D16',1043530800,'Elemer of the Briar'],['E13',1034500800,'Glintstone Dragon'],['O15',21010800,'Messmer the Impaler'],['O08',1052520800,'Fire Giant']];
 let n=0,beat=0,won=0,dead=0,run=0,groups=[];const initial=Math.min(sample.length,Math.max(0,Number(query.get("start"))||0));for(let i=0;i<initial;i++){const [code,id,name]=sample[i];groups.push({id:i+1,display:code,displayName:name,sourceId:id,main:[10000800,2054390800,21010800,1052520800].includes(id),active:false,won:true,phases:[{code,name,sourceId:id,entity:id,active:false}]})}n=won=initial;
 const state=()=>({run:'seal-demo-'+run,source:'random',mode:'all',seed:42,total:208,visible_total:12,offset:Math.max(0,groups.length-11),phaseOffset:Math.max(0,groups.length-11),wins:won,mainWins:groups.filter(g=>g.won&&[10000800,2054390800,21010800,1052520800].includes(g.sourceId)).length,mainTotal:44,allWins:won,allTotal:208,deaths:dead,showDeaths:true,slots:groups.slice(-11),current:groups.at(-1)||null,connected:true,trackerStatus:'Демонстрация'});
 const paint=()=>{sealRender(state());previous=state()};
 paint();setInterval(()=>{
  if(n>=sample.length&&beat===0){run++;n=won=dead=0;groups=[];paint();return}
  if(beat===0){const [code,id,name]=sample[n];groups.push({id:n+1,display:code,displayName:name,sourceId:id,main:[10000800,2054390800,21010800,1052520800].includes(id),active:true,won:false,phases:[{code,name,sourceId:id,entity:id,active:true}]});beat=1;n++;paint()}
  else{const g=groups.at(-1);g.active=false;g.won=true;g.phases[0].active=false;won++;if(n%4===0)dead++;beat=0;paint()}
 },2250);
}

let characterUiKey='';
function journeyLabel(n){return Number(n)>1?'NG+'+(Number(n)===2?'':String(Number(n)-1)):'NG'}
function characterUiRender(s){
 const root=$('characterControl');if(!root)return;
 const available=s.source==='vanilla'&&Array.isArray(s.characterProfiles);
 const newRun=document.querySelector('.er-actions [data-action=new]');if(newRun){newRun.textContent=available?tr('Сбросить этот цикл','Reset this journey'):tr('Новый забег','New run');newRun.disabled=available&&!s.characterScope;} root.hidden=!available;$('randomCharacterControl').hidden=available;
 if(!available)return;
 const scope=s.characterScope;
 if(!scope&&s.legacyAvailable)$('subtitle').textContent+=' · '+tr('Старый прогресс без привязки','Unassigned legacy progress');
 $('characterSummary').textContent=scope?scope.name+' · '+journeyLabel(scope.cycle):tr('Выбрать персонажа','Choose character');
 if(scope)$('subtitle').textContent+=' · '+scope.name+' · '+journeyLabel(scope.cycle);
 const automatic=s.characterIdentity==='auto'&&!!scope;
 if(automatic)$('characterSummary').textContent+=' · '+tr('Авто','Auto');
 let help=s.characterAutoError||s.characterError||(!scope?tr('Выбери или создай профиль персонажа.','Choose or create a character profile.'):s.characterConfirmed?tr('Персонаж подтверждён для этой сессии.','Character confirmed for this session.'):tr('Включи автосчёт, загрузи этого персонажа и подтверди профиль.','Enable detection, load this character, then confirm the profile.'));
 if(automatic)help=tr('Персонаж и цикл определены автоматически. При смене загрузится его профиль.','Character and journey detected automatically. Switching loads the matching profile.');
 $('characterHelp').textContent=help;
 $('characterConfirm').hidden=automatic;
 const key=JSON.stringify([s.characterProfiles,scope?.id,scope?.cycle,english]);
 if(key!==characterUiKey){
  characterUiKey=key;const select=$('characterSelect');select.replaceChildren(new Option(tr('Выбрать персонажа','Choose character'),''));
  for(const p of s.characterProfiles)select.add(new Option(p.name+' · #'+String(p.id).slice(0,10),String(p.id)));
  select.value=scope?String(scope.id):'';
  if(scope)$('characterCycle').value=scope.cycle;
 }
 $('characterConfirm').disabled=!scope||!s.characterWorldReady||s.characterConfirmed;
 $('characterLegacy').hidden=!s.legacyAvailable;
 $('characterImport').hidden=!scope||!s.legacyAvailable||s.legacyImported;
 $('characterSelectBtn').disabled=!$('characterSelect').value;
 $('characterName').placeholder=tr('Имя нового персонажа','New character name');
}
function bindCharacterUi(){
 const cycle=()=>{const value=Number($('characterCycle').value);return Number.isInteger(value)&&value>=1&&value<=999?value:null};
 $('characterSelect').onchange=()=>{$('characterSelectBtn').disabled=!$('characterSelect').value};
 $('characterSelectBtn').onclick=()=>{const id=$('characterSelect').value,c=cycle();if(id&&c)request('character/select',id+'\t'+c);else alert(tr('Укажи персонажа и цикл.','Choose a character and journey.'));};
 $('characterCreate').onclick=async()=>{const n=$('characterName').value.trim(),c=cycle();if(!n||!c||/[\r\n\t]/.test(n))return alert(tr('Укажи имя и цикл.','Enter a name and journey.'));await request('character/create',c+'\t'+n);$('characterName').value=''};
 $('characterConfirm').onclick=()=>{if(confirm(tr('В игре загружен выбранный персонаж и цикл?','Is the selected character and journey loaded?')))request('character/confirm')};
 $('characterLegacy').onclick=()=>request('character/legacy');
 $('characterImport').onclick=()=>{if(confirm(tr('Перенести старый прогресс в этот профиль? Исходная копия сохранится.','Import legacy progress to this profile? The original is kept.')))request('character/import-legacy')};
}

/* Inline speedrun projection of the native timer. Existing OBS source URLs stay unchanged. */
const epsSpeedrun=(()=>{
 let root=null,normal=null,enabled=false,epoch=0,request=null,poll=0,frame=0,timerState=null,game='',en=false,paintMs=0,paintAt=0,scope='',seen=new Set(),lastFinish=false,initialized=false,lastTimerStatus='',lastRaw='',expectedIdentity='',dashboardKey='';
 const tr=(ru,eng)=>en?eng:ru;
 const $sr=s=>root?.querySelector(s);
 const elem=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!==undefined)e.textContent=text;return e};
 const fmt=(ms)=>{const sec=Math.max(0,Math.floor((Number(ms)||0)/1000));return [Math.floor(sec/3600),Math.floor(sec/60)%60,sec%60].map(n=>String(n).padStart(2,'0')).join(':')};
 const dt=ms=>ms==null?'—':(ms<0?'−':'+')+(Math.abs(ms)/1000).toFixed(1);
 const stat=(status)=>({running:tr('В ЗАБЕГЕ','RUNNING'),finished:tr('ФИНИШ','FINISHED'),paused:tr('ПАУЗА','PAUSED'),waiting:tr('ОЖИДАНИЕ','WAITING'),ready:tr('ГОТОВ','READY'),error:tr('ОШИБКА','ERROR'),offline:tr('НЕТ СВЯЗИ','OFFLINE')})[status]||tr('ОЖИДАНИЕ','WAITING');
 function ensure(){
  if(root)return;
  normal=document.getElementById('obshead');if(!normal)return;
  root=elem('section','eps-sr-head');root.hidden=true;root.setAttribute('aria-label','Speedrun timer');
  const top=elem('div','eps-sr-top'),tc=elem('div','eps-sr-clock'),time=elem('strong','eps-sr-time','00:00:00'),tenth=elem('span','eps-sr-tenth','.0');tc.append(time,tenth);
  const statbox=elem('div','eps-sr-metrics'),goal=elem('strong','eps-sr-goal','—'),status=elem('small','eps-sr-status','ОЖИДАНИЕ');statbox.append(goal,status);
  const pb=elem('div','eps-sr-pb'),pblabel=elem('small','','PB'),pbtime=elem('strong','eps-sr-best','—');pb.append(pblabel,pbtime);
  top.append(tc,statbox,pb);
  const list=elem('div','eps-sr-list'),sparks=elem('div','eps-sr-sparks');sparks.setAttribute('aria-hidden','true');root.append(top,list,sparks);normal.after(root);
 }
 function timeNow(){if(!timerState)return 0;const target=Number(timerState.elapsed)||0;if(timerState.status!=='running')return target;return Math.min(target,paintMs+Math.max(0,performance.now()-paintAt));}
 function tick(){if(!enabled||!root)return;const ms=timeNow();const t=fmt(ms),f='.'+Math.floor(ms/100)%10,time=$sr('.eps-sr-time'),tenth=$sr('.eps-sr-tenth');if(time.textContent!==t)time.textContent=t;if(tenth.textContent!==f)tenth.textContent=f;frame=requestAnimationFrame(tick)}
 function nameOf(x,s){const n=s.splitNames?.[String(x.id)];if(n)return (en?n.en:n.ru)||x.name;if(game==='er'&&s.arenaMode){const loc=s.splitLocations?.[String(x.id)]||'';const arena=en?(x.name||String(x.id)):displayName(x.name);return [loc?(en?loc:locationName(loc)):'',arena].filter(Boolean).join(' · ')}if(game==='er'&&!en&&typeof displayName==='function')return displayName(x.name);return x.name||String(x.id)}
 function clearSparks(){if(root)$sr('.eps-sr-sparks').replaceChildren()}
 function burst(){
  if(!root||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
  clearSparks();const layer=$sr('.eps-sr-sparks'),nodes=[];
  for(let i=0;i<22;i++){
   const x=elem('i','eps-sr-spark');const angle=(i/22)*2*Math.PI,dx=Math.cos(angle)*(52+(i%5)*18),dy=Math.sin(angle)*(16+(i%4)*6);x.style.setProperty('--dx',dx.toFixed(1)+'px');x.style.setProperty('--dy',dy.toFixed(1)+'px');x.style.setProperty('--delay',((i%5)*21)+'ms');nodes.push(x)
  }layer.append(...nodes);const my=epoch;setTimeout(()=>{if(my===epoch)clearSparks()},1400)
 }
 function resetScope(newScope){scope=newScope;seen.clear();lastFinish=false;initialized=false;lastTimerStatus='';clearSparks();$sr('.eps-sr-list').replaceChildren()}
 function render(s){
  if(!enabled||!root)return;
  const newScope=String(s.scope||'');const changed=scope!==newScope;if(changed)resetScope(newScope);
  const oldTime=timerState&&!changed?timeNow():Number(s.elapsed)||0;const oldElapsed=timerState&&!changed?Number(timerState.elapsed)||0:-1;
  if(changed||s.status!=='running'||oldElapsed!==Number(s.elapsed)){paintMs=Math.min(Number(s.elapsed)||0,Math.max(0,oldTime));paintAt=performance.now()}
  timerState=s;
  const stats=s.goalKind==='custom'?tr('ЦЕЛЬ','GOAL'):s.goalKind==='main'||(game==='er'&&s.goal===44)?tr('ОСНОВНЫЕ','MAIN'):s.goalKind==='final'||s.goal===1?tr('ФИНАЛ','FINAL'):tr('БОССЫ','BOSSES');
  $sr('.eps-sr-goal').textContent=stats+' '+(s.completed??0)+' / '+(s.goal??'—');
  $sr('.eps-sr-status').textContent=stat(s.status);$sr('.eps-sr-pb small').textContent=s.comparison==='previous'?tr('ПРОШЛ.','LAST'):'PB';$sr('.eps-sr-pb').title=s.deltaBasis==='pace'?tr('Темп по числу пройденных целевых арен','Pace by completed target arena count'):'';const ref=s.comparison==='previous'?s.comparisonTime:s.best;$sr('.eps-sr-best').textContent=ref==null?'—':fmt(ref);
  root.classList.toggle('eps-sr-finished',s.status==='finished');root.classList.toggle('eps-sr-running',s.status==='running');root.classList.toggle('eps-sr-record',!!s.newRecord);if(s.newRecord&&s.status==='finished')$sr('.eps-sr-status').textContent=tr('РЕКОРД!','NEW PB!');
  const list=$sr('.eps-sr-list'),splits=Array.isArray(s.splits)?s.splits:[];
  const recent=splits.slice(-3);
  const byId=new Map([...list.children].map(n=>[n.dataset.id,n]));
  const newNodes=[];
  for(const x of recent){
   const id=String(x.id);let row=byId.get(id);
   if(!row){row=elem('div','eps-sr-split');row.dataset.id=id;row.append(elem('span','eps-sr-mark','◆'),elem('span','eps-sr-name'),elem('span','eps-sr-split-time'),elem('span','eps-sr-delta'));if(initialized&&!seen.has(id)&&!changed){row.classList.add('eps-sr-enter');const end=()=>row.classList.remove('eps-sr-enter');row.querySelector('.eps-sr-name').addEventListener('animationend',end,{once:true});setTimeout(end,700)}}
   row.querySelector('.eps-sr-name').textContent=nameOf(x,s);row.querySelector('.eps-sr-name').title=nameOf(x,s);row.querySelector('.eps-sr-split-time').textContent=fmt(x.ms);const d=row.querySelector('.eps-sr-delta');d.textContent=dt(x.delta);d.className='eps-sr-delta'+(x.delta<0?' ahead':x.delta>0?' behind':'');newNodes.push(row);
  }
  // Preserve keyed DOM when unchanged. New/removed rows are bounded to three.
  const keep=new Set(newNodes);for(const n of [...list.children])if(!keep.has(n))n.remove();newNodes.forEach((n,i)=>{if(list.children[i]!==n)list.insertBefore(n,list.children[i]||null)});
  for(const x of splits)seen.add(String(x.id));
  if(initialized&&!changed&&!lastFinish&&s.status==='finished'&&lastTimerStatus!=='')burst();
  lastFinish=s.status==='finished';initialized=true;lastTimerStatus=s.status;
 }
 async function fetchTimer(my){
  if(!enabled||my!==epoch)return;
  const controller=new AbortController();request=controller;const timeout=setTimeout(()=>controller.abort(),2500);
  try{
   const url=game==='er'?'/timer-state':'/timer-state/'+game;
   const r=await fetch(url,{cache:'no-store',signal:controller.signal});if(!r.ok)throw Error('timer');const raw=await r.text();if(my!==epoch||!enabled)return;
   // Re-render even if raw repeats after a connection error; do not replay finish.
   const next=JSON.parse(raw);if(expectedIdentity&&String(game==='er'?next.run??'':next.profile??'')!==expectedIdentity)return;
   if(raw!==lastRaw||root.classList.contains('eps-sr-offline')){render(next);lastRaw=raw;root.classList.remove('eps-sr-offline')}
  }catch(e){if(my===epoch&&enabled){root.classList.add('eps-sr-offline');if(timerState){const elapsed=timeNow();timerState={...timerState,status:'offline',elapsed};paintMs=elapsed;paintAt=performance.now()}$sr('.eps-sr-status').textContent=stat('offline');}}
  finally{clearTimeout(timeout);if(my===epoch&&enabled){request=null;poll=setTimeout(()=>fetchTimer(my),500)}}
 }
 function set(on,g,language,identity,key){
  ensure();if(!root)return;
  const context=String(key??identity??'');const changed=game!==g||dashboardKey!==context;const langChanged=en!==language;game=g;en=language;expectedIdentity=String(identity??'');dashboardKey=context;root.dataset.game=game;
  if(on===enabled&&!changed){if(on&&langChanged&&timerState)render(timerState);return}
  enabled=!!on;epoch++;request?.abort();clearTimeout(poll);cancelAnimationFrame(frame);request=null;
  root.hidden=!enabled;normal.classList.toggle('eps-sr-hidden',enabled);
  if(!enabled){timerState=null;lastRaw='';scope='';seen.clear();initialized=false;lastFinish=false;clearSparks();return}
  timerState=null;lastRaw='';resetScope('');$sr('.eps-sr-time').textContent='00:00:00';$sr('.eps-sr-tenth').textContent='.0';$sr('.eps-sr-goal').textContent='—';$sr('.eps-sr-best').textContent='—';$sr('.eps-sr-pb small').textContent='PB';$sr('.eps-sr-pb').title='';$sr('.eps-sr-status').textContent=stat('waiting');root.classList.remove('eps-sr-finished','eps-sr-running','eps-sr-offline','eps-sr-record');
  fetchTimer(epoch);frame=requestAnimationFrame(tick)
 }
 function disconnect(){if(enabled&&root){root.classList.add('eps-sr-offline');if(timerState){const elapsed=timeNow();timerState={...timerState,elapsed,status:'offline'};paintMs=elapsed;paintAt=performance.now()}$sr('.eps-sr-status').textContent=stat('offline')}}
 return {set,disconnect};
})();

function render(s){if(typeof s.en==='boolean'&&!(overlay&&['en','ru'].includes(query.get('lang')))&&english!==s.en){english=s.en;catalogKey='';document.documentElement.lang=english?'en':'ru';localize();}if(overlay&&query.get('part')==='head')epsSpeedrun.set(!!s.timerOverlay,'er',english,s.run);if(!overlay&&$('timerWidget'))$('timerWidget').checked=!!s.timerOverlay;if(!overlay&&$('deathMode')){$('deathMode').value=s.deathAuto?'1':'0';$('deathModeStatus').hidden=!s.deathAuto;$('deathModeStatus').textContent=s.deathAutoReady?tr('Активен','Active'):tr('Ожидание','Waiting');$('deathModeStatus').classList.toggle('ready',!!s.deathAutoReady);$('deathModeStatus').title=$('deathModeStatus').textContent;}
 if(!overlay){dashboardRender(s);characterUiRender(s);previous=s;return}
 if(vertical){renderVertical(s);previous=s;return}
 if(seal){sealRender(s);previous=s;return}
 const reset=!previous||s.run!==previous.run||s.source!==previous.source||s.mode!==previous.mode;
 const rowEntries=rowPhaseEntries(s),desired=rowEntries.length+(hasNextArena(s)?1:0);
 const grew=!reset&&desired>domSlots.length;
 const oldRow=reset?[]:rowPhaseEntries(previous);
 const shift=!previous||s.visible_total!==previous.visible_total||oldRow[0]?.phaseKey!==rowEntries[0]?.phaseKey||domSlots.length!==desired;
 const previousGroups=new Map(reset?[]:presentationEntries(previous).map(x=>[x.phaseKey,x]));
 document.body.classList.toggle('all',s.mode==='all');
 if((reset||shift)&&!(overlay&&query.get('part')==='head')){
  setup(desired);fitERObsRow();
  if(grew&&desired>rowEntries.length){domSlots.at(-1)?.s.classList.add('next-question');domArrows.at(-1)?.classList.add('next-arrow')}
 }
 for(let i=0;i<domSlots.length;i++){
  const slot=domSlots[i],data=rowEntries[i],code=data?.display||'',oldData=previousGroups.get(data?.phaseKey);
  const known=!!oldData,animate=!reset&&!!data&&!data.won&&!known;
  if(animate&&slot.s.dataset.phaseKey!==data.phaseKey)slot.code='';
  reveal(slot,code,animate,data);setPhaseBadge(slot.s,data);
  slot.s.classList.toggle('active',!!data?.active);slot.s.classList.toggle('won',!!data?.won);
  slot.s.title=[data?.displayName?displayName(data.displayName):'',data?.variant?locationName(data.arena):''].filter(Boolean).join(' · ')||tr('Неизвестно','Unknown');
  if(!reset&&data?.won&&!oldData?.won){slot.s.classList.add('newwin');setTimeout(()=>slot.s.classList.remove('newwin'),650)}
  if(i)domArrows[i-1].classList.toggle('open',!!data);
 }
 const current=s.current?.active?s.current:(s.trailFocus||s.current),visual=currentVisual({current}),code=visual?.display;
 if(query.get('part')==='head'||!query.get('part'))portrait($('obsPortrait'),code,current?.active,visual);
 const name=displayName(current?.displayName);
 const counts=counters(s);const status=!s.connected?tr('Автосчёт не подключён','Auto tracking disconnected'):current?.active?(s.mode==='main'&&!current.main?tr('Сейчас в бою · вне ','In battle · outside ')+counts.mainTotal:tr('Сейчас в бою','In battle')):current?.won?tr('Побеждён','Defeated'):current?tr('Встреча открыта','Encounter discovered'):tr('Нет боя','No battle');
 $('heroName').textContent=name;$('heroStatus').textContent=status;$('obsName').textContent=name;$('obsStatus').textContent=status.toUpperCase();
 if(query.get('part')==='head'){const label=$('obsName');label.style.fontSize='25px';for(let px=24;px>=13&&label.scrollHeight>label.clientHeight+1;px--)label.style.fontSize=px+'px';}
 $('wins').textContent=s.wins+' / '+s.total;$('deaths').textContent=s.deaths;$('obsMetricLabel').textContent=counts.dual?tr('ОСНОВНЫЕ','MAJOR'):tr('ПОБЕДЫ','VICTORIES');$('obsAllProgress').querySelector('small').textContent=tr('ВСЕ ВСТРЕЧИ','ALL ENCOUNTERS');$('obsAllProgress').hidden=!counts.dual;$('obsAllWins').textContent=scoreText(counts.allWins,counts.allTotal);$('obsWins').textContent=scoreText(counts.mainWins,counts.mainTotal);document.body.classList.toggle('dual-counts',counts.dual);$('obsDeaths').textContent=tr('Смерти ','Deaths ')+s.deaths;
 $('deathMetric').hidden=!s.showDeaths;$('obsDeaths').hidden=!s.showDeaths;
 $('subtitle').textContent='Сид '+s.seed+' · '+s.trackerStatus;
 $('modeAll').classList.toggle('gold',s.mode==='all');$('modeMain').classList.toggle('gold',s.mode==='main');
 $('pathHint').textContent=s.mode==='all'?'Последние открытые встречи · стрелки показывают порядок обнаружения.':String(counts.mainTotal)+' основных арен · фазы не прибавляют отдельную победу.';
 previous=s;
}
function epsErDisconnected(){if(overlay&&query.get('part')==='head')epsSpeedrun.disconnect();
 connectionLost=true;
 for(const c of document.querySelectorAll('.er-card.active:not(.won)'))c.querySelector('.status-mark')?.remove();
 const lost=tr('НЕТ СВЯЗИ','CONNECTION LOST');
 if(!overlay){$('topStatus').textContent=tr('Трекер не отвечает','Tracker not responding');$('topStatus').parentElement.classList.remove('connected');$('topInfo').textContent=tr('Последнее состояние сохранено','Last known state');$('heroTag').textContent=lost;$('heroStatus').textContent=tr('Последнее состояние сохранено','Last known state');$('heroIcon').parentElement.classList.remove('fighting');catalogKey='';$('dashboardRow').dataset.key='';}
 $('obsStatus').textContent=lost;
 const status=document.querySelector('.seal-status');if(status){status.textContent=lost;status.classList.remove('fight');status.closest('.seal-info')?.classList.remove('fight');}
 for(const frame of document.querySelectorAll('.slot.active,.hero-icon.active,.er-card.active'))frame.classList.remove('active');
}
// Read polling must never swallow a user action. A newer write supersedes an
// in-flight read; its obsolete response cannot repaint or clear write state.
function restoreVisibilityControl(){if(!overlay&&latestDashboard)$('showDeath').checked=!!latestDashboard.showDeaths;}
function lockErWrites(){
 if(overlay)return ()=>{};
 const controls=[...document.querySelectorAll('[data-action],#undoWin,#showDeath,#timerWidget,#deathMode,.er-card,#characterControl button,#characterControl select,#characterControl input')].map(el=>[el,el.disabled]);
 for(const [el] of controls)el.disabled=true;
 $('dashboard').setAttribute('aria-busy','true');
 let unlocked=false;return ()=>{if(unlocked)return;unlocked=true;for(const [el,disabled] of controls)el.disabled=disabled;$('dashboard').removeAttribute('aria-busy');};
}
async function request(action,value=''){
 let unlock=()=>{};let run=null;
 if(action){
  if(writePending){restoreVisibilityControl();if(!overlay)alert(tr('Предыдущее действие ещё выполняется.','Previous action is still pending.'));return;}
  run=previous?.run;if(action==='mark-win'&&!value&&previous?.current?.id!=null)value=String(previous.current.id);if(typeof run!=='string'||!run){restoreVisibilityControl();if(!overlay)alert(tr('Дождись загрузки состояния трекера.','Wait for the tracker state to load.'));return;}
  writePending=true;requestEpoch++;pollController?.abort();pollController=null;lastResponseRaw=null;unlock=lockErWrites();
 }else if(busy)return;
 busy=true;const epoch=requestEpoch;
 const controller=new AbortController(),timeout=setTimeout(()=>controller.abort(),action?20000:3500);
 if(!action)pollController=controller;
 try{
  let res=action?await fetch('/live/'+action,{method:'POST',headers:{'X-Endinsy-Local':'1','X-Endinsy-Run':run,'Content-Type':'text/plain'},body:value,signal:controller.signal}):await fetch(overlay?'/state':'/dashboard-state',{cache:'no-store',signal:controller.signal});
  if(epoch!==requestEpoch)return;
  if(!res.ok){if(action&&!overlay){const msg=await res.text();lastResponseRaw=null;restoreVisibilityControl();unlock();alert(msg);return;}throw Error('Connection '+res.status);}
  if(action&&!overlay&&action!=='shutdown'){res=await fetch('/dashboard-state',{cache:'no-store',signal:controller.signal});if(!res.ok)throw Error('Connection '+res.status);}
  const raw=await res.text();if(epoch!==requestEpoch)return;
  if(action||raw!==lastResponseRaw){const next=JSON.parse(raw);connectionLost=false;unlock();render(next);lastResponseRaw=raw;}retryVariantManifest();
 }catch(e){if(epoch===requestEpoch){lastResponseRaw=null;epsErDisconnected();restoreVisibilityControl();unlock();if(action&&!overlay)alert(tr('Ответ не получен. Перед повтором проверь текущее состояние: действие могло выполниться.','No response. Check current state before retrying: the action may have succeeded.'));console.warn('Tracker not available',e)}}finally{clearTimeout(timeout);if(epoch===requestEpoch){unlock();busy=false;if(action)writePending=false;else if(pollController===controller)pollController=null;}}
}
if(overlay){$('obsStatus').textContent=tr('ОЖИДАНИЕ','WAITING');$('obsMetricLabel').textContent=tr('ПОБЕДЫ','VICTORIES');$('obsAllProgress').querySelector('small').textContent=tr('ВСЕ ВСТРЕЧИ','ALL ENCOUNTERS');$('obsDeaths').textContent=tr('Смерти 0','Deaths 0');}
if(!overlay){
 document.documentElement.classList.add('dashboard-root');
 if(embedded){
  document.querySelectorAll('.game-switch a').forEach(a=>a.addEventListener('click',e=>{
   const game=new URL(a.href).searchParams.get('game');
   if(game!=='ds1'&&game!=='ds3')return;e.preventDefault();window.parent.postMessage({type:'eps-select-ds',game},DS_ORIGIN);
  }));
  window.addEventListener('message',e=>{
   if(e.origin!==DS_ORIGIN||e.source!==window.parent||e.data?.type!=='eps-er-visibility')return;
   embeddedVisible=e.data.visible===true;if(embeddedVisible)request();
  });
 }
 localize();bindCharacterUi();if($('deathMode'))$('deathMode').onchange=async()=>{const v=$('deathMode').value;await request('death-mode',v);$('deathMode').value=latestDashboard?.deathAuto?'1':'0';};if($('timerWidget'))$('timerWidget').onchange=async()=>{const v=$('timerWidget').checked;await request('timer-widget',v?'1':'0');$('timerWidget').checked=!!latestDashboard?.timerOverlay;};$('undoWin').onclick=()=>{const c=latestDashboard&&lastVisibleWin(latestDashboard);if(c&&confirm(tr('Отменить победу: ','Undo victory: ')+displayName(c.displayName)+'?'))request('mark',String(c.id)+':0')};$('showDlc').checked=filterDlc;$('lang').onchange=async()=>{const wanted=$('lang').value;await request('lang',wanted);$('lang').value=english?'en':'ru';};$('showDlc').onchange=()=>{filterDlc=$('showDlc').checked;localStorage.setItem('eps-er-dlc',filterDlc?'1':'0');catalogKey='';if(latestDashboard)roster(latestDashboard)};$('showDeath').onchange=()=>request('death-visible',$('showDeath').checked?'1':'0');$('searchBoss').oninput=()=>{catalogKey='';if(latestDashboard)roster(latestDashboard)};
 document.querySelectorAll('[data-action]').forEach(b=>b.onclick=()=>{
  const action=b.dataset.action;if(action==='source'&&latestDashboard?.source!==b.dataset.value&&!confirm(tr('Выйди из игры перед переключением. Прогресс режимов хранится отдельно. Переключить?','Close the game before switching. Mode progress is separate. Switch?')))return;if(action==='new'){const scope=latestDashboard?.characterScope,vanilla=latestDashboard?.source==='vanilla';if(vanilla&&!scope)return alert(tr('Сначала выбери профиль персонажа.','Choose a character profile first.'));const promptText=vanilla?tr('Сбросить прогресс только этого цикла: ','Reset progress for this journey only: ')+scope.name+' · '+journeyLabel(scope.cycle)+'?':tr('Загрузить последний сид и начать новый забег? Прогресс этого сида будет сброшен.','Load latest seed and start a new run? Progress for this seed will reset.');if(!confirm(promptText))return;}
  if(action==='shutdown'){
   if(writePending){alert(tr('Дождись завершения текущего действия.','Wait for the pending action to finish.'));return;}
   if(embedded)window.parent.postMessage({type:'eps-shutdown-all'},DS_ORIGIN);
   else{alert(tr('Открою общий интерфейс Pixel Souls; выключение доступно там.','Opening the unified Pixel Souls dashboard; shut down there.'));location.assign(DS_ORIGIN+'/?game=er');}
   return;
  }
  if(action==='mark-win'&&(!latestDashboard?.current||latestDashboard.current.won||!confirm(tr('Засчитать победу текущей арены вручную?','Mark the current arena defeated manually?'))))return;
  request(action,b.dataset.value||'')
 });
}
if(overlay&&query.get('part')!=='head')pool.forEach(code=>{const i=new Image();i.src=artUrl(code)});
loadPortraitVariantAssets().finally(()=>{if(sealDemo)sealExample();else request()});setInterval(()=>{if(!sealDemo&&portraitVariantAssetsLoaded&&(!embedded||embeddedVisible||!previous))request()},overlay?420:1000);




