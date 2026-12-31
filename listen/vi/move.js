// Modeless windows share the globe. Only the grab handle must stay in reach.
(() => {
  const viewport=window.visualViewport;
  const panels=[...document.querySelectorAll('dialog,.panel,#sx-menu,#focus')];
  const positions=new Map();
  const key=p=>'sx.window.'+p.id;
  const clamp=(x,lo,hi)=>Math.max(lo,Math.min(x,hi));
  let topZ=30;
  const raise=p=>{p.style.zIndex=String(++topZ);};
  function place(panel,x,y){
    const box=panel.getBoundingClientRect();
    if(!box.width||!box.height)return;
    const left=viewport?.offsetLeft ?? 0,top=viewport?.offsetTop ?? 0;
    const w=viewport?.width ?? innerWidth,h=viewport?.height ?? innerHeight;
    const cx=box.width/2;
    x=clamp(x,left+36-cx,left+w-36-cx);
    y=clamp(y,top+2,top+h-48);
    panel.sxX=(panel.sxX||0)+x-box.left;
    panel.sxY=(panel.sxY||0)+y-box.top;
    panel.style.translate=panel.sxX+'px '+panel.sxY+'px';
    positions.set(panel,[x,y]);
  }
  function save(panel){
    try{sessionStorage.setItem(key(panel),JSON.stringify(positions.get(panel)));}catch{}
  }
  function reset(panel){
    positions.delete(panel);
    panel.sxX=panel.sxY=0;
    panel.style.removeProperty('translate');
    try{sessionStorage.removeItem(key(panel));}catch{}
  }
  function keep(panel){
    if(positions.has(panel))place(panel,...positions.get(panel));
  }
  const resize=new ResizeObserver(entries=>entries.forEach(e=>keep(e.target)));
  const fit=()=>panels.forEach(keep);
  viewport?.addEventListener('resize',fit);
  viewport?.addEventListener('scroll',fit);
  window.addEventListener('resize',fit);
  window.addEventListener('keydown',e=>{
    if(e.key!=='Escape'||e.isComposing)return;
    const dialogs=panels.filter(p=>p.open).sort((a,b)=>+b.style.zIndex- +a.style.zIndex);
    if(!dialogs.length)return;
    e.preventDefault();
    e.stopImmediatePropagation();
    dialogs[0].close();
  },true);
  const control='a,input,select,textarea,label,summary,pre,code,button:not(.sx-grip),[role="button"],[contenteditable]';
  for(const panel of panels){
    const grip=document.createElement('button');
    grip.type='button';
    grip.className='sx-grip sx-grab';
    grip.setAttribute('aria-label','«move»');
    grip.title='«move» · ↔ ↕ · Home';
    grip.setAttribute('aria-keyshortcuts','ArrowLeft ArrowRight ArrowUp ArrowDown Home');
    if(panel.id==='focus')panel.append(grip);
    else panel.prepend(grip);
    for(const title of panel.querySelectorAll(':scope > header,:scope > h2,:scope > .sx-about,:scope > small'))
      title.classList.add('sx-grab');
    try{
      const p=JSON.parse(sessionStorage.getItem(key(panel)));
      if(Array.isArray(p)&&p.length===2&&p.every(Number.isFinite))positions.set(panel,p);
    }catch{}
    resize.observe(panel);
    const opened=()=>{
      if(panel.getClientRects().length){raise(panel);keep(panel);}
    };
    new MutationObserver(opened).observe(panel,{attributes:true,attributeFilter:['hidden','open']});
    panel.addEventListener('toggle',opened);
    opened();
    let drag=null;
    panel.addEventListener('pointerdown',e=>{
      raise(panel);
      if(!e.isPrimary||e.button!==0||e.target.closest(control))return;
      const handle=e.target.closest('.sx-grab');
      if(!handle && (e.pointerType==='touch'||e.shiftKey||e.altKey))return;
      const box=panel.getBoundingClientRect();
      if(!handle && e.clientX>box.left+panel.clientWidth)return;
      drag={id:e.pointerId,x:e.clientX-box.left,y:e.clientY-box.top};
      (handle||panel).setPointerCapture(e.pointerId);
      panel.classList.add('sx-dragging');
      e.preventDefault();
    });
    panel.addEventListener('pointermove',e=>{
      if(drag?.id===e.pointerId)place(panel,e.clientX-drag.x,e.clientY-drag.y);
    });
    function end(e){
      if(drag?.id!==e.pointerId)return;
      drag=null;
      panel.classList.remove('sx-dragging');
      if(positions.has(panel))save(panel);
    }
    for(const name of ['pointerup','pointercancel','lostpointercapture'])panel.addEventListener(name,end);
    panel.addEventListener('dblclick',e=>{
      if(e.target.closest('.sx-grab')&&!e.target.closest(control))reset(panel);
    });
    grip.addEventListener('keydown',e=>{
      const step=e.shiftKey?40:12;
      const delta={ArrowLeft:[-step,0],ArrowRight:[step,0],ArrowUp:[0,-step],ArrowDown:[0,step]}[e.key];
      if(!delta&&!['Home','Enter',' '].includes(e.key))return;
      e.preventDefault();
      e.stopPropagation();
      if(!delta){reset(panel);return;}
      const box=panel.getBoundingClientRect();
      place(panel,box.left+delta[0],box.top+delta[1]);
      save(panel);
    });
  }
})();
