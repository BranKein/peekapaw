{
const $=id=>document.getElementById(id);
const still=matchMedia('(prefers-reduced-motion:reduce)').matches;
const ICONS=['calico','tuxedo','grey','siamese','cheese'].map(n=>`icon-${n}.png`);
const NAMES=['삼색이','턱시도','회색 통통이','샴','치즈냥'].map(L);
// The footer, and the band of the motions, on which every part of that cat stands out.
const TONES=[['#274a51','#8cc5bd'],['#33504a','#a9d387'],['#313f56','#f2b45c'],['#43345a','#93cbee'],['#28506c','#86b9dc']];
const clamp=(v,a,b)=>Math.min(b,Math.max(a,v)),ease=v=>v*v*(3-2*v);
let me=2;

/* ---------- choosing a cat ---------- */
function choose(i){
  me=i;
  const root=document.documentElement.style;
  root.setProperty('--bg',CATS[i].bg);root.setProperty('--deep',TONES[i][0]);root.setProperty('--play',TONES[i][1]);
  press($('cats'),i);
  ['kb','key','accent'].forEach((n,k)=>root.setProperty('--'+n,CATS[i].kb[k]));
  $('icon').src=$('tab').href=ICONS[i];
  try{localStorage.setItem('cat',i)}catch{}
}
function press(group,i){[...group.children].forEach((b,n)=>b.setAttribute('aria-pressed',n==i))}
function buttons(group,labels,pick){
  group.innerHTML=labels.map(l=>`<button type="button">${l}</button>`).join('');
  [...group.children].forEach((b,i)=>b.addEventListener('click',()=>pick(i)));
}
buttons($('cats'),NAMES.map((n,i)=>`<svg viewBox="-125 -160 250 250" aria-hidden="true">${headOf(i)}</svg>`),choose);
[...$('cats').children].forEach((b,i)=>{b.ariaLabel=NAMES[i];b.title=NAMES[i]});

/* ---------- small helpers for the pictures ---------- */
// Ears as in the app: they quiver when let go, and one flicks now and then.
const quiver=age=>age>=0&&age<.45?Math.sin(age/.45*Math.PI*4)*(1-age/.45)*13:0;
function earsAt(t,fold=[0,0],turn=[0,0]){
  const slot=Math.floor(t/9),chance=k=>{const v=Math.sin((slot*3+k)*91.7)*43758.5;return v-Math.floor(v)};
  const age=(t-slot*9-chance(2)*8.55)/.45,side=chance(3)<.5?0:1;
  const flick=chance(1)<=.7&&age>=0&&age<1&&!still?Math.sin(age*Math.PI*4)*(1-age)*13:0;
  return[0,1].map(i=>({f:fold[i],a:turn[i]+(i==side?flick:0)}));
}
let flaps=null;
const sit=(st={},pose='idle')=>cat(CATS[me],pose,{eye:CATS[me].e,gx:0,gy:0,ears:flaps||earsAt(now),...st});
const blinks=t=>!still&&t%4.3<.13;
const text=(x,y,size,weight,fill,s,anchor='start')=>`<text x="${x}" y="${y}" font-family="IBM Plex Sans KR,sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}">${s}</text>`;
const alarm='<path d="M446 84 l-9 52" stroke="#e5484d" stroke-width="15" stroke-linecap="round"/><circle cx="433" cy="162" r="9" fill="#e5484d"/>';

/* ---------- the cat at the top ---------- */
const hero={x:300,y:420,seen:-9,moved:-9,key:-9,side:0,act:'',from:-9,q:1,bat:-9,taps:[],part:null,since:-9,stroke:0,bothers:[],f:0,held:null,pet:0,sway:0,petAt:-9,petEnd:-9,cover:0,grab:null,up:0,dx:0,dy:0,swing:0,was:0,landed:-9,paws:[{strike:0,typing:0,tap:0,code:null},{strike:0,typing:0,tap:0,code:null}],at:0,ears:[{f:0,off:-9},{f:0,off:-9}],far:-9,hold:0,mx:0,my:0};
let now=0;
function place(e){
  const r=$('hero').getBoundingClientRect(),k=Math.max(660/r.width,580/r.height);
  return[300+(e.clientX-r.left-r.width/2)*k,310+(e.clientY-r.top-r.height/2)*k];
}
// What the pointer is on, as in the app: resting it there is enough, no click needed.
function partAt(x,y){
  const o=CATS[me],dx=x-300,q=dx<0?-1:1,far=Math.abs(dx);
  if(y<208-o.hh*.55&&y>208-o.hh-o.eh-20&&far>o.hw*.3&&far<o.hw*1.12)return{name:'ear',q};
  if(far>o.hw*.78&&far<o.hw*.72+62&&Math.abs(y-(216+o.hh*.4))<30)return{name:'whiskers',q};
  if(dx>o.bw+2&&dx<o.bw+92&&y>312&&y<512)return{name:'tail',q:1};
  if(Math.hypot(dx/o.hw,(y-208)/o.hh)<1)return{name:'head',q};
  return null;
}
const same=(a,b)=>a?.name==b?.name&&a?.q==b?.q;
function touch(x,y){
  const h=hero,part=partAt(x,y);
  // Moved far from the cat, it takes its mouse and pushes it along.
  if(Math.hypot(x-300,y-350)>=270){
    h.far=now;h.mx=clamp(h.mx+(x-h.x)*.05,-14,14);h.my=clamp(h.my+(y-h.y)*.05,-9,9);
  }else h.far=-9;
  if(part?.name=='head'&&h.part?.name=='head'){
    h.stroke=(now-h.moved<.6?h.stroke:0)+Math.abs(x-h.x);
    if(h.act=='pet')h.from=now;
    else if(h.stroke>120&&!h.act){h.act='pet';h.from=now}
  }else h.stroke=0;
  if(!same(part,h.part)){
    h.part=part;h.since=now;
    if(part?.name=='whiskers'||part?.name=='tail'){
      h.bothers=[...h.bothers.filter(t=>now-t<6),now];
      if(h.bothers.length>3){h.act='angry';h.from=now;h.bothers=[]}
    }
  }
  h.x=x;h.y=y;h.seen=h.moved=now;
}
addEventListener('pointermove',e=>{
  const[x,y]=place(e),g=hero.grab;
  if(g&&e.pointerType=='mouse'&&!(e.buttons&1))hero.grab=null;
  else if(g&&!g.on&&Math.hypot(x-g.x,y-g.y)>16){g.on=true;hero.act='';hero.taps=[]}
  if(hero.grab?.on){hero.x=x;hero.y=y;hero.seen=now}else touch(x,y);
},{passive:true});
// Keeps a finger that picked up the cat from scrolling the page.
$('hero').addEventListener('touchmove',e=>{if(hero.grab)e.preventDefault()},{passive:false});
for(const end of['pointerup','pointercancel'])addEventListener(end,e=>{hero.grab=null;if(e.pointerType!='mouse')setTimeout(()=>hero.part=null,900)});
addEventListener('keydown',e=>{
  if(e.repeat||e.metaKey||e.ctrlKey||e.altKey||e.key=='Tab')return;
  hero.key=hero.seen=now;hero.side=1-hero.side;hero.act='';
  const p=hero.paws[hero.side];
  // A paw still on its key lifts a little, or the tap would not show.
  p.strike=.06;p.typing=1;p.tap=Math.min(p.tap,.35);p.code=e.code;
  hero.paws[1-hero.side].strike=0;
});
addEventListener('keyup',e=>{for(const p of hero.paws)if(p.code==e.code)p.code=null});
addEventListener('blur',()=>{for(const p of hero.paws)p.code=null});
// A plain field that shows dots: a real password field would make browsers offer to save it.
const typed=$('typed'),secret=$('secret');
function setSecret(on){
  secret.setAttribute('aria-pressed',on);
  typed.classList.toggle('secret',on);
  typed.value='';
  typed.placeholder=L(on?'진짜 비밀번호는 넣지 마세요':'여기에 아무 글자나 쳐 보세요');
}
setSecret(false);
// Keeps the field focused, so that the cat does not look in between.
secret.addEventListener('pointerdown',e=>e.preventDefault());
secret.addEventListener('click',()=>{setSecret(!typed.classList.contains('secret'));typed.focus()});
$('hero').addEventListener('pointerdown',e=>{
  const[x,y]=place(e);
  touch(x,y);
  const o=CATS[me],on=hero.part?.name;
  if(on=='head'||(Math.abs(x-300)<o.bw&&y>250&&y<500)){e.preventDefault();hero.grab={x,y,on:false}}
  if(!on&&(Math.abs(x-300)>o.bw||y<250||y>500))return;
  hero.taps=[...hero.taps.filter(t=>now-t<2.5),now];
  const act=hero.taps.length>5?'angry':on=='head'?'pet':on?'':'surprise';
  if(act){hero.act=act;hero.from=now}
});
function touched({name,q},f,t){
  if(name=='ear')return{gx:q*.6*f,gy:-.6*f};
  if(name=='whiskers')return{gx:q*.7*f,gy:.3*f,whisk:{q,a:f*(q*-14+Math.sin(t*38)*6)},tilt:`translate(${-q*7*f} 0) rotate(${-q*6*f} 300 280)`};
  return{gx:.9*f,gy:.8*f,dil:.6*f,wag:f*(13+Math.sin(t*13)*13)};
}
// Leans into the hand, shuts its eyes and purrs. `f` is how far it has given in.
function petted(f,sway,t){
  const o=CATS[me],e=ease(f),tilt=`translate(${(sway*11*e+Math.sin(t*52)*.7*e).toFixed(2)} ${(-5*e+Math.abs(sway)*5*e).toFixed(2)}) rotate(${(sway*9*e).toFixed(2)} 300 290)`;
  const eyes=f>.62?{mood:'happy'}:f>.4?{blink:1}:{gx:sway*.5,gy:-.4*e};
  const blush=[-1,1].map(q=>`<ellipse cx="${300+q*o.hw*.6}" cy="${208+o.hh*.42}" rx="15" ry="9" fill="#ff7f8d" opacity="${.42*e}"/>`).join('');
  return sit({...eyes,tilt,wag:e*(4+Math.sin(t*2.3)*6)})+`<g transform="${tilt}">${blush}</g>`;
}
// One heart after the other, each rising and fading on its own.
function hearts(age,until){
  let out='';
  for(let i=Math.max(0,Math.ceil((age-1.9)/.55));i*.55<Math.min(age,until);i++){
    const p=(age-i*.55)/1.9,q=i%2?-1:1,size=(.55+i*7%5*.09)*Math.min(1,p*7)*(1+.25*Math.max(0,1-Math.abs(p-.14)*12));
    const x=300+q*(CATS[me].hw+6+i*5%3*9)+Math.sin(p*5+i)*9,y=172-p*118;
    out+=`<path transform="translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${(q*10+Math.sin(p*5+i)*8).toFixed(1)}) scale(${size.toFixed(3)})" d="M0 -10 c-9 -20 -36 -10 -28 11 c5 12 19 18 28 27 c9 -9 23 -15 28 -27 c8 -21 -19 -31 -28 -11z" fill="#ee7f8b" opacity="${Math.min(1,(1-p)*2.2).toFixed(2)}"/>`;
  }
  return out;
}
// The cat off the desk: `dx`, `dy` from its seat, leaning back by `swing` degrees.
function lifted(dx,dy,swing,t,st){
  return sit({desk:true})+`<g transform="translate(${dx.toFixed(1)} ${dy.toFixed(1)}) rotate(${swing.toFixed(1)} 300 150)">${sit({gx:0,gy:.3,dil:.7,t,swing,...st},'lift')}</g>`;
}
// Typing, holding the mouse, or both at once.
function busy(paws,hold,mx,my,gx,gy,t){
  const[l,r]=paws,typing=Math.max(l.typing,r.typing),w=clamp(typing*1.6,0,1),x=gx*(1-w),y=gy*(1-w)+.7*w;
  return sit({gx:x,gy:y,paws,hold:hold?{f:hold,x:mx,y:my}:null,blink:blinks(t),tilt:`translate(${x*4} ${y*3+(l.tap+r.tap)*1.5}) rotate(${x*3+typing*3+hold*5} 300 280)`},'type');
}
function drawHero(t){
  const h=hero,held=!!h.grab?.on;
  if(held){
    const x=clamp(h.x-h.grab.x,-300,300),y=clamp(h.y-h.grab.y-34,-190,-24);
    h.swing+=(clamp(-(x-h.dx)*.9,-16,16)-h.swing)*.3;h.dx=x;h.dy+=(y-h.dy)*.5;h.up=1;
    return lifted(h.dx,h.dy,h.swing+wave(t,3.7)*2,t,{gx:clamp(h.swing/-16,-1,1)});
  }
  if(h.up){
    // Drops back onto its seat and squashes a little.
    h.dx*=.7;h.dy=Math.min(0,h.dy+28);h.swing*=.7;
    if(h.dy<0&&!still)return lifted(h.dx,h.dy,h.swing,t);
    h.up=h.dx=h.dy=h.swing=0;h.landed=t;
  }
  const squash=still?0:Math.max(0,1-(t-h.landed)/.3)*.09;
  if(squash)return sit({desk:true})+`<g transform="translate(300 500) scale(${1+squash} ${1-squash}) translate(-300 -500)">${sit({blink:1,bare:true})}</g>`;
  const on=h.act=='pet'&&t-h.from<1.1;
  if(on&&!h.petting)h.petAt=t-(t-h.petEnd<1?h.petEnd-h.petAt:0);
  if(on)h.petEnd=t;
  h.petting=on;
  h.pet=clamp(h.pet+(on?.09:-.07),0,1);
  h.sway+=((on?clamp((h.x-300)/(CATS[me].hw*.8),-1,1):0)-h.sway)*.16;
  // Down fast, up slower, and it keeps hovering for a moment after the last key.
  const dt=Math.min(t-h.at,.05);h.at=t;
  for(const p of h.paws){
    p.strike=Math.max(0,p.strike-dt);
    const down=p.code!=null||p.strike>0,to=(v,goal,rate)=>v+(goal-v)*(1-Math.exp(-rate*dt));
    p.tap=to(p.tap,+down,down?45:22);p.typing=to(p.typing,+down,2.2);
  }
  const holding=t-h.far<1.5&&!still;
  h.hold+=((holding?1:0)-h.hold)*(1-Math.exp(-9*dt));
  if(h.hold<.02&&!holding)h.hold=0;
  h.mx*=Math.exp(-1.2*dt);h.my*=Math.exp(-1.2*dt);
  const fold=h.ears.map((ear,i)=>{
    const on=+(!held&&h.part?.name=='ear'&&h.part.q==(i?1:-1));
    if(on)ear.off=-9;else if(ear.f>.1&&ear.off<0)ear.off=t;
    ear.f+=(on-ear.f)*(1-Math.exp(-20*dt));
    return ear.f;
  });
  flaps=earsAt(t,fold,h.ears.map((ear,i)=>(ear.off<0?0:quiver(t-ear.off))+(i?9:-9)*h.pet));
  const c=drawCat(t);
  flaps=null;
  return h.cover>0?c:c+hearts(t-h.petAt,h.petEnd-h.petAt+.01);
}
function drawCat(t){
  const h=hero,age=t-h.from,gx=clamp((h.x-300)/260,-1,1),gy=clamp((h.y-212)/260,-1,1);
  if(h.act&&age>{pet:1.1,surprise:.8,angry:2.2}[h.act])h.act='';
  const hide=document.activeElement==typed&&typed.classList.contains('secret');
  h.cover=still?+hide:clamp(h.cover+(hide?.14:-.14),0,1);
  if(hide)h.seen=t;
  if(h.cover>0)return sit({low:(1-ease(h.cover))*170,blink:h.cover>.5?1:0},'cover');
  if(h.act=='angry')return sit({gx,gy,mood:'angry',tilt:`rotate(${Math.sin(t*40)*1.2} 300 280)`})+vein(408,120);
  if(h.pet>0)return petted(h.pet,h.sway,t);
  if(h.act=='surprise')return sit({gx,gy,mood:'surprise',dil:.6})+alarm;
  const typing=Math.max(h.paws[0].typing,h.paws[1].typing);
  if(typing>.03||h.hold)return busy(h.paws,h.hold,h.mx,h.my,gx,gy,t);
  // Eases in and out, and keeps the part it was on until it has let go.
  const on=h.part&&h.part.name!='head';
  if(on&&(h.f<.05||same(h.held,h.part)))h.held=h.part;
  h.f=clamp(h.f+(on&&same(h.held,h.part)?.2:-.14),0,1);
  if(h.f>0)return sit(touched(h.held,ease(h.f),t));
  if(t-h.seen>14){
    const br=Math.sin(t*1.6);
    return sit({blink:1,br},Math.floor(t/20)%2?'loaf':'sleep');
  }
  const reach=Math.hypot(h.x-300,h.y-350),onHead=Math.hypot(h.x-300,h.y-208)<120;
  if(!still&&!onHead&&reach<270&&t-h.moved<1&&t-h.bat>1.5)h.bat=t;
  const b=(t-h.bat)/.55;
  if(b<1){
    const q=h.x<300?-1:1,f=Math.sin(b*Math.PI),x0=300+q*40,y0=470;
    return sit({gx,gy,dil:.7,bat:{q,x:x0+(h.x-x0)*f,y:y0+(h.y-y0)*f},lean:q*4*f});
  }
  return sit({gx,gy,dil:reach<270?.5:0,blink:blinks(t)});
}

/* ---------- things it does ---------- */
const wave=(t,s=1)=>Math.sin(t*s);
const MOVES=[
 ['털실 굴리기','엎드려서 털실을 앞발로 톡톡 굴립니다.',t=>sit({lie:'bat',k:.5+.5*wave(t,5)},'lie')],
 ['쓰다듬기','손길을 따라 머리를 비비며 골골거립니다.',t=>petted(clamp(t*2.2,0,1),Math.sin(t*2.1)*.85,t)+hearts(t,1e9)],
 ['식빵 굽기','한동안 아무것도 하지 않으면 발을 접고 앉아 졸기 시작합니다.',t=>sit({blink:1,br:wave(t,1.6)},'loaf')],
 ['잠에서 깨기','자다가 깨면 머리를 절레절레 흔듭니다.',t=>{const p=t%3.2;return p<1.4?sit({blink:1,br:wave(t,1.6)},'sleep'):p<2.3?sit({mood:'happy',tilt:`rotate(${wave(p,34)*9} 300 280)`}):sit({dil:.6})}],
 ['귀 접기','귀를 건드리면 접었다 폅니다.',t=>{const i=Math.floor(t/1.5)%2,p=t%1.5,f=p<.8?1-Math.exp(-20*p):Math.exp(-20*(p-.8)),fold=[0,0],turn=[0,0];fold[i]=f;turn[i]=quiver(p-.8);return sit({gx:(i?.5:-.5)*f,gy:-.6*f,ears:earsAt(now,fold,turn)})}],
 ['수염 건드리기','수염이 간지러워 고개를 슬쩍 뺍니다. 자꾸 건드리면 화를 냅니다.',t=>sit(touched({name:'whiskers',q:Math.floor(t/1.4)%2?1:-1},Math.max(0,Math.sin(t%1.4/1.4*Math.PI)),t))],
 ['꼬리 건드리기','돌아보며 꼬리를 휙휙 칩니다. 이것도 자꾸 하면 화를 냅니다.',t=>sit(touched({name:'tail',q:1},Math.max(0,Math.sin(t%2.4/2.4*Math.PI*1.25)),t))],
 ['화내기','너무 자주 만지면 화를 냅니다. 잠깐 두면 풀립니다.',t=>sit({mood:'angry',tilt:`rotate(${wave(t,38)*1.2} 300 280)`})+vein(408,120+wave(t,6)*3)],
 ['눈 가리기','macOS에서 비밀번호를 치는 동안에는 보지 않습니다.',()=>sit({},'cover')],
 ['돌아앉기','가끔 등을 돌리고 꼬리만 흔듭니다.',t=>sit({k:wave(t,2.4),gx:wave(t,.8)*4},'back')],
 ['털실 안고 눕기','놀다 지치면 털실을 안고 뒹굽니다.',t=>sit({lie:'hug',k:wave(t,1.8),mood:'happy'},'lie')],
 ['마우스 잡기','마우스를 멀리서 움직이면 옆으로 옮겨 앉아 자기 마우스를 잡고 따라 움직입니다.',t=>busy([{typing:0,tap:0},{typing:0,tap:0}],ease(clamp(t*3,0,1)),wave(t,2.6)*14,wave(t,4.1)*9,-.8+wave(t,2.6)*.2,.5,t)],
 ['매달리기','맨 위 고양이를 잡고 끌어 보세요. 들린 채로 대롱대롱 매달립니다.',t=>lifted(wave(t,1.7)*70,-34,wave(t-.35,1.7)*-13,t)],
 ['산책하기','옆 모니터까지 걸어가기도 합니다.',t=>`<ellipse cx="318" cy="588" rx="150" ry="9" fill="#000" opacity=".16"/><g transform="translate(318 398) scale(1.32)">${walker(me,(t*1.1)%1)}</g>`],
];
let move=0,moved=0;
function setMove(i){move=i;moved=now;press($('moves'),i);$('about').textContent=L(MOVES[i][1])}
buttons($('moves'),MOVES.map(m=>L(m[0])),setMove);

/* ---------- full screen ---------- */
const show={full:false,big:0,x:0,mode:'home',at:0,peek:'side'};
const SEAT=705,GONE=1080,EDGE=960,FLOOR=590,K=.52;
$('full').addEventListener('click',()=>{
  show.full=!show.full;show.at=now;
  $('full').setAttribute('aria-pressed',show.full);
  $('full').textContent=L(show.full?'전체 화면 끝내기':'전체 화면으로 보기');
  if(still){show.mode=show.full?'gone':'home';show.x=show.full?GONE:SEAT}
  else show.mode=!show.full?(show.mode=='startled'?'home':'back'):show.mode=='back'?'out':'startled';
});
show.x=SEAT;
function drawScreen(t,dt){
  const s=show,age=t-s.at,next=m=>{s.mode=m;s.at=t};
  s.big=still?+s.full:clamp(s.big+(s.full?dt:-dt)*3.2,0,1);
  if(s.mode=='startled'&&age>.8)next('out');
  if(s.mode=='out'&&(s.x+=dt*175)>=GONE){s.x=GONE;next('outside')}
  if(s.mode=='outside'&&age>.8){s.peek=['side','upside','bottom'][Math.floor(Math.random()*3)];next('peek')}
  if(s.mode=='peek'&&age>2.2)next('gone');
  if(s.mode=='back'&&(s.x-=dt*175)<=SEAT){s.x=SEAT;next('home')}
  const e=ease(s.big),L=(a,b)=>a+(b-a)*e,x=L(70,0),y=L(62,0),w=L(560,960),h=L(350,600);
  const film=`<g transform="translate(${x} ${y})"><svg width="${w}" height="${h}" viewBox="0 0 960 600" preserveAspectRatio="none"><rect width="960" height="600" fill="#26304f"/><circle cx="640" cy="190" r="74" fill="#ffd58a"/><path d="M0 600 V430 C150 300 250 300 380 420 C500 300 640 290 760 400 C850 330 910 330 960 360 V600Z" fill="#3b4a78"/><path d="M0 600 V500 C200 420 420 520 600 480 C760 440 860 470 960 500 V600Z" fill="#1c2440"/><path d="M40 560 H920" stroke="#fff" stroke-opacity=".35" stroke-width="7" stroke-linecap="round"/><path d="M40 560 H${330+(still?0:t*3%200)}" stroke="#ff5a5f" stroke-width="7" stroke-linecap="round"/></svg></g>`;
  let c='';
  const walk=flip=>`<g transform="translate(${s.x} ${FLOOR-144*K}) scale(${flip?-K:K} ${K})">${walker(me,(t*1.25)%1)}</g>`;
  const seat=st=>`<g transform="translate(${SEAT} ${FLOOR}) scale(${K}) translate(-300 -600)">${sit(st)}${st.mood?alarm:''}</g>`;
  if(s.mode=='home')c=seat({gx:-.6,gy:-.3,blink:blinks(t)});
  if(s.mode=='startled')c=seat({gx:-.6,gy:-.5,mood:'surprise',dil:.5});
  if(s.mode=='out')c=walk(false);
  if(s.mode=='back')c=walk(true);
  if(s.mode=='peek'){const k=ease(clamp(Math.min(age,2.2-age)/.4,0,1));c=`<g transform="translate(${s.peek=='bottom'?800:EDGE} ${s.peek=='bottom'?600:380}) scale(.82)">${PEEK[s.peek](me,k,t)}</g>`}
  return`<defs><clipPath id="glass"><rect width="960" height="600" rx="22"/></clipPath></defs><g clip-path="url(#glass)"><rect width="960" height="600" fill="${CATS[me].bg}"/>${film}${c}</g><rect x="5" y="5" width="950" height="590" rx="18" fill="none" stroke="#2b2430" stroke-width="10"/>`;
}

/* ---------- coding agents ---------- */
const KINDS=['mice','paper','yarns'],PROJECT='my-project';
const work={kind:0,news:0,design:0,at:-9};
const pick=(group,labels,key)=>{
  buttons($(group),labels.map(L),i=>{work[key]=i;press($(group),i);if(key!='kind')work.at=now});
  press($(group),0);
};
pick('news',['일하는 중','다 했을 때','답이 필요할 때'],'news');
pick('designs',['둥근 말풍선','까만 알약','메모지','발자국 카드'],'design');
pick('piles',['생쥐','서류','털실'],'kind');
const counted=n=>EN?n:n+'개';
$('jobs').addEventListener('input',e=>{
  $('count').textContent=counted(e.target.value);
  if(work.news)$('news').children[0].click();
});
$('count').textContent=counted($('jobs').value);

const print=(x,y,size,fill,opacity=1,turn=0)=>`<g transform="translate(${x} ${y}) rotate(${turn}) scale(${size})" fill="${fill}" opacity="${opacity}"><ellipse cy="5" rx="9" ry="7.5"/><circle cx="-10" cy="-4" r="4"/><circle cx="-3.6" cy="-9" r="4.2"/><circle cx="3.6" cy="-9" r="4.2"/><circle cx="10" cy="-4" r="4"/></g>`;
// The four designs of the app. `n` counts the jobs while it works.
function notice(t,n){
  const state=work.news,tired=n>3,many=n>1;
  const color=state==1?'#23875b':state==2?'#c2620a':tired?'#d6434d':many?'#c2620a':'#3f74dc';
  const title=!state&&many?(EN?n+' jobs':n+'개 작업 중'):PROJECT;
  const line=state==1?L('다 했어요'):state==2?L('확인해 주세요'):tired?L('너무 많다냥…'):many?(EN?`${PROJECT} +${n-1}`:`${PROJECT} 외 ${n-1}개`):L('작업 중');
  const badge=(x,y,r)=>state?`<circle cx="${x}" cy="${y}" r="${r}" fill="${color}"/>`+(state==1?`<path d="M${x-r*.42} ${y+r*.04} l${r*.3} ${r*.32} l${r*.56} ${-r*.64}" fill="none" stroke="#fff" stroke-width="${r*.24}" stroke-linecap="round" stroke-linejoin="round"/>`:`<path d="M${x} ${y-r*.5} v${r*.56}" stroke="#fff" stroke-width="${r*.26}" stroke-linecap="round"/><circle cx="${x}" cy="${y+r*.48}" r="${r*.15}" fill="#fff"/>`):`<circle cx="${x}" cy="${y}" r="${r-3}" fill="none" stroke="${color}" stroke-opacity=".28" stroke-width="6"/><path d="M${x} ${y-r+3} a${r-3} ${r-3} 0 0 1 ${r-3} ${r-3}" fill="none" stroke="${color}" stroke-width="6" stroke-linecap="round" transform="rotate(${t*200%360} ${x} ${y})"/>`+(many?text(x,y+r*.33,r*.95,600,work.design==1?'#fff':color,n,'middle'):'');
  if(work.design==1){
    const short=L(['','완료','확인'][state]),light=['','#6fdcab','#ffb06a'][state];
    return`<rect x="396" y="34" width="${short?288:246}" height="58" rx="29" fill="#2b2733"/><circle cx="402" cy="112" r="8" fill="#2b2733"/><circle cx="388" cy="130" r="4.5" fill="#2b2733"/>`+badge(427,63,18)+text(458,72,25,600,'#fff',title)+(short?text(662,71,19,600,light,short,'end'):'');
  }
  if(work.design==2){
    const own=state?L(['','다 했다냥!','이거 봐 줘냥'][state]):L('하는 중')+'.'.repeat(1+Math.floor(t*2)%3);
    return`<g transform="rotate(${4+(state==2?Math.sin(t*9)*2:0)} 420 30)"><path d="M414 24 H662 V128 L640 150 H414Z" fill="#1c2340" opacity=".13" transform="translate(4 6)"/><path d="M414 24 H662 V128 L640 150 H414Z" fill="${['#fff3b8','#d7f2df','#ffdcc0'][state]}"/><path d="M662 128 H640 V150Z" fill="#000" opacity=".12"/><rect x="500" y="10" width="74" height="26" rx="3" fill="#ff9d8c" opacity=".75"/>${text(434,78,28,600,'#4a3b2a',title)}${text(434,116,22,400,'#6b583f',!state&&many?line:own)}${print(630,112,.95,color)}</g>`;
  }
  if(work.design==3){
    const steps=state?5:Math.floor(t*1.6)%6;
    return`<rect x="398" y="17" width="286" height="116" rx="24" fill="#1c2340" opacity=".12"/><rect x="398" y="12" width="286" height="116" rx="24" fill="#fff"/><path d="M398 100 L384 142 L432 124Z" fill="#fff"/>`+text(420,57,27,600,'#2b2430',title)+[0,1,2,3,4].map(i=>print(434+i*32,99+(i%2?-4:4),.92,color,i<steps?1:.22,75)).join('')+text(664,105,19,600,color,L(['','완료!','확인!'][state]||(tired?'힘들다냥':'')),'end');
  }
  return`<path d="M430 12 H668 a30 30 0 0 1 30 30 V84 a30 30 0 0 1 -30 30 H462 C446 132 424 146 402 150 C416 138 422 124 422 108 a30 30 0 0 1 -22 -28 V42 a30 30 0 0 1 30 -30Z" fill="#fff"/>`+badge(440,63,23)+text(476,58,26,600,'#2b2430',title)+text(476,90,20,state||tired||!many?600:400,state||tired||!many?color:'#6d6478',line);
}
function drawWork(t){
  const n=work.news?0:+$('jobs').value,tired=n>3,age=t-work.at;
  // Pops out of the end of its tail.
  const p=still?1:clamp(age/.38,0,1),pop=p<1?1+2.7*Math.pow(p-1,3)+1.7*Math.pow(p-1,2):1;
  let st;
  if(work.news==1)st={mood:'happy',wag:4+wave(t,5)*8,tilt:`translate(0 ${Math.abs(wave(t,5))*-5}) rotate(${wave(t,2.5)*3} 300 290)`};
  else if(work.news==2)st={dil:1,gx:.1,gy:-.1,bat:{q:-1,x:168+wave(t,9)*16,y:262}};
  else if(tired)st={eye:4,mood:'tired',gy:.6,tilt:`translate(0 ${12+wave(t,2.4)*4}) rotate(-5 300 280)`};
  else st=n>1?{gx:wave(t,3)*.8,gy:.3}:{gx:.4,gy:.4,blink:blinks(t)};
  const sweat=n>2?drop(404,176+t*22%26,1.05)+(tired?drop(190,190+(t*22+13)%26,1.05):''):'';
  return sit(st)+sweat+(n?PILE[KINDS[work.kind]](n,t):'')+`<g transform="translate(402 150) scale(${Math.max(0,pop).toFixed(3)}) translate(-402 -150)">${notice(t,n)}</g>`;
}

/* ---------- downloads ---------- */
// shortcut: there is no public build yet, make these links to the release once there is.
let toast;
for(const b of document.querySelectorAll('.get button'))b.addEventListener('click',()=>{
  const el=$('toast');
  el.textContent=EN?`The ${b.dataset.os} version is not ready yet`:`${b.dataset.os} 버전은 준비 중입니다`;
  el.classList.add('on');
  clearTimeout(toast);toast=setTimeout(()=>el.classList.remove('on'),2600);
});

/* ---------- one clock for everything on screen ---------- */
const VIEWS=[['hero',drawHero],['play',t=>MOVES[move][2](still?.6:t-moved)],['screen',drawScreen],['work',t=>drawWork(still?.4:t)]].map(([id,draw])=>({el:$(id),draw,on:true}));
const eyes=new IntersectionObserver(list=>list.forEach(e=>VIEWS.find(v=>v.el==e.target).on=e.isIntersecting));
VIEWS.forEach(v=>eyes.observe(v.el));
let last=0;
function frame(ms){
  requestAnimationFrame(frame);
  const t=ms/1000;
  // Twice as often while typing, or a strike would be over between two pictures.
  if(t-last<(t-hero.key<1?.012:.03))return;
  const dt=Math.min(t-last,.1);
  last=now=t;
  for(const v of VIEWS)if(v.on)v.el.innerHTML=v.draw(t,dt);
}
let saved=null;try{saved=localStorage.getItem('cat')}catch{}
choose(CATS[saved]?+saved:2);setMove(0);
requestAnimationFrame(frame);
}
