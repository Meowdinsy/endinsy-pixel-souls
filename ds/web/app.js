'use strict';
const ds1Order=[0,25,2,19,4,13,7,24,16,11,27,28,8,9,23,12,22,20,14,5,10,6,1,21,17,3,18,15];
const ds3Order=[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,30,34,16,31,35,17,18,32,36,19,20,21,22,23,33,37,24];
const $=id=>document.getElementById(id);
let state=null,busy=false,lastRoster='',lang=false,revision=0,refreshing=false,lastRaw=null;
/* Dashboard-only pixel-exact progress. 26 reference positions mean DS3's
   25 blocks have exactly the same dimensions and spacing as DS1/ER.
   All drawing coordinates are whole physical/device pixels. */
let exactMeterModel=null,exactMeterFrame=0,exactMeterObservers=false,exactMeterDprWatch=null;
function exactMeterGeometry(pixelWidth,pixelHeight,cssWidth,dpr,total,wins){
 const budget=Math.max(1,Math.min(pixelWidth,Math.floor(cssWidth*dpr+1e-7)-1));
 const reference=Math.min(26,budget),count=Math.min(reference,Math.max(0,total));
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

let erFrame=null,erReady=false,erVisible=false,erWanted=false,erTimeout=0,erNeedsReload=false,navEpoch=0;
function portrait(img,icon){img.dataset.icon=icon;const url=(state?.game==='ds3'?'/portraits3/':'/portraits/')+icon+'.png?v=rc-098-obs-art';if(img.dataset.base===url)return;img.dataset.base=url;let attempt=0;img.onerror=()=>{if(img.dataset.base!==url)return;if(attempt<5){attempt++;setTimeout(()=>{if(img.dataset.base===url){img.src=url+'&retry='+attempt;}},250*attempt);}};img.src=url;}
function decorate(b,c){const justWon=b.classList.contains('obs-just-won')&&c.done;b.className='card'+(state.game==='ds3'&&c.done?' dead':'')+(state.game==='ds3'&&state.active?.includes(c.id)?' focus':'')+(c.done?' done':'')+(state.selected===c.id?' selected':'')+(c.pending?' pending':'')+(state.active?.includes(c.id)?' fighting':'')+(c.branch?' branch':'')+(justWon?' obs-just-won':'');}const query=new URLSearchParams(location.search),part=query.get('part'),obs=location.pathname==='/obs',obsGame=query.get('game')==='ds3'?'ds3':'ds1';
if(obs){document.body.classList.add('overlay');document.body.classList.toggle('wide-overlay',part==='wide');if(part==='wide'){const layout=query.get('layout');if(layout==='icons'||layout==='stats'||layout==='above')document.body.classList.add('wide-layout-'+layout);}$('obshead').hidden=part==='row'||part==='wide';$('obsrow').hidden=part==='head'||part==='wide';$('obswide').hidden=part!=='wide';}
const tr=(a,b)=>lang?b:a;
const portraitCount=n=>lang?n+' '+(n===1?'portrait':'portraits'):n+' '+(n%100>=11&&n%100<=14?'портретов':n%10===1?'портрет':n%10>=2&&n%10<=4?'портрета':'портретов');
const confirmText=(a,b)=>window.confirm(tr(a,b));
function node(tag,text){const e=document.createElement(tag);if(text!==undefined)e.textContent=text;return e;}
const phaseLabel=icon=>({30:"I",31:"I",32:"I",33:"I",34:"II",35:"II",36:"II–III",37:"II–III"})[icon]||"";
const ds1UiNames={"Black Dragon Kalameet":"Черный дракон Каламит","Ceaseless Discharge":"Неутомимый Воин","Chaos Witch Quelaag":"Квилег Ведьма Хаоса","Dark Sun Gwyndolin":"Гвиндолин Темное Солнце","Demon Firesage":"Мудрый Демон Огня","Gaping Dragon":"Разверстый Дракон","Gravelord Nito":"Нито Повелитель Могил","Gwyn, Lord of Cinder":"Гвин Повелитель Пепла","Knight Artorias":"Рыцарь Арториас","Manus, Father of the Abyss":"Манус Отец Бездны","Great Grey Wolf Sif":"Сиф Великий Волк","Ornstein and Smough":"Орнстейн и Смоуг","Ornstein":"Орнстейн Драконоборец","Smough":"Палач Смоуг"};
function cardTitle(c){return lang?c.en:(state.game==="ds1"?ds1UiNames[c.en]||c.ru:c.ru)}
function card(c,overlay=false){const b=node(overlay?'div':'button');decorate(b,c);b.dataset.id=c.id;const im=node('img');portrait(im,c.icon);im.alt='';const art=node('div');art.className='art';if(state.game==='ds3')art.dataset.portrait=c.icon;art.append(im);if(state.game==="ds3"&&state.random&&phaseLabel(c.icon)){const mark=node("span",phaseLabel(c.icon));mark.className="phase-mark phase-number";art.append(mark);}const label=node('span',cardTitle(c));label.className='card-name';b.append(art,label);b.title=(cardTitle(c))+(c.branch?tr(' · арена с несколькими фазами',' · multi-phase arena'):'');if(!overlay)b.onclick=()=>{const current=state?.cards.find(x=>x.id===c.id);if(current)act('toggle',String(c.id)+':'+(current.done?'0':'1'));};return b;}
function fitObsRow(){if(!obs)return;const row=$("obsrow"),n=row.children.length;if(!n||row.hidden)return;const gap=state?.game==="ds3"?2:4;const width=n*61.33+(n-1)*gap;row.style.zoom=String(Math.min(1,Math.max(0.1,(document.documentElement.clientWidth-1)/width)));}
window.addEventListener("resize",fitObsRow);

/* OBS-only motion. A fresh snapshot is a baseline, never a victory/death event. */
let obsPrevious=null;
function obsMotion(el,frames,options){
 if(!el||window.matchMedia('(prefers-reduced-motion: reduce)').matches||typeof el.animate!=='function')return;
 if(el._obsMotion)el._obsMotion.cancel();
 const anim=el.animate(frames,options);el._obsMotion=anim;
 anim.onfinish=anim.oncancel=()=>{if(el._obsMotion===anim)el._obsMotion=null;};
}
function obsHeadCue(head,cls,duration){
 const timers=head._obsCueTimers??(head._obsCueTimers={});
 clearTimeout(timers[cls]);head.classList.remove(cls);void head.offsetWidth;head.classList.add(cls);
 timers[cls]=setTimeout(()=>head.classList.remove(cls),duration);
}
function obsEffects(s,fight,winner){
 const prev=obsPrevious;
 const current={key:JSON.stringify([s.game,s.profileId??null,s.mappingFingerprint??null,s.seed,s.random,s.dlc,s.cards.map(c=>[c.id,c.icon,c.branch])]),count:s.count,deaths:s.deaths,showDeaths:s.showDeaths,fight:fight?.id??0,display:fight?'fight:'+fight.id:winner?'win:'+winner.id:'idle',done:new Set(s.cards.filter(c=>c.done).map(c=>c.id))};
 obsPrevious=current;
 const head=$('obshead');
 if(part!=='row')head.classList.toggle('obs-idle',!fight&&!winner);
 if(!prev||prev.key!==current.key){
  if(prev){head.classList.remove('obs-win-from-fight');for(const el of document.querySelectorAll('#obs .obs-just-won')){el.classList.remove('obs-just-won');clearTimeout(el._obsWinTimer);}for(const cls of ['obs-head-change','obs-head-death']){head.classList.remove(cls);clearTimeout(head._obsCueTimers?.[cls]);}for(const el of document.querySelectorAll('#obs img,#obsCount,#obsDeaths,#obshead .obs-copy'))if(el._obsMotion){el._obsMotion.cancel();el._obsMotion=null;}}
  return;
 }
 const won=s.count>prev.count;
 const entry=current.fight&&current.fight!==prev.fight;
 if(part!=='row'){
  if(entry&&!won){head.classList.remove('obs-just-won','obs-win-from-fight');clearTimeout(head._obsWinTimer);}
  if(current.display!==prev.display){
   const sameBossVictory=won&&prev.fight&&winner?.id===prev.fight;
   if(!sameBossVictory)obsMotion($('obsIcon'),[{opacity:.4,transform:'translateX(-4px)'},{opacity:1,transform:'translateX(0)'}],{duration:480,easing:'ease-out'});
   else if($('obsIcon')._obsMotion){$('obsIcon')._obsMotion.cancel();$('obsIcon')._obsMotion=null;}
   obsMotion(head.querySelector('.obs-copy'),[{opacity:.25,transform:'translateX(7px)'},{opacity:1,transform:'translateX(0)'}],{duration:520,easing:'ease-out'});
   obsHeadCue(head,'obs-head-change',950);
  }
  if(won){
   obsMotion($('obsCount'),[{opacity:.22,transform:'translateY(7px)'},{opacity:1,transform:'translateY(-2px)',offset:.68},{opacity:1,transform:'translateY(0)'}],{duration:460,easing:'ease-out'});
   head.classList.remove('obs-just-won');head.classList.toggle('obs-win-from-fight',!!prev.fight&&!fight);void head.offsetWidth;head.classList.add('obs-just-won');
   clearTimeout(head._obsWinTimer);head._obsWinTimer=setTimeout(()=>head.classList.remove('obs-just-won','obs-win-from-fight'),1500);
  }
  if(s.showDeaths&&prev.showDeaths&&s.deaths>prev.deaths){
   obsHeadCue(head,'obs-head-death',1100);
   obsMotion($('obsDeaths'),[{color:'#ff8271',textShadow:'0 0 9px #fa4b3588',transform:'scale(1.06)'},{color:'#ff8271',textShadow:'0 0 5px #fa4b3544',transform:'scale(1)',offset:.28},{color:getComputedStyle($('obsDeaths')).color,textShadow:'none',transform:'scale(1)'}],{duration:850,easing:'ease-out'});
  }
 }
 if(part!=='head'){
  for(const b of $('obsrow').children){
   const id=Number(b.dataset.id);
   if(current.done.has(id)&&!prev.done.has(id)&&s.count>=prev.count){
    b.classList.remove('obs-just-won');void b.offsetWidth;b.classList.add('obs-just-won');
    clearTimeout(b._obsWinTimer);b._obsWinTimer=setTimeout(()=>b.classList.remove('obs-just-won'),1250);
   }
   if(id===current.fight&&entry)obsMotion(b.querySelector('.art img'),[{transform:'scale(.97)'},{transform:'scale(1.05)',offset:.42},{transform:'scale(1)'}],{duration:500,easing:'ease-out'});
  }
 }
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
  const stats=s.goalKind==='custom'?tr('ЦЕЛЬ','GOAL'):s.goalKind==='main'||(game==='er'&&s.goal===44)?tr('ОСНОВНЫЕ','MAIN'):s.goalKind==='final'||s.goal===1?tr('ФИНАЛ','FINAL'):s.arenaMode?tr('АРЕНЫ','ARENAS'):tr('БОССЫ','BOSSES');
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

/* Extra OBS source: scoped, spoiler-free, identity-stable history. The
   detector remains the only authority for completion/counters. */
const epsWide=(()=>{
 const Q='?';
 let scope='',oldDlc=null,initialized=false,oldCount=0,oldDeaths=0,oldShowDeaths=false,
     oldFocus=new Set(),entries=new Map(),arrows=new Map(),lastState=null,lastGeometry=null,serial=0,offline=false;
 const root=()=>$('obswide'),stage=()=>$('wideStage');
 const el=(tag,cls,text)=>{const n=node(tag,text);n.className=cls;return n};
 const keyFor=c=>String(c.arena??c.id)+':'+String(c.source??c.id);
 const text=(n,t)=>{t=String(t);if(n.textContent!==t)n.textContent=t;};
 const reduced=()=>window.matchMedia('(prefers-reduced-motion: reduce)').matches;
 let wideNameFitKey='';
 function fitWideName(){
  if(!document.body.classList.contains('wide-layout-above'))return;
  const n=$('wideName');if(!n||!n.clientWidth)return;
  const key=n.textContent+'|'+n.clientWidth;if(key===wideNameFitKey)return;wideNameFitKey=key;
  n.classList.remove('wide-name-wrap');n.style.fontSize='';
  let px=Math.floor(parseFloat(getComputedStyle(n).fontSize));
  while(n.scrollWidth>n.clientWidth+1&&px>17){n.style.fontSize=(--px)+'px';}
  if(n.scrollWidth>n.clientWidth+1)n.classList.add('wide-name-wrap');
 }

 function makeEntry(key,c){
  const outer=el('div','wide-entry'+(key===Q?' wide-question':''));outer.dataset.key=key;
  const slot=el('div','wide-slot'),windowEl=el('div','wide-window');
  if(key===Q){windowEl.append(el('span','wide-q','?'));}
  else{
   const reel=el('div','wide-reel'),unknown=el('span','wide-q','?'),im=el('img','wide-portrait');
   im.alt='';portrait(im,c.icon);const art=el('div','wide-art');art.append(im);reel.append(unknown,art);windowEl.append(reel);
   const mark=el('span','wide-check','✓');slot.append(mark);
   const sparks=el('span','wide-sparks');
   for(let i=0;i<12;i++){
    const dot=el('i','wide-ember');const a=i*Math.PI/6, r=30+(i%3)*7;
    dot.style.setProperty('--dx',Math.round(Math.cos(a)*r)+'px');dot.style.setProperty('--dy',Math.round(Math.sin(a)*r*.72)+'px');dot.style.setProperty('--delay',(i%4)*22+'ms');sparks.append(dot);
   }slot.append(sparks);
  }
  slot.append(windowEl);outer.append(slot);stage().append(outer);
  const entry={outer,slot,window:windowEl,x:0,done:false,timer:0};entries.set(key,entry);return entry;
 }
 function dropEntry(k,e){clearTimeout(e.timer);e.outer.remove();entries.delete(k);}
 // The same diamond + carved chevron path geometry as the ER roulette.
 function addArrow(key){
  const n=el('span','wide-arrow'),suffix='wide'+(++serial),gold='g'+suffix,gem='m'+suffix;
  n.innerHTML='<svg viewBox="0 0 74 58" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><defs><linearGradient id="'+gold+'" x1="0" y1="0" x2="0.22" y2="1"><stop stop-color="#fff0b6"/><stop offset=".23" stop-color="#e4c078"/><stop offset=".48" stop-color="#b58a43"/><stop offset=".62" stop-color="#77511e"/><stop offset="1" stop-color="#d5aa5e"/></linearGradient><linearGradient id="'+gem+'" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#f8dfa3"/><stop offset=".55" stop-color="#b88a43"/><stop offset="1" stop-color="#795520"/></linearGradient></defs><path d="M4 29 18 15 32 29 18 43Z" fill="url(#'+gem+')" stroke="#382915" stroke-width="1"/><path d="M34 6 68 29 34 52 46 29Z" fill="url(#'+gold+')" stroke="#493417" stroke-width="1" stroke-linejoin="round"/><path d="M34 6 65 29" fill="none" stroke="#f8dda0" stroke-opacity=".85" stroke-width=".75" stroke-linecap="round"/><path d="M18 24 l5 5 -5 5 -5 -5Z" fill="#ffe5a0" opacity=".8"/></svg>';
  stage().append(n);arrows.set(key,n);return n;
 }
 function reset(){
  for(const [k,e] of entries)dropEntry(k,e);
  for(const a of arrows.values())a.remove();arrows.clear();oldFocus.clear();initialized=false;lastGeometry=null;
 }
 function geometry(s,allCount,items,focus,question,baseline,won){
  // Use one stable card scale for the entire current roster. Reserve enough
  // room for the largest DS3 randomizer (29 distinct mapped cards).
  const width=Math.max(1,root().clientWidth);
  const large=document.body.classList.contains('wide-layout-icons')||document.body.classList.contains('wide-layout-above');
  const nominal=Math.max(1,s.total+(s.random?(s.game==='ds3'?4:1):0));
  // Stable portrait size from 29-slot capacity; independently distribute spacing
  // across the actual run so all completed portraits reach both safe margins.
  const layoutCount=items.length>0&&s.count>=s.total&&!question?items.length:Math.max(nominal,items.length+(question?1:0));
  const leftLimit=Math.floor(layoutCount/2);
  const capacity=Math.max(nominal,29,layoutCount);
  const baseStep=Math.max(1,Math.min(large?96:66,Math.floor((width-20)/capacity)));
  const card=Math.max(1,Math.floor(baseStep*(large?.92:52/66)));
  const edge=Math.min(10,Math.max(1,Math.floor(width*.004)));
  const step=layoutCount>1?Math.max(card+1,(width-edge*2-card)/(layoutCount-1)):baseStep;
  const arrow=Math.max(1,Math.min(16,Math.floor(step-card-1)));
  root().style.setProperty('--wide-card',card+'px');
  root().style.setProperty('--wide-arrow',arrow+'px');
  let activeTail=0;
  for(let i=items.length-1;i>=0&&focus.has(items[i].key);i--)activeTail++;
  const archived=items.length-activeTail,left=Math.min(archived,leftLimit);
  // Odd rows remain exactly centered. Even rows gain half a gap once
  // the left half is full, allowing equally sized edge margins at completion.
  const offset=layoutCount%2===0&&left===leftLimit&&items.length>0?step/2:0;
  const position=i=>Math.round((i-left)*step+offset);
  const positions=items.map((item,i)=>({key:item.key,x:position(i)}));
  if(question)positions.push({key:Q,x:position(items.length)});
  const smoothMotion=initialized&&!baseline&&!reduced();
  for(const p of positions){
   const e=entries.get(p.key);if(!e)continue;
   if(!smoothMotion||!e.outer.dataset.positioned)e.outer.classList.add('wide-snap');
   else e.outer.classList.remove('wide-snap');
   e.outer.style.setProperty('--slide-delay',smoothMotion&&won?'220ms':'0ms');
   e.outer.style.setProperty('--x',p.x+'px');e.x=p.x;e.outer.dataset.positioned='1';
  }
  const linkKeys=new Set();
  for(let i=1;i<positions.length;i++){
   const a=positions[i-1],b=positions[i],k=a.key+'>'+b.key;
   linkKeys.add(k);const n=arrows.get(k)||addArrow(k);
   n.classList.toggle('wide-snap',!smoothMotion);n.style.setProperty('--x',((a.x+b.x)/2)+'px');
   n.style.setProperty('--slide-delay',smoothMotion&&won?'220ms':'0ms');
   n.classList.toggle('wide-dim',b.key===Q);
  }
  for(const [k,a] of arrows)if(!linkKeys.has(k)){a.remove();arrows.delete(k);}
  const range=positions.map(p=>p.x),half=Math.min(width/2,Math.max(180,Math.floor(width*.18)));
  const low=Math.max(-width/2,Math.min(-half,...range.map(x=>x-card/2-28)));
  const high=Math.min(width/2,Math.max(half,...range.map(x=>x+card/2+28)));
  const shade=$('wideShade');
  shade.classList.toggle('wide-snap',!smoothMotion);shade.style.setProperty('--slide-delay',smoothMotion&&won?'220ms':'0ms');
  shade.style.left=(width/2+low)+'px';shade.style.width=(high-low)+'px';
  lastGeometry={s,allCount,items,focus,question};
 }
 function render(s){
  const r=root();if(!r)return;
  const nextScope=JSON.stringify([s.game,s.profileId,s.mappingFingerprint,s.seed,s.random]);
  const baseline=!initialized||nextScope!==scope||oldDlc!==s.dlc||offline;
  if(nextScope!==scope||oldDlc!==s.dlc){reset();scope=nextScope;oldDlc=s.dlc;}
  offline=false;r.classList.remove('wide-offline');lastState=s;
  r.dataset.approximate=String(!!s.wideHistoryApproximate||!Array.isArray(s.wideHistory));
  r.title=r.dataset.approximate==='true'?tr('Порядок старых или импортированных побед приблизительный.','Order of older or imported victories is approximate.'):'';
  const byId=new Map(s.cards.map(c=>[c.id,c])),activeIds=new Set(s.active??[]);
  const confirmedAlternatives=new Set(s.game==='ds1'?s.cards.filter(c=>c.branch&&c.done).map(c=>c.arena):[]);
  const eligible=c=>c&&!(s.game==='ds1'&&c.branch&&!c.done&&confirmedAlternatives.has(c.arena));
  const groups=new Map();
  for(const c of s.cards){if(!eligible(c))continue;
   const key=keyFor(c),g=groups.get(key)||{key,ids:[],card:c,active:false,done:false};
   g.ids.push(c.id);g.done||=c.done;g.active||=activeIds.has(c.id)&&!c.done;
   if(activeIds.has(c.id))g.card=c;groups.set(key,g);
  }
  const order=[];const orderedKeys=new Set();
  const add=id=>{const c=byId.get(id);if(!eligible(c))return;const key=keyFor(c);if(!orderedKeys.has(key)&&groups.has(key)){orderedKeys.add(key);order.push(groups.get(key))}};
  for(const id of s.wideHistory??[])add(id);
  // An old build may supply no journal, or a fresh manual edit can appear
  // before a journal update. Only already-revealed facts are legal fallback.
  for(const c of s.cards){if(c.done)add(c.id);}
  for(const id of activeIds)add(id);
  const remaining=new Set(order.map(g=>g.key));
  let won=false;
  for(const g of order){g.active=g.active&&!g.done;if(!baseline&&g.done&&!entries.get(g.key)?.done)won=true;}
  const focus=new Set();
  for(let i=order.length-1;i>=0;i--){
   const g=order[i];if(!g.active)break;
   if(baseline||oldFocus.has(g.key)||!entries.has(g.key))focus.add(g.key);else break;
  }
  const anyActive=order.some(g=>g.active),allCount=Math.max(1,groups.size),
        question=!anyActive&&s.count<s.total&&order.length<allCount&&s.cards.length>0;
  if(question)remaining.add(Q);
  for(const [k,e] of entries)if(!remaining.has(k))dropEntry(k,e);
  for(const g of order){
   const fresh=!entries.has(g.key);const e=entries.get(g.key)||makeEntry(g.key,g.card);
   const wasDone=e.done;e.done=g.done;
   e.outer.dataset.id=String(g.card.id);e.outer.dataset.arena=String(g.card.arena??g.card.id);
   e.outer.dataset.source=String(g.card.source??g.card.id);
   e.outer.title=cardTitle(g.card);
   portrait(e.outer.querySelector('.wide-portrait'),g.card.icon);
   e.outer.classList.toggle('won',g.done);e.outer.classList.toggle('active',g.active);
   if(fresh&&!baseline&&g.active&&!reduced())e.outer.classList.add('wide-reveal');
   if(!baseline&&g.done&&!wasDone&&!reduced()){
    e.outer.classList.remove('wide-reveal','wide-just-won');void e.outer.offsetWidth;e.outer.classList.add('wide-just-won');
    clearTimeout(e.timer);e.timer=setTimeout(()=>e.outer.classList.remove('wide-just-won'),1100);
   }else if(!g.done){clearTimeout(e.timer);e.outer.classList.remove('wide-just-won');}
  }
  if(question&&!entries.has(Q)){
   const q=makeEntry(Q);if(!baseline&&!reduced())q.outer.classList.add('wide-arrive');
  }
  geometry(s,allCount,order,focus,question,baseline,won);
  oldFocus=focus;
  text($('wideBossLabel'),tr('БОССЫ','BOSSES'));text($('wideScore'),String(s.count).padStart(2,'0')+' / '+s.total);
  $('wideDeathGroup').hidden=!s.showDeaths;text($('wideDeathLabel'),tr('СМЕРТИ','DEATHS'));text($('wideDeaths'),s.deaths);
  const current=order.find(g=>g.active),last=byId.get(s.last);
  const lastWin=last?.done?last:[...order].reverse().find(g=>g.done)?.card;
  const status=current?tr('СЕЙЧАС В БОЮ','IN BATTLE'):lastWin?tr('ПОСЛЕДНЯЯ ПОБЕДА','LAST VICTORY'):tr('ОЖИДАНИЕ','WAITING');
  $('wideStatus').classList.toggle('wide-fighting',!!current);text($('wideStatus'),status);
  text($('wideName'),current?cardTitle(current.card):lastWin?cardTitle(lastWin):tr('Неизвестный босс','Unknown boss'));fitWideName();
  if(!baseline&&s.count>oldCount)obsMotion($('wideScore'),[{opacity:.25,transform:'translateY(4px)'},{opacity:1,transform:'translateY(0)'}],{duration:420,easing:'ease-out'});
  if(!baseline&&s.showDeaths&&oldShowDeaths&&s.deaths>oldDeaths)obsMotion($('wideDeaths'),[{textShadow:'0 0 9px #ff6048',transform:'scale(1.09)'},{textShadow:'0 1px 3px #000',transform:'none'}],{duration:700,easing:'ease-out'});
  oldCount=s.count;oldDeaths=s.deaths;oldShowDeaths=s.showDeaths;initialized=true;
 }
 function disconnect(){
  offline=true;const r=root();if(!r)return;r.classList.add('wide-offline');
  for(const e of entries.values()){e.outer.classList.remove('active','wide-reveal','wide-just-won');clearTimeout(e.timer);}
  $('wideStatus').classList.remove('wide-fighting');text($('wideStatus'),tr('НЕТ СВЯЗИ','CONNECTION LOST'));
 }
 window.addEventListener('resize',()=>{if(!obs||part!=='wide'||!lastGeometry)return;const g=lastGeometry;geometry(g.s,g.allCount,g.items,g.focus,g.question,true,false);fitWideName();});
 return {render,disconnect};
})();

function update(s){const third=s.game==='ds3';const rosterOrder=third?ds3Order:ds1Order;s.cards.sort((a,b)=>rosterOrder.indexOf(a.icon)-rosterOrder.indexOf(b.icon));state=s;lang=obs&&["ru","en"].includes(query.get("lang"))?query.get("lang")==="en":s.en;document.body.classList.toggle('ds3',third);const bonfire=third?25:26,world=third?tr('Лотрик','Lothric'):tr('Лордран','Lordran'),title=third?'DARK SOULS III':'DARK SOULS REMASTERED';document.documentElement.lang=lang?'en':'ru';if(obs&&part==='wide'){epsWide.render(s);return;}if(obs&&part!=='row')epsSpeedrun.set(!!s.timerOverlay,s.game,lang,s.profileId,JSON.stringify([s.profileId,s.mappingFingerprint,s.seed,s.random,s.dlc]));if(!obs&&$('timerWidget'))$('timerWidget').checked=!!s.timerOverlay;if(!obs&&$('deathMode')){$('deathMode').value=s.deathAuto?'1':'0';$('deathModeStatus').hidden=!s.deathAuto;$('deathModeStatus').textContent=s.deathAutoReady?tr('Активен','Active'):tr('Ожидание','Waiting');$('deathModeStatus').classList.toggle('ready',!!s.deathAutoReady);$('deathModeStatus').title=$('deathModeStatus').textContent;}if(!obs)document.querySelectorAll('[data-ru]').forEach(x=>{const t=lang?x.dataset.en:x.dataset.ru;if(x.textContent!==t)x.textContent=t;});const score=String(s.count).padStart(2,'0')+' / '+s.total;const fight=s.cards.find(x=>s.active?.includes(x.id));const selected=s.cards.find(x=>x.id===s.selected);const winner=s.cards.find(x=>x.id===s.last&&x.done);const c=fight||selected||winner;if(obs){if(part!=='row'){const active=fight||winner;portrait($('obsIcon'),active?.icon??bonfire);$('obshead').classList.toggle('is-fighting',!!fight);$('obsLabel').textContent=fight?tr('Сейчас в бою','In battle'):winner?tr('Последняя победа','Last victory'):title;$('obsName').textContent=active?(cardTitle(active)):world;$('obsWinsLabel').textContent=tr('Победы','Victories');$('obsCount').textContent=String(s.count).padStart(2,'0');$('obsTotal').textContent=' / '+s.total;$('obsDeaths').hidden=!s.showDeaths;$('obsDeaths').textContent=tr('Смерти: ','Deaths: ')+s.deaths;}if(part!=='head'){const key=JSON.stringify([s.game,lang,s.random,s.cards.map(x=>[x.id,x.icon,x.branch])]);if(key!==lastRoster){$('obsrow').replaceChildren(...s.cards.map(x=>card(x,true)));lastRoster=key;fitObsRow();}else{for(const b of $('obsrow').children){const item=s.cards.find(x=>x.id===Number(b.dataset.id));if(item)decorate(b,item);}}}obsEffects(s,fight,winner);return;}
 $('gameLabel').textContent='ENDINSY / '+title;$('gameTitle').textContent=third?tr('Угасающий огонь','The Fire Fades'):tr('Первородное пламя','The First Flame');$('ds1').classList.toggle('active',!third);$('ds3').classList.toggle('active',third);$('dlcLabel').textContent=third?tr('Дополнения','Expansions'):tr('Олачилль','Oolacile');if($('timerLink'))$('timerLink').href='/timer?game='+s.game;$('obsHeadLink').href='/obs?part=head&game='+s.game;$('obsRowLink').href='/obs?part=row&game='+s.game;$('obsWideLink').href='/obs?part=wide&layout=above&game='+s.game;$('obsWideIconsLink').href='/obs?part=wide&layout=icons&game='+s.game;$('obsWideStatsLink').href='/obs?part=wide&layout=stats&game='+s.game;$('obsFullLink').href='/obs?game='+s.game;$('footerGame').textContent=third?'TRACKER · THE FIRE FADES':'TRACKER · THE FIRST FLAME';$('status').textContent=!s.auto?tr('Автосчёт выключен','Auto tracking off'):s.status;$('status').classList.toggle('running',s.auto);if(!erVisible)document.title='Endinsy Pixel Souls — '+title;$('status').classList.remove('error');if($('info'))$('info').textContent=s.auto?tr('Автосчёт активен · чтение памяти игры','Auto tracking active · game memory'):tr('Нажмите «Автосчёт Windows», затем переключитесь в игру.','Click Windows auto tracking, then switch to the game.');$('subtitle').textContent=(s.random?tr('Рандомайзер · Сид ','Randomizer · Seed ')+s.seed:tr('Обычная игра','Vanilla'))+' / '+tr('Зачёт ','Progress ')+score;characterUiRender(s);$('vanilla').classList.toggle('active',!s.random);$('random').classList.toggle('active',s.random);$('vanilla').setAttribute('aria-pressed',String(!s.random));$('random').setAttribute('aria-pressed',String(s.random));$('lang').value=s.en?'en':'ru';$('score').textContent=score;renderExactMeter(s.total,s.count);$('baseCount').textContent=portraitCount(s.cards.filter(c=>!c.dlc).length);$('dlcCount').textContent=portraitCount(s.cards.filter(c=>c.dlc).length);$('deaths').textContent=s.deaths;epsFitDeathCount();$('deathStat').hidden=!s.showDeaths;$('showDeaths').checked=s.showDeaths;$('dlc').checked=s.dlc;$('dlcArea').hidden=!s.cards.some(x=>x.dlc);portrait($('heroIcon'),c?c.icon:bonfire);$('dashboard').classList.toggle('is-fighting',!!fight);$('heroName').textContent=c?(cardTitle(c)):world;$('heroTag').textContent=fight?tr('СЕЙЧАС В БОЮ','IN BATTLE'):selected?tr('РУЧНАЯ ЦЕЛЬ · НЕ БОЙ','MANUAL TARGET · NOT COMBAT'):winner?tr('ПОБЕЖДЁН','DEFEATED'):title;$('heroSub').textContent=fight?tr('Обнаружена активная полоса здоровья','Active boss gauge detected'):selected?tr('Выбрано вручную, не статус боя','Manually selected, not combat status'):winner?tr('Последняя победа','Last victory'):tr('Нет активного боя','No active battle');$('auto').textContent=s.auto?tr('Остановить автосчёт','Stop auto tracking'):tr('Автосчёт Windows','Windows auto tracking');$('auto').classList.toggle('active',s.auto);$('import').disabled=!s.readable;$('win').disabled=!s.selected;$('hint').textContent=s.cards.some(c=>c.pending)?tr('Пунктир: новый флаг, нужна ручная проверка','Dashed: candidate flag, verify manually'):tr('Текущий бой по игровой полоске здоровья.','Active fight from game boss gauge.');
 const key=JSON.stringify([s.game,s.cards.map(x=>[x.id,x.icon,x.ru,x.en,x.dlc,x.branch]),lang]);if(key!==lastRoster){$('base').replaceChildren(...s.cards.filter(x=>!x.dlc).map(x=>card(x)));$('extra').replaceChildren(...s.cards.filter(x=>x.dlc).map(x=>card(x)));$('target').replaceChildren(new Option(tr('Выбрать босса','Select boss'),'0'),...s.cards.map(c=>new Option((cardTitle(c)),c.id)));lastRoster=key;}else{for(const b of document.querySelectorAll('#base .card,#extra .card')){const item=s.cards.find(x=>x.id===Number(b.dataset.id));if(item)decorate(b,item);}}$('target').value=String(s.selected);if(document.activeElement!==$('folder'))$('folder').value=s.folder;
}
function epsDisconnected(){if(obs&&part==='wide'){epsWide.disconnect();return;}if(obs&&part!=='row')epsSpeedrun.disconnect();
 const msg=tr('Трекер не отвечает','Tracker not responding');
 if(obs){obsPrevious=null;const head=$('obshead');head.classList.remove('is-fighting','obs-just-won','obs-win-from-fight','obs-head-change','obs-head-death');$('obsLabel').textContent=tr('НЕТ СВЯЗИ','CONNECTION LOST');}
 else{$('status').textContent=msg;$('status').classList.add('error');$('dashboard').classList.remove('is-fighting');$('heroTag').textContent=tr('НЕТ СВЯЗИ','CONNECTION LOST');$('heroSub').textContent=tr('Последнее состояние сохранено','Last known state');}
 for(const c of document.querySelectorAll('.card.fighting,.card.focus,.card.obs-just-won'))c.classList.remove('fighting','focus','obs-just-won');
}
async function refresh(){if(shutdownFinished||shutdownPending||busy||refreshing||erVisible)return;refreshing=true;const baseRevision=revision;const controller=new AbortController();const timeout=setTimeout(()=>controller.abort(),3500);try{const r=await fetch(obs?'/state/'+obsGame:state?.game?'/state/'+state.game:'/state',{cache:'no-store',signal:controller.signal});if(!r.ok)throw Error('Connection');const raw=await r.text();if(!busy&&baseRevision===revision&&raw!==lastRaw){update(JSON.parse(raw));lastRaw=raw;}}catch(e){if(!busy&&baseRevision===revision){lastRaw=null;epsDisconnected();}}finally{clearTimeout(timeout);refreshing=false;}}
function lockDsWrites(){
 if(obs)return ()=>{};
 const controls=[...document.querySelectorAll('#dashboard button:not(#ds1):not(#ds3):not(#er),#dashboard input,#dashboard select,#target')].map(el=>[el,el.disabled]);
 for(const [el] of controls)el.disabled=true;
 $('dashboard').setAttribute('aria-busy','true');let unlocked=false;return ()=>{if(unlocked)return;unlocked=true;for(const [el,disabled] of controls)el.disabled=disabled;$('dashboard').removeAttribute('aria-busy');};
}
async function act(cmd,value=''){
 if(shutdownFinished||shutdownPending)return;
 if(busy){if(!obs)alert(tr('Предыдущее действие ещё выполняется.','Previous action is still pending.'));return;}
 if(!state&&cmd!=='game'&&cmd!=='stop')return;
 if(!obs&&['mode','new','folder','browse','game'].includes(cmd)&&$('profilePanel')){$('profilePanel').hidden=true;historyGame='';}
 // A delayed request belongs only to the game and profile displayed at click time.
 const profile=String(state?.profileId??''),unscoped=cmd==='game'||cmd==='stop';
 // A malformed or legacy snapshot must not silently bypass the profile guard.
 if(!unscoped&&(!['ds1','ds3'].includes(state?.game)||!/^(0|[1-9]\d*)$/.test(profile))){if(!obs)alert(tr('Не удалось определить профиль. Дождись обновления трекера.','Cannot determine the profile. Wait for the tracker to refresh.'));return;}
 const scope=unscoped?'':'?game='+encodeURIComponent(state.game)+'&profile='+encodeURIComponent(profile);
 if(cmd==='win'&&!value){if(!state?.selected)return;value=String(state.selected);}
 busy=true;revision++;lastRaw=null;const unlock=lockDsWrites();const controller=new AbortController(),timeout=setTimeout(()=>controller.abort(),20000);
 try{const r=await fetch('/action/'+cmd+scope,{method:'POST',headers:{'X-Endinsy-Local':'1','Content-Type':'text/plain'},body:value,signal:controller.signal});if(!r.ok)throw Error(await r.text());const next=await r.json();unlock();update(next);}catch(e){if(e.name==='AbortError'){alert(tr('Ответ не получен. Перед повтором проверь текущее состояние: действие могло выполниться.','No response. Check current state before retrying: the action may have succeeded.'));}else alert(e.message);}finally{clearTimeout(timeout);unlock();busy=false;}
}
const ER_ORIGIN='http://127.0.0.1:17848';
let shutdownPending=false,shutdownFinished=false;
async function shutdownPixelSouls(){
 if(obs||shutdownPending||shutdownFinished)return;
 if(busy){alert(tr('Дождись завершения текущего действия.','Wait for the pending action to finish.'));return;}
 if(!confirmText('Выключить Pixel Souls? Прогресс и таймеры всех трёх игр будут сохранены, оба трекера завершат работу.','Shut down Pixel Souls? Progress and timers for all three games will be saved and both engines will stop.'))return;
 shutdownPending=true;revision++;lastRaw=null;
 const unlock=lockDsWrites(),wasInert=erFrame?.inert;if(erFrame)erFrame.inert=true;
 const controller=new AbortController(),timeout=setTimeout(()=>controller.abort(),20000);
 try{
  const r=await fetch('/action/shutdown-all',{method:'POST',headers:{'X-Endinsy-Local':'1','Content-Type':'text/plain'},body:'',signal:controller.signal});
  if(!r.ok)throw Error(await r.text());
  const result=await r.json();
  if(result.shutdown!=='accepted'||!['accepted','offline'].includes(result.er))throw Error(tr('Неизвестный ответ сервера.','Unexpected server response.'));
  shutdownFinished=true;
  alert(result.er==='offline'?tr('Прогресс Dark Souls сохранён. Трекер Elden Ring уже недоступен. Pixel Souls завершает работу.','Dark Souls progress saved. Elden Ring was already unavailable. Pixel Souls is shutting down.'):tr('Прогресс и таймеры сохранены. Оба трекера приняли команду выключения.','Progress and timers saved. Both engines accepted shutdown.'));
 }catch(e){alert(tr('Выключение не подтверждено. Проверь состояние; можно повторить. ','Shutdown not confirmed. Check status; you can retry. ')+e.message);}
 finally{clearTimeout(timeout);shutdownPending=false;if(!shutdownFinished){unlock();if(erFrame)erFrame.inert=wasInert;refresh();}}
}

function preloadEr(){
 if(erFrame)return;
 erFrame=document.createElement('iframe');erFrame.className='eps-er-frame';erFrame.title='Elden Ring';erFrame.setAttribute('aria-hidden','true');erFrame.inert=true;
 erFrame.src=ER_ORIGIN+'/?embedded=1';document.body.append(erFrame);
 window.addEventListener('message',e=>{
  if(e.origin!==ER_ORIGIN||e.source!==erFrame.contentWindow||!e.data||typeof e.data!=='object')return;
  if(e.data.type==='eps-shutdown-all'&&erVisible){shutdownPixelSouls();return;}
  if(e.data.type==='eps-er-ready'){erReady=true;erNeedsReload=false;if(erWanted)showEr();}
  if(e.data.type==='eps-select-ds'&&(e.data.game==='ds1'||e.data.game==='ds3')&&erVisible)showDs(e.data.game);
 });
}
function frameSignal(visible){if(erFrame&&erReady)erFrame.contentWindow.postMessage({type:'eps-er-visibility',visible},ER_ORIGIN);}
function showEr(){
 if(shutdownPending||shutdownFinished)return;
 erWanted=true;navEpoch++;preloadEr();
 if(erNeedsReload){erNeedsReload=false;erFrame.src=ER_ORIGIN+'/?embedded=1';}
 if(!erReady){
  if(!erTimeout)erTimeout=setTimeout(()=>{erTimeout=0;if(!erReady&&erWanted){erWanted=false;erNeedsReload=true;alert(tr('Трекер Elden Ring не отвечает. Dark Souls остаётся доступен; можно повторить переключение.','Elden Ring tracker is unavailable. Dark Souls remains available; try switching again.'));}},6500);
  return;
 }
 clearTimeout(erTimeout);erTimeout=0;
 erVisible=true;document.documentElement.classList.add('frame-active');document.body.classList.add('show-er');
 erFrame.inert=false;erFrame.setAttribute('aria-hidden','false');$('dashboard').inert=true;frameSignal(true);
 document.title='Endinsy Pixel Souls — Elden Ring';history.replaceState(null,'','/?game=er');
}
async function showDs(game){
 if(shutdownPending||shutdownFinished)return;
 if($('characterDetails'))$('characterDetails').open=false;if($('profilePanel')){$('profilePanel').hidden=true;historyGame='';}const intent=++navEpoch;erWanted=false;clearTimeout(erTimeout);erTimeout=0;
 // Commit the chosen DS game first; until then leave the existing view painted.
 while(busy&&intent===navEpoch)await new Promise(r=>setTimeout(r,70));
 if(busy||intent!==navEpoch)return;
 await act('game',game);
 if(state?.game!==game||intent!==navEpoch)return;
 erVisible=false;frameSignal(false);document.documentElement.classList.remove('frame-active');document.body.classList.remove('show-er');
 if(erFrame){erFrame.inert=true;erFrame.setAttribute('aria-hidden','true');}
 $('dashboard').inert=false;history.replaceState(null,'','/?game='+game);refresh();
 document.title='Endinsy Pixel Souls — '+(game==='ds3'?'DARK SOULS III':'DARK SOULS REMASTERED');
}
let historyGame='',historyActive='';
async function loadProfileHistory(){
 const game=state?.game,profile=state?.profileId,epoch=navEpoch;if(!game)return;
 const list=$('profileSelect'),restore=$('profileRestore'),message=$('profileMessage');
 historyGame='';restore.disabled=true;list.replaceChildren();message.textContent=tr('Загрузка…','Loading…');
 try{
  const res=await fetch('/history/'+game,{cache:'no-store'});if(!res.ok)throw Error('History unavailable');
  const data=await res.json();if(state?.game!==game||state?.profileId!==profile||navEpoch!==epoch||$('profilePanel').hidden)return;
  historyGame=game;historyActive=String(data.active);
  for(const run of data.runs||[]){
   const label=(run.random?tr('Сид ','Seed ')+run.seed:tr('Обычная игра','Vanilla'))+' · #'+run.id+' · '+tr('Побед: ','Wins: ')+run.count+' · '+tr('Смертей: ','Deaths: ')+run.deaths+(String(run.id)===historyActive?' ✓':'');
   list.add(new Option(label,String(run.id)));
  }
  list.value=historyActive;restore.disabled=!list.value||list.value===historyActive;
  message.textContent=data.pendingLegacy?tr('Старое сохранение защищено: нужен исходный лог.','Legacy save protected: original log needed.'):(!list.options.length?tr('Нет сохранённых забегов','No saved runs'):'');
 }catch(e){if(state?.game===game)message.textContent=tr('Не удалось загрузить историю','Unable to load history');}
}
function bindProfileHistory(){
 $('profileOpen').onclick=()=>{const panel=$('profilePanel');panel.hidden=!panel.hidden;if(!panel.hidden)loadProfileHistory();};
 $('profileSelect').onchange=()=>{$('profileRestore').disabled=!$('profileSelect').value||$('profileSelect').value===historyActive||historyGame!==state?.game;};
 $('profileRestore').onclick=async()=>{const id=$('profileSelect').value;if(busy||!id||historyGame!==state?.game||id===historyActive)return;if(!confirmText('Восстановить выбранный забег? Текущий останется в истории.','Restore the selected run? The current run stays in history.'))return;await act('profile',historyGame+':'+id);await loadProfileHistory();};
}

let characterUiKey='';
function journeyLabel(n){return Number(n)>1?'NG+'+(Number(n)===2?'':String(Number(n)-1)):'NG'}
function characterUiRender(s){
 const root=$('characterControl');if(!root)return;
 const available=!s.random&&Array.isArray(s.characterProfiles);
 root.hidden=!available;$('randomCharacterControl').hidden=available;
 if(!available)return;
 const scope=s.characterScope;
 if(!scope&&s.legacyAvailable)$('subtitle').textContent+=' · '+tr('Старый прогресс без привязки','Unassigned legacy progress');
 $('characterSummary').textContent=scope?scope.name+' · '+journeyLabel(scope.cycle+1):tr('Выбрать персонажа','Choose character');
 if(scope)$('subtitle').textContent+=' · '+scope.name+' · '+journeyLabel(scope.cycle+1);
 const automatic=s.characterIdentity==='auto'&&!!scope;
 if(automatic)$('characterSummary').textContent+=' · '+tr('Авто','Auto');
 let help=s.characterAutoError||s.characterError||(!scope?tr('Выбери или создай профиль персонажа.','Choose or create a character profile.'):s.characterConfirmed?tr('Персонаж подтверждён для этой сессии.','Character confirmed for this session.'):tr('Включи автосчёт, загрузи этого персонажа и подтверди профиль.','Enable detection, load this character, then confirm the profile.'));
 if(automatic)help=tr('Персонаж и цикл определены автоматически. При смене загрузится его профиль.','Character and journey detected automatically. Switching loads the matching profile.');
 $('characterHelp').textContent=help;
 $('characterConfirm').hidden=automatic;
 const key=JSON.stringify([s.game,s.characterProfiles,scope?.id,scope?.cycle,lang]);
 if(key!==characterUiKey){
  characterUiKey=key;const select=$('characterSelect');select.replaceChildren(new Option(tr('Выбрать персонажа','Choose character'),''));
  for(const p of s.characterProfiles)select.add(new Option(p.name+' · #'+String(p.id).slice(0,10),String(p.id)));
  select.value=scope?String(scope.id):'';
  if(scope)$('characterCycle').value=scope.cycle+1;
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
 $('characterSelectBtn').onclick=()=>{const id=$('characterSelect').value,c=cycle();if(id&&c)act('character/select',state.game+':'+id+'\t'+(c-1));else alert(tr('Укажи персонажа и цикл.','Choose a character and journey.'));};
 $('characterCreate').onclick=async()=>{const n=$('characterName').value.trim(),c=cycle();if(!n||!c||/[\r\n\t]/.test(n))return alert(tr('Укажи имя и цикл.','Enter a name and journey.'));await act('character/create',state.game+':'+(c-1)+'\t'+n);$('characterName').value=''};
 $('characterConfirm').onclick=()=>{if(confirm(tr('В игре загружен выбранный персонаж и цикл?','Is the selected character and journey loaded?')))act('character/confirm',state.game+':')};
 $('characterLegacy').onclick=()=>act('character/legacy',state.game+':');
 $('characterImport').onclick=()=>{if(confirm(tr('Перенести старый прогресс в этот профиль? Исходная копия сохранится.','Import legacy progress to this profile? The original is kept.')))act('character/import-legacy',state.game+':')};
}


function bindDashboard(){bindProfileHistory();bindCharacterUi();if($('deathMode'))$('deathMode').onchange=async()=>{const v=$('deathMode').value;await act('death-mode',v);$('deathMode').value=state?.deathAuto?'1':'0';};if($('timerWidget'))$('timerWidget').onchange=async()=>{const v=$('timerWidget').checked;await act('timer-widget',v?'1':'0');$('timerWidget').checked=!!state?.timerOverlay;};
 const erButton=document.getElementById('er');if(erButton)erButton.onclick=showEr;const direct=query.get('game');
 if(direct==='ds1'||direct==='ds3')act('game',direct);
 $('ds1').onclick=()=>showDs('ds1');$('ds3').onclick=()=>showDs('ds3');
 document.documentElement.classList.add('dashboard-root');
 preloadEr();if(direct==='er')showEr();
 $('folderSave').onclick=()=>{if(confirmText('Загрузить выбранный лог? Прогресс прежнего профиля сохранится.','Load selected log? Previous profile progress is saved.'))act('folder',$('folder').value);};
 $('browse').onclick=()=>{if(confirmText('Загрузить последний лог выбранной папки? Прежний прогресс сохранится.','Load latest log in selected folder? Previous progress is saved.'))act('browse');};
 $('vanilla').onclick=()=>{if(!state)return;if(state.random)act('mode','vanilla');};
 $('random').onclick=()=>{if(!state)return;if(!state.folder){$('folderDetails').open=true;return;}if(!state.random)act('mode','random');};
 $('new').onclick=()=>{if(confirmText('Начать новый забег? Текущий будет сохранён в истории. Для того же сида смерти +1, для нового — 0.','Start a new run? The current run will be archived. Same seed: deaths +1; new seed: 0.'))act('new');};
 $('target').onchange=()=>act('select',$('target').value);$('win').onclick=()=>act('win');$('undo').onclick=()=>act('undo');$('plus').onclick=()=>act('plus');$('minus').onclick=()=>act('minus');$('edit').onclick=()=>{if(!state)return;if($('deathInput')){$('deathInput').value=state.deaths;return;}const v=prompt(tr('Введите количество смертей','Enter death count'),state.deaths);if(v!==null&&/^\d+$/.test(v)&&Number(v)<=999999)act('death',v);};if($('deathSave'))$('deathSave').onclick=()=>{const v=$('deathInput').value;if(/^\d+$/.test(v)&&Number(v)<=999999){act('death',v);$('deathDetails').open=false;}};$('deathReset').onclick=()=>act('death-reset');$('lang').onchange=()=>act('lang',$('lang').value);$('dlc').onchange=()=>act('dlc',$('dlc').checked?'1':'0');$('showDeaths').onchange=()=>act('show-deaths',$('showDeaths').checked?'1':'0');
 $('auto').onclick=()=>{if(!state)return;if(state.auto)act('auto','0');else if(confirmText('Игра офлайн? Загруженный персонаж и сид соответствуют этому забегу? Чтение только памяти.','Offline game? Character and seed match this run? Read-only memory.'))act('auto','1');};
 $('import').onclick=()=>{if(confirmText('Импортировать установленные флаги текущего персонажа, включая исследовательские?','Import current character flags, including candidate flags?'))act('import');};$('stop').onclick=shutdownPixelSouls;
}
if(!obs){bindDashboard();
 document.addEventListener('keydown',e=>{if(erVisible||erWanted||!state||e.repeat||e.target?.matches?.('input,textarea,select,[contenteditable=true]'))return;if(e.ctrlKey&&e.altKey&&e.key==='F10'){e.preventDefault();act('win');}if(e.ctrlKey&&e.altKey&&e.key==='F9'){e.preventDefault();act('undo');}});
}
refresh();setInterval(refresh,1000);
