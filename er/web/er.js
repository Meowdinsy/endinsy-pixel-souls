'use strict';
const $=id=>document.getElementById(id);
const query=new URLSearchParams(location.search);
const overlay=location.pathname==='/obs';
if(overlay){document.body.classList.add('overlay',query.get('part')==='head'?'head':'row')}
const pool=['O01','O02','O03','O04','O05','O07','O08','O09','O10','O11','O12','O14','O15','A01','A04','A06','A10','A11','A14','B01','D04','E03','G07','H10','I11'];
const rune='<svg viewBox="0 0 48 24" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="runeGold" x1="0" y1="0" x2="0.1" y2="1"><stop stop-color="#f8dfa4"/><stop offset=".48" stop-color="#cba364"/><stop offset=".53" stop-color="#a47837"/><stop offset="1" stop-color="#d5b579"/></linearGradient></defs><path d="M2 12 8 6 14 12 8 18Z" fill="#77623c" stroke="url(#runeGold)" stroke-width="1.5"/><path d="m5 12 3-3 3 3-3 3Z" fill="#ffe4a3"/><path d="M14 11H19L24 6 29 11H31L30 5 45 12 30 19 31 13H29L24 18 19 13H14Z" fill="url(#runeGold)" stroke="#5b492e" stroke-width=".65"/><path d="m21 12 3-3 3 3-3 3Z" fill="#675432"/><path d="M30 6 44 12H31Z" fill="#ffe4a3"/></svg>';
let previous=null, busy=false; const domSlots=[],domArrows=[];
function img(code){const i=document.createElement('img');i.src='/art/'+code+'.png';i.alt='';return i}
function portrait(el,code,active){const newCode=code||''; if(el.dataset.code!==newCode){el.dataset.code=newCode;el.replaceChildren(code?img(code):document.createTextNode('?'))}el.classList.toggle('active',!!active)}
function setup(total){
 const row=$('obsrow');row.replaceChildren();domSlots.length=0;domArrows.length=0;
 for(let i=0;i<total;i++){
  if(i){const a=document.createElement('div');a.className='arrow';a.innerHTML=rune;
  // Unique gradient IDs are essential when many symbols share one document.
  const grad='runeGold'+i;a.querySelector('linearGradient').id=grad;
  a.querySelectorAll('[fill],[stroke]').forEach(x=>{for(const k of ['fill','stroke'])if(x.getAttribute(k)==='url(#runeGold)')x.setAttribute(k,'url(#'+grad+')')});
  row.append(a);domArrows.push(a)}
  const s=document.createElement('div');s.className='slot';const v=document.createElement('div');v.className='viewport';const reel=document.createElement('div');reel.className='reel';v.append(reel);s.append(v);
  const q=document.createElement('div');q.className='q';q.textContent='?';s.append(q);
  const check=document.createElement('span');check.className='check';check.textContent='?';s.append(check);row.append(s);domSlots.push({s,v,reel,q,code:'',anim:null});
 }
}
function reveal(slot, code, animate){
 if(slot.code===code)return;slot.code=code;slot.q.hidden=!!code;if(slot.anim)slot.anim.cancel();slot.reel.replaceChildren();
 if(!code){slot.reel.style.transform='';return}
 if(!animate){slot.reel.append(img(code));return}
 // Decoy portraits independent from the run's secret layout, 13 different plus final.
 const decoys=pool.filter(x=>x!==code);
 for(let i=decoys.length-1;i>0;i--){const a=new Uint32Array(1);crypto.getRandomValues(a);let j=a[0]%(i+1);[decoys[i],decoys[j]]=[decoys[j],decoys[i]]}
 const cards=decoys.slice(0,13).concat(code);slot.reel.append(...cards.map(img));
 const keys=Array.from({length:61},(_,i)=>{const u=i/60;const p=u<=.55?1.38*u:1-.241*Math.pow((1-u)/.45,2.577);return {offset:u,transform:'translateY('+(-100*(cards.length-1)*p)+'%)'}});
 const anim=slot.reel.animate(keys,{duration:1600,easing:'linear',fill:'forwards'});slot.anim=anim;
 anim.onfinish=()=>{if(slot.anim!==anim)return;anim.cancel();slot.anim=null;slot.reel.replaceChildren(img(code));}
}
function render(s){
 const reset=!previous||s.run!==previous.run||s.total!==previous.total;
 if(reset&&!(overlay&&query.get('part')==='head'))setup(s.total);
 const old=reset?0:previous.slots.length;
 for(let i=0;i<domSlots.length;i++){
  const slot=domSlots[i],data=s.slots[i],code=data?.phases[0]?.code||'';
  reveal(slot,code,!reset&&i>=old&&!!data&&!data.won);
  slot.s.classList.toggle('active',!!data?.active);slot.s.classList.toggle('won',!!data?.won);
  if(!reset&&data?.won&&!previous.slots[i]?.won){slot.s.classList.add('newwin');setTimeout(()=>slot.s.classList.remove('newwin'),650)}
  if(i)domArrows[i-1].classList.toggle('open',!!data);
 }
 const current=s.slots.find(x=>x.active)||s.slots.at(-1),code=current?.phases[0]?.code;
 portrait($('heroIcon'),code,current?.active);portrait($('obsPortrait'),code,current?.active);
 const name=current?.phases.map(p=>p.name).join(' / ')||'����㧥��';
 const status=current?.active?'����� � ���':current?.won?'�������':current?'����� �����':'��� ���';
 $('heroName').textContent=name;$('heroStatus').textContent=status;$('obsName').textContent=name;$('obsStatus').textContent=status.toUpperCase();
 $('wins').textContent=s.wins+' / '+s.total;$('deaths').textContent=s.deaths;$('obsWins').textContent=String(s.wins).padStart(2,'0')+' / '+s.total;$('obsDeaths').textContent='����� '+s.deaths;
 previous=s;
}
async function request(action){
 if(busy)return;busy=true;
 try{
  let res;
  if(action)res=await fetch('/demo/'+action,{method:'POST',headers:{'X-Endinsy-Local':'1','Content-Type':'text/plain'},body:action==='enter'?$('target').value:''});
  else res=await fetch('/state',{cache:'no-store'});
  if(res.ok)render(await res.json());
 }catch(e){console.warn('Tracker not available',e)}finally{busy=false}
}
if(!overlay){
 fetch('/locations').then(r=>r.json()).then(list=>{for(const loc of list){const op=document.createElement('option');op.value=loc.id;op.textContent=loc.location;$('target').append(op)}});
 document.querySelectorAll('[data-action]').forEach(b=>b.onclick=()=>{let action=b.dataset.action;if(action==='new'&&!confirm('����� ���� ��������樮��� �����?'))return;request(action)});
}
// Prefetch only generic decoys, never future encounter mappings.
pool.forEach(code=>{const i=new Image();i.src='/art/'+code+'.png'});
request();setInterval(()=>request(),420);
