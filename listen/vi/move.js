// Move dialogs by their titles or the grip. Never claim gestures on controls,
// body text or scrollable content. translate is independent of entry animations.
(() => {
  const viewport = window.visualViewport;
  const moving = new Set();
  const clamp = (n,min,max) => Math.max(min, Math.min(n,max));
  const fit = (box,x,y) => {
    const width=viewport?.width ?? innerWidth, height=viewport?.height ?? innerHeight;
    const left=viewport?.offsetLeft ?? 0, top=viewport?.offsetTop ?? 0;
    return [clamp(x,left+4,left+width-box.width-4),clamp(y,top+4,top+height-box.height-4)];
  };
  function move(panel,x,y) {
    const box=panel.getBoundingClientRect();
    if(!box.width || !box.height)return;
    const [tx,ty]=fit(box,x,y);
    panel.sxX=(panel.sxX||0)+tx-box.left;
    panel.sxY=(panel.sxY||0)+ty-box.top;
    panel.style.translate=panel.sxX+'px '+panel.sxY+'px';
    moving.add(panel);
  }
  function reset(panel){
    panel.sxX=panel.sxY=0;
    panel.style.removeProperty('translate');
    moving.delete(panel);
  }
  function keep(panel){
    if(!moving.has(panel))return;
    const box=panel.getBoundingClientRect();
    move(panel,box.left,box.top);
  }
  const resize=new ResizeObserver(entries=>entries.forEach(e=>keep(e.target)));
  for(const name of ['resize','scroll']) (viewport||window).addEventListener(name,()=>moving.forEach(keep));
  window.addEventListener('resize',()=>moving.forEach(keep));
  for(const panel of document.querySelectorAll('dialog,.panel,#sx-menu,#focus')){
    const grip=document.createElement('button');
    grip.type='button';
    grip.className='sx-grip';
    grip.setAttribute('aria-label','«move»');
    grip.title='«move» · ↔ ↕ · Home';
    grip.setAttribute('aria-keyshortcuts','ArrowLeft ArrowRight ArrowUp ArrowDown Home');
    if(panel.id==='focus') panel.append(grip);
    else panel.prepend(grip);
    resize.observe(panel);
    let drag=null;
    function start(e){
      if(!e.isPrimary || e.button!==0 || e.target.closest('a,input,select,textarea,button:not(.sx-grip)'))return;
      const box=panel.getBoundingClientRect();
      drag={id:e.pointerId,x:e.clientX-box.left,y:e.clientY-box.top};
      e.currentTarget.setPointerCapture(e.pointerId);
      panel.classList.add('sx-dragging');
      e.preventDefault();
    }
    const end=e=>{
      if(drag?.id!==e.pointerId)return;
      drag=null;
      panel.classList.remove('sx-dragging');
    };
    const title=panel.querySelector(':scope > header,:scope > h2,:scope > .sx-about');
    const handles=new Set([grip,title,panel.querySelector(':scope > h2')]);
    for(const h of handles){
      if(!h)continue;
      h.classList.add('sx-grab');
      h.addEventListener('pointerdown',start);
      h.addEventListener('pointermove',e=>{
        if(drag?.id===e.pointerId)move(panel,e.clientX-drag.x,e.clientY-drag.y);
      });
      for(const name of ['pointerup','pointercancel','lostpointercapture'])h.addEventListener(name,end);
      h.addEventListener('dblclick',()=>reset(panel));
    }
    grip.addEventListener('keydown',e=>{
      const step=e.shiftKey?40:12;
      const delta={ArrowLeft:[-step,0],ArrowRight:[step,0],ArrowUp:[0,-step],ArrowDown:[0,step]}[e.key];
      if(!delta && !['Home','Enter',' '].includes(e.key))return;
      e.preventDefault();
      e.stopPropagation();
      if(!delta){reset(panel);return;}
      const box=panel.getBoundingClientRect();
      move(panel,box.left+delta[0],box.top+delta[1]);
    });
    panel.addEventListener('close',()=>reset(panel));
    panel.addEventListener('toggle',e=>{
      if(e.newState==='closed')reset(panel);
    });
  }
})();
