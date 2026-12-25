// Korean is written in the page; English is looked up by the Korean text.
// ?lang=en or the choice made last, else what the browser speaks.
const EN=(()=>{let l=new URLSearchParams(location.search).get('lang');try{l=l||localStorage.getItem('lang')}catch{}return(l||navigator.language||'en').slice(0,2)!='ko'})();
const WORDS={
'peekapaw 데스크톱 고양이':'peekapaw, a desktop cat',
'타자를 치면 같이 치고, 마우스를 움직이면 눈으로 쫓는 데스크톱 고양이. macOS와 Windows에서 삽니다.':'A desktop cat that types along with you and follows your mouse with its eyes. It lives on macOS and Windows.',
'타자를 치면 같이 치고, 마우스를 움직이면 눈으로 쫓는 데스크톱 고양이':'A desktop cat that types along with you and follows your mouse',
'모니터 한쪽에 사는 고양이입니다. 타자를 치면 같이 치고, 마우스를 움직이면 눈으로 쫓다가 가끔 앞발을 뻗습니다.':'A cat that lives in a corner of your monitor. It types when you type, watches your mouse, and now and then reaches out a paw.',
'지금 아무 키나 누르거나 마우스를 움직여 보세요. 귀, 수염, 꼬리에 마우스를 올리거나 머리를 쓰다듬거나 고양이를 잡고 들어 올려도 됩니다.':'Press any key or move your mouse. Hover over its ears, whiskers or tail, stroke its head, or pick it up.',
'고양이의 귀, 수염, 꼬리, 머리를 톡 건드리거나 잡고 들어 올려 보세요.':'Tap its ears, whiskers, tail or head, or pick it up.',
'고양이 고르기':'Choose a cat','Mac용 내려받기':'Download for Mac','Windows용 내려받기':'Download for Windows',
'키보드 앞에 앉은 고양이':'A cat sitting at a keyboard','고양이와 함께 쳐 보기':'Type together with the cat','비밀번호 치기':'Type a password',
'고른 동작을 하는 고양이':'The cat doing the chosen motion','가만히 있질 않습니다':'Never sits still','동작 고르기':'Choose a motion',
'영상을 볼 땐 비켜 줍니다':'Out of the way for videos',
'전체 화면이 되면 가까운 가장자리로 걸어 나가 한 번 빼꼼하고 숨습니다. 끝나면 있던 자리로 돌아옵니다.':'When something goes full screen, it walks off the nearest edge, peeks in once and hides. Afterwards it comes back to its place.',
'전체 화면으로 보기':'Go full screen','전체 화면 끝내기':'Leave full screen',
'macOS에서는 영상이 전체 화면일 때, Windows에서는 어떤 앱이든 전체 화면일 때 숨습니다. 설정에서 끌 수 있습니다.':'On macOS it hides for full-screen videos, on Windows for any full-screen app. You can turn this off in Settings.',
'전체 화면 영상을 피해 걸어 나가는 고양이':'The cat walking away from a full-screen video',
'진행 중인 작업 수를 보여 주는 고양이':'The cat showing how many jobs are running','코딩 에이전트가 일하는 동안':'While your coding agents work',
'Claude Code나 Codex가 일하면 옆에서 함께 바빠지고, 끝나거나 답이 필요하면 프로젝트 이름과 함께 알려 줍니다. 일이 너무 많으면 지칩니다.':'When Claude Code or Codex is working, the cat gets busy too. It tells you, with the project’s name, when a job is done or needs an answer. Too many jobs wear it out.',
'알림 고르기':'Choose a notice','알림 디자인':'Notice design','알림 디자인 고르기':'Choose a notice design','동시에 하는 작업':'Jobs at once','작업 표시 고르기':'Choose how jobs pile up',
'같이 살기 전에':'Before you move in','사는 곳':'Lives on','macOS 12 이상, Windows 10(1903) 이상 64비트':'macOS 12 or later, 64-bit Windows 10 (1903) or later',
'비밀':'Secrets','무엇을 쳤는지 기록하지 않습니다. 인터넷 없이도 움직입니다.':'It does not record what you type, and works without the internet.',
'자리':'Its spot','끌어서 옮기고, 크기와 투명도를 바꿀 수 있습니다. 클릭이 고양이를 통과하게 할 수도 있습니다.':'Drag it anywhere and change its size and opacity. Clicks can also pass through it.',
'친구':'Friends','다섯 마리 말고도 Live2D 모델을 직접 불러올 수 있습니다.':'Besides the five cats, you can load your own Live2D models.',
'삼색이':'Calico','턱시도':'Tuxedo','회색 통통이':'Chubby grey','샴':'Siamese','치즈냥':'Ginger',
'진짜 비밀번호는 넣지 마세요':'Not your real password','여기에 아무 글자나 쳐 보세요':'Type anything here',
'털실 굴리기':'Roll yarn','엎드려서 털실을 앞발로 톡톡 굴립니다.':'Lies down and taps a ball of yarn around.',
'쓰다듬기':'Petting','손길을 따라 머리를 비비며 골골거립니다.':'Leans its head into your hand and purrs.',
'식빵 굽기':'Loaf','한동안 아무것도 하지 않으면 발을 접고 앉아 졸기 시작합니다.':'Left alone for a while, it tucks in its paws and dozes off.',
'잠에서 깨기':'Waking up','자다가 깨면 머리를 절레절레 흔듭니다.':'Gives its head a good shake when it wakes.',
'귀 접기':'Fold ears','귀를 건드리면 접었다 폅니다.':'Touch an ear and it folds, then flicks back.',
'수염 건드리기':'Whiskers','수염이 간지러워 고개를 슬쩍 뺍니다. 자꾸 건드리면 화를 냅니다.':'Ticklish: it pulls its head away. Keep at it and it gets cross.',
'꼬리 건드리기':'Tail','돌아보며 꼬리를 휙휙 칩니다. 이것도 자꾸 하면 화를 냅니다.':'Looks round and swishes its tail. Do not overdo this either.',
'화내기':'Angry','너무 자주 만지면 화를 냅니다. 잠깐 두면 풀립니다.':'Touched too much, it gets angry. Give it a moment.',
'눈 가리기':'Covering eyes','macOS에서 비밀번호를 치는 동안에는 보지 않습니다.':'On macOS it does not look while you type a password.',
'돌아앉기':'Turning away','가끔 등을 돌리고 꼬리만 흔듭니다.':'Sometimes turns its back and only swings its tail.',
'털실 안고 눕기':'Hug the yarn','놀다 지치면 털실을 안고 뒹굽니다.':'Tired of playing, it rolls about with the yarn.',
'마우스 잡기':'Mouse','마우스를 멀리서 움직이면 옆으로 옮겨 앉아 자기 마우스를 잡고 따라 움직입니다.':'Move your mouse far away and it scoots over to push its own mouse along.',
'매달리기':'Dangling','맨 위 고양이를 잡고 끌어 보세요. 들린 채로 대롱대롱 매달립니다.':'Grab the cat at the top and drag it. It dangles from your hand.',
'산책하기':'Walk','옆 모니터까지 걸어가기도 합니다.':'It can even walk over to the next monitor.',
'일하는 중':'Working','다 했을 때':'Done','답이 필요할 때':'Needs an answer',
'둥근 말풍선':'Bubble','까만 알약':'Dark pill','메모지':'Sticky note','발자국 카드':'Paw card','생쥐':'Mice','서류':'Papers','털실':'Yarn',
'작업 중':'Working','다 했어요':'All done','확인해 주세요':'Take a look','너무 많다냥…':'So much, meow','완료':'Done','확인':'Look','완료!':'Done!','확인!':'Look!','힘들다냥':'Tired…','하는 중':'Working','다 했다냥!':'Done, meow!','이거 봐 줘냥':'Look, meow',
'GitHub 저장소':'GitHub repository','언어':'Language',
};
const L=s=>EN&&WORDS[s]||s;
if(EN){
  document.documentElement.lang='en';
  document.title=L(document.title);
  for(const m of document.querySelectorAll('meta[content]'))m.content=L(m.content);
  for(const e of document.querySelectorAll('[aria-label],[title]'))for(const a of['aria-label','title'])if(e.hasAttribute(a))e.setAttribute(a,L(e.getAttribute(a)));
  const walk=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
  for(let n;n=walk.nextNode();){const s=n.data.trim();if(WORDS[s])n.data=n.data.replace(s,WORDS[s])}
  document.querySelector('footer p').innerHTML='peekapaw is built on <a href="https://github.com/ayangweb/BongoCat">BongoCat</a> (Apache License 2.0), an open source project by <a href="https://github.com/ayangweb">ayangweb</a>.';
}
for(const b of document.querySelectorAll('[data-lang]')){
  b.setAttribute('aria-pressed',(b.dataset.lang=='en')==EN);
  b.addEventListener('click',()=>{
    try{localStorage.setItem('lang',b.dataset.lang)}catch{}
    // Starting over is simpler than redrawing every text, and drops a ?lang= that would win.
    if(location.search)location.href=location.pathname;else location.reload();
  });
}
