/* SpaceXway.com, GPL-3.0-only. The sky is drawn in the same inertial
   frame as the stars and rotates with sidereal time, behind the Earth. */
const sxSky = __SKY_JSON__;
const stars = (() => {
  const bytes = atob('__GAIA__'), byte = i => bytes.charCodeAt(i);
  const u24 = i => (byte(i) + 256 * byte(i+1) + 65536 * byte(i+2)) / 16777215;
  const a = new Float32Array((bytes.length / 9 + 9096) * 7);
  const hues = [[-.55,.58,.69,1],[0,.76,.86,1],[.65,.98,.98,1],[1,1,.92,.8],[1.65,1,.79,.6],[3.5,1,.55,.32]];
  let n = 0;
  function point(ra, de, mag, bp) {
    let k = 0;
    while (k < hues.length-2 && bp > hues[k+1][0]) k++;
    const l = hues[k], h = hues[k+1], f = clamp((bp-l[0])/(h[0]-l[0]),0,1);
    const b = clamp(0.57 * 10 ** (-.21 * (mag-1)), .009, 1.15);
    const o = n++ * 7;
    a.set(dir(de,ra),o);
    for(let c=1;c<4;c++) a[o+2+c] = lerp(l[c],h[c],f);
    a[o+6] = b;
  }
  // Very bright stars can saturate Gaia. Include the bright catalogue
  // only where there is no DR4 match within 0.08 degrees.
  const bright = [];
  for(let i=0;i<bytes.length;i+=9) {
    const ra=u24(i)*TAU, de=(u24(i+3)-.5)*PI;
    const mag=((byte(i+6) | byte(i+7)<<8)<<16>>16)/1000;
    point(ra,de,mag,byte(i+8)===255 ? .65 : byte(i+8)/50-.6);
    if(mag<5) bright.push(dir(de,ra));
  }
  const S=SEED.chart.stars, q=i=>CODE[S[i]], limit=cos(.08*D);
  for(let i=0;i<S.length;i+=6){
    const mag=q(i+4)/7.4-1.6;
    if(mag>3.5) continue;
    const ra=(q(i)*64+q(i+1))/4096*TAU, de=(q(i+2)*64+q(i+3))/4096*PI-PI/2;
    const p=dir(de,ra);
    if(!bright.some(b=>dot(p,b)>limit)) point(ra,de,mag,(q(i+5)/25-.4)*1.3);
  }
  return Object.assign(mesh(a.subarray(0,n*7),7,[[0,3,0],[1,4,3]]),{n});
})();
const drawFigures = (() => {
  const figure = program(`layout(location=0) in vec3 p;
    uniform float uSpin;
    void main() {
      float c=cos(uSpin),s=sin(uSpin);
      vec3 d=vec3(c*p.x+s*p.z,p.y,c*p.z-s*p.x);
      gl_Position=uVP*vec4(uEye+d*60.,1.);
      gl_Position.z=.99999*gl_Position.w;
    }`, `uniform vec3 uHue; uniform float uStrength; out vec4 o;
    void main(){o=vec4(uHue*uStrength,uStrength);}`);
  const paths = mesh(new Float32Array(sxSky.edges),3,[[0,3,0]]);
  const box=document.createElement('div');
  box.id='sx-sky'; box.setAttribute('aria-hidden','true');
  document.getElementById('space').after(box);
  const lang=document.documentElement.lang;
  const labels=sxSky.names.map(([id,p,names])=>{
    const node=document.createElement('span');
    node.textContent=names[lang] || names.la;
    node.dataset.iau=id;
    box.append(node);
    return {p,node};
  });
  const vp=new Float32Array(16);
  return (spin,m)=>{
    // Widen the celestial field only. All three sky layers share that scale.
    const scale=W<640 ? .35 : .48;
    vp.set(view.vp);
    for(let i=0;i<16;i+=4){vp[i]*=scale;vp[i+1]*=scale;}
    const forward=norm([vp[3],vp[7],vp[11]]);
    const strength=clamp(look.figures ?? .4,0,1) * .24 * (1-m);
    if(strength>0){
      figure.set(F,{uVP:vp,uSpin:-spin,uHue:LINE.map(c=>.55+.45*c),uStrength:strength});
      gl.bindVertexArray(paths.vao);
      gl.drawArrays(gl.LINES,0,sxSky.edges.length/3);
    }
    P.star.set(F,{uVP:vp,uSpin:-spin});
    box.hidden=m>.02 || look.figNames===false;
    if(box.hidden)return;
    const c=cos(spin), s=sin(spin), used=[];
    for(const {p,node} of labels){
      const v=[c*p[0]-s*p[2],p[1],c*p[2]+s*p[0]];
      const ray=norm(add(mul(v,scale),forward,dot(forward,v)*(1-scale)));
      const q=add(view.eye,ray,60), r=project(q);
      let show=false;
      if(r && r[0]>28 && r[0]<W-28 && r[1]>106 && r[1]<H-78 && !hidden(q)){
        const x=r[0],y=r[1],half=Math.max(26,node.textContent.length*3.6);
        const b=dot(view.eye,ray), limb=dot(view.eye,view.eye)-b*b;
        if((b>=0 || limb>1.12) && !used.some(a=>abs(x-a[0])<a[2]+half && abs(y-a[1])<20)){
          used.push([x,y,half]);
          node.style.transform='translate3d('+x.toFixed(1)+'px,'+y.toFixed(1)+'px,0) translate(-50%,-50%)';
          show=true;
        }
      }
      if(node.hidden===show) node.hidden=!show;
    }
  };
})();
