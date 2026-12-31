/* SpaceXway.com, GPL-3.0-only. The sky is drawn in the same inertial
   frame as the stars and rotates with sidereal time, behind the Earth. */
const sxSky = __SKY_JSON__;
const skyOrder=atob('__ORDER__');
const stars = (() => {
  const bytes = atob('__GAIA__'), byte = i => bytes.charCodeAt(i);
  const u24 = i => (byte(i) + 256 * byte(i+1) + 65536 * byte(i+2)) / 16777215;
  const a = new Float32Array((bytes.length / 11 + 9096) * 8);
  // Bright Star Catalogue supplement only. Gaia colours were calibrated in Rust.
  const hues = [[-.55,.58,.69,1],[0,.76,.86,1],[.65,.98,.98,1],[1,1,.92,.8],[1.65,1,.79,.6],[3.5,1,.55,.32]];
  let n = 0;
  function point(ra,de,mag,r,g,b,rank=0){
    const o=n++*8;
    a.set(dir(de,ra),o);
    a[o+3]=r;a[o+4]=g;a[o+5]=b;
    a[o+6]=mag;a[o+7]=rank;
  }
  // Very bright stars can saturate Gaia. Include the bright catalogue
  // only where there is no DR4 match within 0.08 degrees.
  const bright = [];
  for(let i=0;i<bytes.length;i+=11) {
    const ra=u24(i)*TAU, de=(u24(i+3)-.5)*PI;
    const mag=((byte(i+6) | byte(i+7)<<8)<<16>>16)/1000;
    point(ra,de,mag,byte(i+8)/255,byte(i+9)/255,byte(i+10)/255,skyOrder.charCodeAt(i/11));
    if(mag<5) bright.push(dir(de,ra));
  }
  const S=SEED.chart.stars, q=i=>CODE[S[i]], limit=cos(.08*D);
  for(let i=0;i<S.length;i+=6){
    const mag=q(i+4)/7.4-1.6;
    if(mag>3.5) continue;
    const ra=(q(i)*64+q(i+1))/4096*TAU, de=(q(i+2)*64+q(i+3))/4096*PI-PI/2;
    const p=dir(de,ra);
    if(bright.some(b=>dot(p,b)>limit))continue;
    const bp=(q(i+5)/25-.4)*1.3;
    let k=0;
    while(k<hues.length-2 && bp>hues[k+1][0])k++;
    const l=hues[k], h=hues[k+1], f=clamp((bp-l[0])/(h[0]-l[0]),0,1);
    point(ra,de,mag,...[1,2,3].map(j=>lerp(l[j],h[j],f)));
  }
  return Object.assign(mesh(a.subarray(0,n*8),8,[[0,3,0],[1,4,3],[2,1,7]]),{n});
})();
// Keep the first paint independent of the extra catalogue. Stream converted
// vertices to a separate buffer in bounded batches between frames.
const faintField = (() => {
  const count=__FAINT_COUNT__;
  let field=null, ready=0;
  const status=document.getElementById('space');
  status.dataset.gaia='104343';
  fetch('dr4-light.bin').then(response=>{
    if(!response.ok)throw Error(String(response.status));
    return response.arrayBuffer();
  }).then(bytes=>{
    if(bytes.byteLength!==count*11)throw Error('Gaia DR4 size');
    const src=new DataView(bytes);
    const fraction=i=>(src.getUint16(i,true)+65536*src.getUint8(i+2))/16777215;
    const chunk=new Float32Array(12288*8);
    field=mesh(count*8*4,8,[[0,3,0],[1,4,3],[2,1,7]]);
    function upload(){
      const size=Math.min(chunk.length/8,count-ready);
      for(let i=0;i<size;i++){
        const offset=11*(ready+i), p=i*8;
        const ra=fraction(offset)*TAU, de=(fraction(offset+3)-.5)*PI;
        const g=src.getInt16(offset+6,true)/1000;
        const cd=cos(de);
        chunk[p]=cos(ra)*cd;
        chunk[p+1]=sin(de);
        chunk[p+2]=-sin(ra)*cd;
        for(let j=0;j<3;j++)chunk[p+3+j]=src.getUint8(offset+8+j)/255;
        chunk[p+6]=g;
        chunk[p+7]=skyOrder.charCodeAt(skyOrder.length-count+ready+i);
      }
      field.put(chunk,ready*32,size*8);
      ready+=size;
      if(ready<count)requestAnimationFrame(upload);
      else status.dataset.gaia=String(104343+count);
    }
    requestAnimationFrame(upload);
  }).catch(()=>{status.dataset.skyFallback='true';});
  return ()=>{
    if(!ready)return;
    gl.bindVertexArray(field.vao);
    gl.drawArrays(gl.POINTS,0,ready);
  };
})();
// Invert the same camera as the star layer. Keep a dim night sky on slow
// links and fade in the aligned diffuse survey when the texture is ready.
const galaxy = (() => {
  const shader=program(LIMB_V,`__GALAXY_SHADER__`);
  const tex=gl.createTexture(), status=document.getElementById('space');
  let readyAt=null;
  bind('galaxy',tex);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,1,1,0,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array([0,0,0,255]));
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.REPEAT);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
  const map=new Image();
  map.decoding='async';
  map.src='gaia-dr4.jpg';
  map.decode().then(()=>{
    if(map.naturalWidth!==4096 || map.naturalHeight!==2048)throw Error('DR4 map size');
    let source=map;
    if(gl.getParameter(gl.MAX_TEXTURE_SIZE)<4096 || W<700){
      source=document.createElement('canvas');
      source.width=2048;source.height=1024;
      source.getContext('2d').drawImage(map,0,0,2048,1024);
    }
    bind('galaxy',tex);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,source);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
    status.dataset.galaxy=String(source.width);
    readyAt=performance.now();
  }).catch(()=>{status.dataset.galaxy='fallback';});
  return (spin,scale)=>{
    const exposure=clamp(look.galaxy ?? 1,0,2);
    if(exposure===0)return;
    const ray=new Float32Array([...mul(view.right,view.tx/scale),...mul(view.up,view.ty/scale),...view.fwd]);
    shader.set(F,{uGalaxy:bind('galaxy',tex),uRay:ray,uShift:[view.sx*scale,view.sy*scale],
      uRotation:[cos(spin),sin(spin)],uExposure:exposure*(readyAt===null ? .45 : lerp(.45,1,ease(0,850,performance.now()-readyAt)))});
    gl.bindVertexArray(bare);
    gl.drawArrays(gl.TRIANGLES,0,3);
  };
})();
const figures = (() => {
  const figure = program(`layout(location=0) in vec3 p;
    uniform float uSpin;
    out float depthFade;
    void main() {
      float c=cos(uSpin),s=sin(uSpin);
      vec3 d=vec3(c*p.x+s*p.z,p.y,c*p.z-s*p.x);
      gl_Position=uVP*vec4(uEye+d*60.,1.);
      gl_Position.z=.99999*gl_Position.w;
      depthFade=.58+.42*smoothstep(.45,.95,gl_Position.w/60.);
    }`, `in float depthFade; uniform vec3 uHue; uniform float uStrength; out vec4 o;
    void main(){o=vec4(uHue*uStrength,uStrength)*depthFade;}`);
  const paths = mesh(new Float32Array(sxSky.edges),3,[[0,3,0]]);
  const box=document.createElement('div');
  box.id='sx-sky'; box.setAttribute('aria-hidden','true');
  document.getElementById('space').after(box);
  const lang=document.documentElement.lang;
  const labels=sxSky.names.map(([id,p,names,anchors])=>{
    const node=document.createElement('span');
    node.textContent=names[lang] || names.la;
    node.dataset.iau=id;
    node.style.visibility='hidden';
    box.append(node);
    return {node,points:[p,...anchors],last:0,lastPoint:0};
  });
  let measure=true, c=1, s=0, scale=1, forward;
  document.fonts.ready.then(()=>{measure=true;});
  addEventListener('resize',()=>{measure=true;});
  const vp=new Float32Array(16);
  function draw(spin,m){
    // Widen the celestial field only. All three sky layers share that scale.
    scale=W<640 ? .35 : .48;
    vp.set(view.vp);
    for(let i=0;i<16;i+=4){vp[i]*=scale;vp[i+1]*=scale;}
    forward=norm([vp[3],vp[7],vp[11]]);
    if(m<1)galaxy(spin,scale);
    const strength=clamp(look.figures ?? .4,0,1) * .115 * (1-m);
    if(strength>0){
      figure.set(F,{uVP:vp,uSpin:-spin,uHue:LINE.map(c=>.55+.45*c),uStrength:strength});
      gl.bindVertexArray(paths.vao);
      gl.drawArrays(gl.LINES,0,sxSky.edges.length/3);
    }
    P.star.set(F,{uVP:vp,uSpin:-spin,uLight:clamp(look.starlight ?? 1,0,2)});
    if(m<1 && look.faintStars!==false)faintField();
    box.hidden=m>.02 || look.figNames===false;
    c=cos(spin); s=sin(spin);
  }
  function projected(p){
    const v=[c*p[0]-s*p[2],p[1],c*p[2]+s*p[0]];
    const d=norm(add(mul(v,scale),forward,dot(forward,v)*(1-scale)));
    const q=add(view.eye,d,60);
    return hidden(q) ? null : project(q);
  }
  // Project the same line endpoints used by WebGL. The rectangle axes and
  // segment normal give a separating-axis test for a padded label.
  const lines=[];
  function lineBounds(){
    lines.length=0;
    if(!(look.figures ?? .4))return;
    const e=sxSky.edges;
    const point=i=>{
      const x=c*e[i]-s*e[i+2],y=e[i+1],z=c*e[i+2]+s*e[i];
      const w=vp[3]*x+vp[7]*y+vp[11]*z;
      if(w<=0)return null;
      return [(1+(vp[0]*x+vp[4]*y+vp[8]*z)/w)*W/2,
              (1-(vp[1]*x+vp[5]*y+vp[9]*z)/w)*H/2];
    };
    for(let i=0;i<e.length;i+=6){
      const a=point(i),b=point(i+3);
      if(!a||!b)continue;
      const l=min(a[0],b[0]),r=max(a[0],b[0]),t=min(a[1],b[1]),u=max(a[1],b[1]);
      if(r<0||l>W||u<0||t>H)continue;
      lines.push({l,r,t,u,x:a[0],y:a[1],dx:b[0]-a[0],dy:b[1]-a[1]});
    }
  }
  function nearLine(left,top,right,bottom,pad){
    const x=(left+right)/2,y=(top+bottom)/2;
    const w=(right-left)/2+pad,h=(bottom-top)/2+pad;
    for(const b of lines){
      if(x+w<b.l||x-w>b.r||y+h<b.t||y-h>b.u)continue;
      if(abs((x-b.x)*b.dy-(y-b.y)*b.dx)<=w*abs(b.dy)+h*abs(b.dx))return true;
    }
    return false;
  }
  const shifts=[[0,0],[0,-1],[0,1],[-1,0],[1,0],[-1,-1],[1,-1],[-1,1],[1,1],[0,-2],[0,2]];
  // Layout runs AFTER station.js places the current frame's labels. Read all
  // measured rectangles before changing the DOM, including fading tags.
  const obstacles=['#marks > div','.rx-mark:not([hidden]) > span','#tip','.panel',
    'dialog[open]','#sx-menu','#focus','#zoom','#time','#credit','#dock','.bar'].join(',');
  function layout(){
    if(!forward || box.hidden)return;
    if(measure){
      for(const item of labels){
        const r=item.node.getBoundingClientRect();
        item.w=Math.ceil(r.width);item.h=Math.ceil(r.height);
      }
      measure=false;
    }
    lineBounds();
    const taken=[];
    for(const el of document.querySelectorAll(obstacles)){
      if(el.hidden || !el.getClientRects().length)continue;
      const css=getComputedStyle(el);
      if(css.visibility==='hidden' || (+css.opacity===0 && el.style.opacity!=='1'))continue;
      const r=el.getBoundingClientRect();
      if(r.width && r.height)taken.push(r);
    }
    const small=W<700, gap=small?6:9, margin=small?10:16;
    const eclipsed=(x,y)=>hidden(add(view.eye,ray(x,y),60));
    for(const item of labels){
      const {w,h,node,points}=item;
      let place=null;
      // Prefer the centre, then a visible star in the same constellation.
      outer: for(let i=0;i<points.length;i++){
        const r=projected(points[i]);
        if(!r || r[0]<0 || r[0]>W || r[1]<0 || r[1]>H)continue;
        const x=r[0], y=r[1];
        const previous=i===item.lastPoint ? item.last : 0;
        for(let j=-1;j<shifts.length;j++){
          if(j===previous)continue;
          const choice=j<0 ? previous : j;
          const [dx,dy]=shifts[choice];
          const left=clamp(x-w/2+dx*(w/2+14),margin,W-w-margin);
          const top=clamp(y-h/2+dy*(h+10),margin,H-h-margin);
          const right=left+w, bottom=top+h;
          if(left<margin || top<margin || right>W-margin || bottom>H-margin)continue;
          if(taken.some(b=>left<b.right+gap && b.left<right+gap && top<b.bottom+gap && b.top<bottom+gap))continue;
          if(nearLine(left,top,right,bottom,small?5:8))continue;
          const pad=small?8:14;
          if(eclipsed(left-pad,top-pad)||eclipsed(right+pad,top-pad)||
             eclipsed(left-pad,bottom+pad)||eclipsed(right+pad,bottom+pad)||
             eclipsed(left+w/2,top+h/2))continue;
          place={left,top,right,bottom};
          item.last=choice; item.lastPoint=i;
          taken.push(place);
          break outer;
        }
      }
      if(place){
        const distance=hypot((place.left+w/2-W/2)/W,(place.top+h/2-H/2)/H);
        node.style.opacity=clamp(.89-distance*.35,.66,.84).toFixed(2);
        node.style.transform='translate3d('+Math.round(place.left)+'px,'+Math.round(place.top)+'px,0)';
      }
      const vis=place?'visible':'hidden';
      if(node.style.visibility!==vis)node.style.visibility=vis;
    }
  }
  return {draw,layout};
})();
