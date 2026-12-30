'use strict';
const q=new URLSearchParams(location.search),obs=location.pathname==='/timer-obs',game=location.port==='17848'?'er':q.get('game')==='ds3'?'ds3':'ds1';
const overlayLayout=obs&&['splits','clock'].includes(q.get('layout'))&&(q.get('layout')!=='splits'||document.getElementById('splitBoard'))?q.get('layout'):'';
document.body.classList.add(game);if(obs)document.body.classList.add('overlay');if(overlayLayout)document.body.classList.add(overlayLayout+'-overlay');
const $=id=>document.getElementById(id);
if(overlayLayout==='splits')$('splitBoard').hidden=false;
let english=q.get('lang')==='en',state=null,received=0,pending=false,requesting=false,epoch=0,lastList='',lastTime=-1,interpolateFrom=0;
// Track only authoritative server responses. Synthetic connection loss must
// never look like a new run or arm a second finish celebration.
let officialScope=null,officialStatus=null,finishTimer=0;
function clearFinishCelebration(){
 clearTimeout(finishTimer);finishTimer=0;
 document.body.classList.remove('finish-celebrating');
 $('finishSparks').replaceChildren();
}
function celebrateFinish(){
 clearFinishCelebration();
 if(window.matchMedia('(prefers-reduced-motion: reduce)').matches)return;
 const layer=$('finishSparks'),box=layer.parentElement;
 const rx=box.clientWidth*.43,ry=box.clientHeight*.40,fragment=document.createDocumentFragment();
 // Staggered elliptical rings radiate from the centre, all inside the OBS
 // clock. Fixed count and duration; no persistent interval or canvas work.
 for(let i=0;i<24;i++){
  const spark=document.createElement('span'),angle=(i/24)*Math.PI*2+(i%2?.08:0);
  const reach=i%3===0?1:i%3===1?.79:.61;
  spark.className='finish-spark'+(i%4===0?' bright':'');
  spark.style.setProperty('--dx',(Math.cos(angle)*rx*reach).toFixed(2)+'px');
  spark.style.setProperty('--dy',(Math.sin(angle)*ry*reach).toFixed(2)+'px');
  spark.style.setProperty('--size',(i%4===0?4:2+(i%2))+'px');
  spark.style.setProperty('--delay',(i%4*32)+'ms');
  spark.style.setProperty('--life',(880+(i%5)*62)+'ms');
  fragment.append(spark);
 }
 layer.append(fragment);document.body.classList.add('finish-celebrating');
 finishTimer=setTimeout(clearFinishCelebration,1500);
}
const tr=(a,b)=>english?b:a;
const name=x=>{if(game==='er'&&state?.arenaMode){const loc=state.splitLocations?.[String(x.id)]||'';return [loc?(english?loc:timerRu(loc)):'',english?x.name:timerRu(x.name)].filter(Boolean).join(' · ')}return game==='er'&&!english&&typeof timerRu==='function'?timerRu(x.name):game!=='er'?(state?.splitNames?.[String(x.id)]?.[english?'en':'ru']||x.name):x.name};
const endpoint=game==='er'?'/timer-state':'/timer-state/'+game;
function fmt(ms){const s=Math.floor(Math.max(0,ms)/1000);return [Math.floor(s/3600),Math.floor(s/60)%60,s%60].map(x=>String(x).padStart(2,'0')).join(':')}
function diff(ms){if(ms==null)return '—';return (ms<0?'−':'+')+(Math.abs(ms)/1000).toFixed(1)}
function cls(ms){return ms==null?'':ms<0?'ahead':ms>0?'behind':''}
const goalKindLabel=k=>({final:tr('Финальный босс','Final boss'),main:state?.arenaMode?tr('Основные арены','Main arenas'):tr('Основные боссы','Main bosses'),all:tr('Все арены','All arenas'),custom:tr('Свои цели','Custom goals')}[k]||tr('Цель забега','Run goal'));
let goalPlan=null,goalDraft='',goalSelected=new Set(),goalRequest=0,goalBusy=false,goalContext='',goalStale=false,goalMessage='',goalAwaitScope=null;
const goalStateContext=s=>JSON.stringify([s?.scope||'',s?.profile??'',s?.run??'']);
const goalIdentityMatches=p=>!!state&&String(game==='er'?p.run??'':p.profile??'')===String(game==='er'?state.run??'':state.profile??'');
const goalScopeMatches=p=>goalIdentityMatches(p)&&String(p.scope||'')===String(state.scope||'');
const goalEndpoint=game==='er'?'/timer-goals':'/timer-goals/'+game;
function goalItemName(x){return game==='er'?(!english?timerRu(x.name):x.name):(x[english?'en':'ru']||x.name||String(x.id))}
function goalLocation(x){return x.location?(!english&&game==='er'?timerRu(x.location):x.location):''}
function goalLabels(){
 if(obs)return;
 for(const [id,ru,en] of [['goalSettings','Цель забега','Run goal'],['goalTitle','Цель забега','Run goal'],['goalClose','Закрыть','Close'],['goalSave','Сохранить','Save'],['goalReload','Обновить','Refresh'],['goalAll','Выбрать все','Select all'],['goalNone','Снять все','Clear all']])$(id).textContent=tr(ru,en);
 $('goalSearch').placeholder=tr('Найти босса или место…','Find boss or location…');
}
function goalStatus(message){goalMessage=message;$('goalStatus').textContent=message;}
function goalUpdateCount(){
 const count=goalDraft==='custom'?goalSelected.size:(goalPlan?.presets.find(x=>x.kind===goalDraft)?.count||0);
 $('goalCount').textContent=tr('Выбрано: ','Selected: ')+count;
 $('goalSave').disabled=goalBusy||goalStale||goalAwaitScope!==null||!goalPlan||count===0;
 $('goalCustom').hidden=goalDraft!=='custom';
 for(const id of ['goalSearch','goalAll','goalNone'])$(id).disabled=goalBusy||goalStale||goalAwaitScope!==null;
}
function goalDrawItems(){
 const query=$('goalSearch').value.trim().toLocaleLowerCase(),items=(goalPlan?.items||[]).filter(x=>[goalItemName(x),goalLocation(x),x.ru,x.en,x.name,x.location].some(v=>String(v||'').toLocaleLowerCase().includes(query)));
 const list=$('goalItems'),fragment=document.createDocumentFragment();
 for(const x of items){const row=document.createElement('label'),input=document.createElement('input'),detail=document.createElement('span'),title=document.createElement('strong');row.className='goal-item';input.type='checkbox';input.value=String(x.id);input.checked=goalSelected.has(input.value);input.disabled=goalBusy||goalStale||goalAwaitScope!==null;input.onchange=()=>{if(input.checked)goalSelected.add(input.value);else goalSelected.delete(input.value);goalUpdateCount()};title.textContent=goalItemName(x);detail.append(title);const location=goalLocation(x);if(location){const sub=document.createElement('small');sub.textContent=location;detail.append(sub)}row.append(input,detail);fragment.append(row)}
 if(!items.length){const empty=document.createElement('p');empty.className='goal-empty';empty.textContent=tr('Ничего не найдено','No matches');fragment.append(empty)}list.replaceChildren(fragment);goalUpdateCount();
}
function goalRenderPlan(){
 const p=goalPlan;if(!p)return;
 const active=goalKindLabel(p.kind)+' · '+p.goals.length;
 $('goalCurrent').textContent=tr('Текущая цель: ','Current goal: ')+active;
 $('goalPending').hidden=!p.pendingKind;
 $('goalPending').textContent=tr('Следующий забег: ','Next run: ')+(p.pendingKind?goalKindLabel(p.pendingKind)+' · '+p.pendingGoals.length:'');
 $('goalLock').textContent=p.locked?tr('Забег уже начался. Изменения вступят в силу со следующего забега.','This run is underway. Changes apply to the next run.'):tr('Можно изменить цель до начала забега.','You can change the goal before the run starts.');
 const presets=['final','main','all'].map(k=>p.presets.find(x=>x.kind===k)).filter(Boolean);presets.push({kind:'custom',count:null});
 const fragment=document.createDocumentFragment();
 for(const x of presets){const row=document.createElement('label'),input=document.createElement('input'),title=document.createElement('span');row.className='goal-preset';input.type='radio';input.name='goalKind';input.value=x.kind;input.checked=goalDraft===x.kind;input.disabled=goalBusy||goalStale||goalAwaitScope!==null||(x.count===0);title.textContent=goalKindLabel(x.kind)+(x.count==null?'':' · '+x.count);input.onchange=()=>{goalDraft=x.kind;goalDrawItems()};row.append(input,title);fragment.append(row)}
 $('goalPreset').replaceChildren(fragment);goalDrawItems();
}
function goalAccept(p){
 if(!p||p.game!==game||!Array.isArray(p.goals)||!Array.isArray(p.presets)||!Array.isArray(p.items))throw Error('Invalid goals');
 goalPlan={...p,pendingGoals:Array.isArray(p.pendingGoals)?p.pendingGoals:[]};goalDraft=p.pendingKind||p.kind;
 const allowed=new Set(p.items.map(x=>String(x.id)));goalSelected=new Set((p.pendingKind?goalPlan.pendingGoals:p.goals).map(String).filter(x=>allowed.has(x)));
 goalStale=false;goalAwaitScope=null;goalContext=goalStateContext(state);$('goalSearch').value='';goalRenderPlan();
}
async function goalLoad(){
 const ticket=++goalRequest;goalBusy=true;goalPlan=null;goalDraft='';goalSelected.clear();goalStale=false;goalAwaitScope=null;goalContext=goalStateContext(state);
 $('goalCurrent').textContent='';$('goalPending').hidden=true;$('goalLock').textContent='';$('goalPreset').replaceChildren();$('goalItems').replaceChildren();$('goalReload').disabled=true;goalUpdateCount();goalStatus(tr('Загружаю цели…','Loading goals…'));
 try{const r=await fetch(goalEndpoint,{cache:'no-store',signal:AbortSignal.timeout(3000)});if(!r.ok)throw Error('HTTP '+r.status);const p=await r.json();if(ticket!==goalRequest)return;if(goalContext!==goalStateContext(state)||!goalScopeMatches(p)){goalStale=true;goalStatus(tr('Забег изменился. Обновите список.','Run changed. Refresh the list.'));return}goalAccept(p);goalStatus('')}
 catch{if(ticket===goalRequest)goalStatus(tr('Не удалось загрузить цели. Попробуйте снова.','Could not load goals. Try again.'))}
 finally{if(ticket===goalRequest){goalBusy=false;$('goalReload').disabled=false;if(goalPlan)goalRenderPlan();else goalUpdateCount()}}
}
function goalWatch(){
 if(obs||!$('goalDialog').open||goalStale||!goalPlan)return;
 if(goalAwaitScope!==null&&goalIdentityMatches(goalPlan)&&String(state.scope||'')===goalAwaitScope){goalAwaitScope=null;goalContext=goalStateContext(state);goalRenderPlan();return}
 if(goalContext!==goalStateContext(state)){
  goalAwaitScope=null;goalStale=true;goalStatus(tr('Забег или профиль изменился. Обновите список перед сохранением.','Run or profile changed. Refresh before saving.'));goalRenderPlan();
 }
}
async function goalSave(){
 if(goalBusy||goalStale||!goalPlan||$('goalSave').disabled)return;
 const p=goalPlan,context=goalContext,ticket=++goalRequest;
 goalBusy=true;$('goalReload').disabled=true;goalStatus(tr('Сохраняю…','Saving…'));goalRenderPlan();
 try{const h={'X-Endinsy-Local':'1','Content-Type':'text/plain'};let path='/action/timer-goals?game='+game+'&profile='+encodeURIComponent(p.profile);if(game==='er'){path='/live/timer-goals';h['X-Endinsy-Run']=p.run}
 const ids=goalDraft==='custom'?[...goalSelected].sort((a,b)=>Number(a)-Number(b)).join(','):'';
 const r=await fetch(path,{method:'POST',headers:h,body:String(p.scope||'')+'|'+goalDraft+'|'+ids,signal:AbortSignal.timeout(3000)});
 if(!r.ok)throw Error(String(r.status));const next=await r.json();if(ticket!==goalRequest)return;
 if(!goalIdentityMatches(next)||(context!==goalStateContext(state)&&(next.locked||!goalScopeMatches(next)))){goalStale=true;goalStatus(tr('Профиль изменился. Обновите список.','Profile changed. Refresh the list.'));return}
 goalAccept(next);if(!next.locked&&String(next.scope||'')!==String(state?.scope||''))goalAwaitScope=String(next.scope||'');goalStatus(next.locked?tr('Сохранено для следующего забега.','Saved for the next run.'):tr('Цель сохранена.','Goal saved.'));refresh();
 }catch(e){if(ticket===goalRequest){goalStale=true;goalStatus(String(e.message)==='409'?tr('Забег изменился. Обновите список перед сохранением.','Run changed. Refresh before saving.'):tr('Не удалось подтвердить сохранение. Обновите список.','Could not confirm the save. Refresh the list.'))}}
 finally{if(ticket===goalRequest){goalBusy=false;$('goalReload').disabled=false;goalRenderPlan()}}
}
function setupGoals(){
 if(obs)return;
 $('goalSettings').onclick=()=>{$('goalDialog').showModal();goalLoad()};
 $('goalClose').onclick=()=>$('goalDialog').close();
 $('goalDialog').addEventListener('close',()=>{goalRequest++;goalBusy=false;goalPlan=null;$('goalSettings').focus()});
 $('goalReload').onclick=goalLoad;$('goalSearch').oninput=goalDrawItems;
 $('goalAll').onclick=()=>{if(!goalBusy&&!goalStale&&goalAwaitScope===null&&goalPlan){for(const x of goalPlan.items)goalSelected.add(String(x.id));goalDrawItems()}};
 $('goalNone').onclick=()=>{if(!goalBusy&&!goalStale&&goalAwaitScope===null){goalSelected.clear();goalDrawItems()}};
 $('goalSave').onclick=goalSave;
}


let stageScope=null,stageSignatures=[],stageFrame=0;
function updateSplitsBoard(s,splits){
 if(overlayLayout!=='splits')return;
 const host=$('stageRows'),scroller=$('stageScroll');
 // History comes only from confirmed timer splits; do not reveal unreached bosses.
 const scope=JSON.stringify([s.scope,s.profile??'',s.run??'',english,s.arenaMode]);
 const rows=splits.map((x,i)=>({number:i+1,name:name(x),time:fmt(x.ms),delta:diff(x.delta),tone:cls(x.delta),id:x.id}));
 const signatures=rows.map(r=>JSON.stringify(r));
 const scopeChanged=stageScope!==scope;
 const prefix=!scopeChanged&&stageSignatures.length<=signatures.length&&stageSignatures.every((v,i)=>v===signatures[i]);
 if(prefix&&stageSignatures.length===signatures.length)return;
 const initial=scopeChanged||stageSignatures.length===0;
 if(stageFrame){cancelAnimationFrame(stageFrame);stageFrame=0}
 const oldLength=stageSignatures.length;
 host.lastElementChild?.classList.remove('latest-stage');
 if(!prefix)host.replaceChildren();
 const fragment=document.createDocumentFragment();
 for(const r of rows.slice(prefix?oldLength:0)){
  const row=document.createElement('div');row.className='stage-row';
  const cells=[['stage-no',String(r.number).padStart(2,'0')],['stage-name',r.name],['stage-time',r.time],['stage-delta '+r.tone,r.delta]];
  for(const [klass,value] of cells){const el=document.createElement('span');el.className=klass;el.textContent=value;if(klass==='stage-name')el.title=value;row.append(el)}
  fragment.append(row);
 }
 host.append(fragment);host.lastElementChild?.classList.add('latest-stage');
 $('stageEmpty').hidden=rows.length!==0;
 $('stageCount').textContent=String(rows.length)+' '+tr('подтверждено','confirmed');
 stageScope=scope;stageSignatures=signatures;
 if(initial||rows.length<oldLength)scroller.scrollTo({top:scroller.scrollHeight,behavior:'instant'});
 else if(rows.length>oldLength)stageFrame=requestAnimationFrame(()=>{stageFrame=0;const top=Math.max(0,scroller.scrollHeight-scroller.clientHeight);const far=Math.abs(top-scroller.scrollTop)>360||rows.length-oldLength>4;scroller.scrollTo({top,behavior:far||matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'})});
}

function labels(){
 goalLabels();
 document.documentElement.lang=english?'en':'ru';$('game').textContent=game==='er'?'ELDEN RING':game==='ds3'?'DARK SOULS III':'DARK SOULS';
 $('heading').textContent=tr('ВРЕМЯ ЗАБЕГА','RUN TIME');$('historyLabel').textContent=tr('СПЛИТЫ','SPLITS');$('splitLabel').textContent=tr('ПОСЛЕДНЯЯ ПОБЕДА','LAST VICTORY');$('obsLink').textContent=tr('Виджет OBS ↗','OBS widget ↗');$('obsLink').href='/timer-obs?game='+game+'&lang='+(english?'en':'ru');
 const base='/timer-obs?game='+game+'&lang='+(english?'en':'ru');if($('obsSplitsLink')){ $('obsSplitsLink').href=base+'&layout=splits';$('obsSplitsLink').textContent=tr('OBS: этапы (520×700)','OBS: splits (520×700)'); }if($('obsClockLink')){ $('obsClockLink').href=base+'&layout=clock';$('obsClockLink').textContent=tr('OBS: часы (360×88)','OBS: clock (360×88)'); }if(overlayLayout==='splits'){const board=$('splitBoard');board.setAttribute('aria-label',tr('Этапы забега','Run splits'));$('stageTitle').textContent=tr('ЭТАПЫ ЗАБЕГА','RUN SPLITS');$('stageNameLabel').textContent=tr('АРЕНА','ARENA');$('stageTimeLabel').textContent=tr('ВРЕМЯ','TIME');$('stageDeltaLabel').textContent=tr('РАЗНИЦА','DELTA');$('stageEmpty').textContent=tr('Ожидание первой победы','Waiting for the first split');}
}
function render(s){
 const prevEnglish=english;
 if(game!=='er'&&!q.has('lang')&&typeof s.en==='boolean')english=s.en;
 const changed=state?.scope!==s.scope;
 const sameScope=!!s.scope&&officialScope===s.scope;
 const finishNow=sameScope&&['ready','running','waiting','paused'].includes(officialStatus)&&s.status==='finished'&&!s.error;
 if(!sameScope||s.status!=='finished')clearFinishCelebration();
 officialScope=s.scope||null;officialStatus=s.status;
 if(changed)lastTime=-1;
 const confirmedElapsed=Math.max(0,Number(s.elapsed)||0);
 // Ease from the previous displayed value toward the latest confirmed
 // sample, never beyond it. At most one poll of visual delay, no speculative
 // finish time or backward jump when pausing/finishing.
 const unchangedClock=!changed&&state?.status==='running'&&s.status==='running'&&Number(state.elapsed)===confirmedElapsed;
 if(!unchangedClock){
  interpolateFrom=s.status==='running'?Math.min(confirmedElapsed,lastTime<0?Math.max(0,confirmedElapsed-500):lastTime):confirmedElapsed;
  received=performance.now();
 }
 state=s;labels();goalWatch();
 if(!obs&&prevEnglish!==english&&$('goalDialog').open){if(goalPlan)goalRenderPlan();goalStatus(goalStale?tr('Обновите список перед сохранением.','Refresh the list before saving.'):goalBusy?tr('Загрузка…','Loading…'):'');}
 const statuses={ready:tr('ГОТОВ','READY'),running:tr('В ИГРЕ','RUNNING'),waiting:tr('ОЖИДАНИЕ','WAITING'),paused:tr('ПАУЗА','PAUSED'),finished:tr('ФИНИШ','FINISHED'),error:tr('ОШИБКА','ERROR')};
 for(const c of ['ready','running','waiting','paused','finished','error'])document.body.classList.toggle(c,s.status===c);
 $('status').textContent=statuses[s.status]||statuses.waiting;
 $('goal').textContent=goalKindLabel(s.goalKind|| (s.goal===1?'final':game==='er'?'main':'all'))+' '+(s.completed??0)+' / '+(s.goal??'—');
 const ref=s.comparison==='previous'?s.comparisonTime:s.best;$('pb').textContent=(s.comparison==='previous'?tr('Прошлый ','Last '):'PB ')+(ref==null?'—':fmt(ref));$('pb').title='PB '+(s.best==null?'—':fmt(s.best));
 $('pause').disabled=pending||!s.scope||s.status==='finished'||s.status==='error';$('pause').textContent=s.paused?tr('Продолжить','Resume'):tr('Пауза','Pause');
 $('notice').textContent=s.error?tr('Не удалось сохранить/прочитать таймер. Прогресс боссов не изменён.','Timer storage error. Boss progress was not changed.'):s.partial?tr('Тренировочный/неполный забег. Рекорд не перезаписывается.','Practice or partial run. Personal best is not overwritten.'):s.deltaBasis==='pace'?tr('Темп сравнивается по номеру закрытой целевой арены, независимо от порядка.','Pace compares the number of completed target arenas, regardless of order.'):tr('Время активного игрового мира. При выходе ставится на паузу. Новый забег сбрасывает время.','Active world time. Pauses on exit. New run resets time.');
 const splits=Array.isArray(s.splits)?s.splits:[],last=splits.at(-1);$('latest').hidden=!last;
 if(last){$('splitName').textContent=name(last);$('splitTime').textContent=fmt(last.ms);$('delta').textContent=diff(last.delta);$('delta').className=cls(last.delta)}
 const key=JSON.stringify([english,s.scope,splits,s.splitNames||null,s.splitLocations||null,s.arenaMode]);if(!obs&&key!==lastList){lastList=key;$('history').replaceChildren(...splits.slice().reverse().map(x=>{const row=document.createElement('div');row.className='row';for(const val of [name(x),fmt(x.ms),diff(x.delta)]){const n=document.createElement('span');n.textContent=val;row.append(n)}row.lastChild.className=cls(x.delta);return row}))}
 updateSplitsBoard(s,splits);
 tick();if(finishNow)celebrateFinish();
}
function tick(){if(!state)return;const now=performance.now();let ms=Math.max(0,Number(state.elapsed)||0);if(state.status==='running'){const progress=Math.min(1,Math.max(0,now-received)/500);if(progress<1)ms=interpolateFrom+(ms-interpolateFrom)*progress;}lastTime=ms;const t=fmt(ms),f='.'+Math.floor(ms/100)%10;if($('time').textContent!==t)$('time').textContent=t;if($('tenth').textContent!==f)$('tenth').textContent=f}
async function refresh(){if(requesting||pending)return;requesting=true;const e=epoch;try{const r=await fetch(endpoint,{cache:'no-store',signal:AbortSignal.timeout(2500)});if(!r.ok)throw Error('HTTP');const s=await r.json();if(e===epoch&&!pending)render(s)}catch{if(e===epoch&&!pending){
  // Freeze the last displayed time without rendering a fabricated response.
  if(state?.status!=='finished'){
   if(state)state={...state,elapsed:Math.max(0,lastTime),status:'waiting'};
   for(const c of ['ready','running','paused','finished','error'])document.body.classList.remove(c);
   document.body.classList.add('waiting');$('pause').disabled=true;tick();
  }
  $('status').textContent=tr('НЕТ СВЯЗИ','OFFLINE');
 }}finally{requesting=false}}
$('pause').onclick=async()=>{if(pending||!state?.scope)return;const s=state;let accepted=false;pending=true;epoch++;$('pause').disabled=true;try{const h={'X-Endinsy-Local':'1','Content-Type':'text/plain'};let path='/action/timer-pause?game='+game+'&profile='+encodeURIComponent(s.profile);if(game==='er'){path='/live/timer-pause';h['X-Endinsy-Run']=s.run}
 const r=await fetch(path,{method:'POST',headers:h,body:s.scope+':'+(s.paused?'0':'1'),signal:AbortSignal.timeout(3000)});if(!r.ok)throw Error('HTTP');render(await r.json());accepted=true
 }catch{$('notice').textContent=tr('Не удалось изменить таймер. Обновляю данные.','Timer control failed. Refreshing.')}finally{pending=false;$('pause').disabled=!accepted||!state?.scope||state.status==='finished'||state.status==='error';refresh()}};
setupGoals();labels();refresh();setInterval(refresh,500);setInterval(tick,100);
