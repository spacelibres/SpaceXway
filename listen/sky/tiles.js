// Page table row z starts at 2^z-1. One texel holds the layer+1 and its
// fade weight. Keep the 1K overview available even if a detail request fails.
const galaxy = (() => {
  const shader=program(LIMB_V,`__GALAXY_SHADER__`);
  const status=document.getElementById('space');
  const capacity=matchMedia('(pointer:coarse)').matches ? 72 : 128;
  const pages=new Uint8Array(64*63*4);
  const resident=new Map(), loading=new Set(), failed=new Map();
  let wanted=new Map(), last=-Infinity, level=-1, readyAt=null;
  const array=gl.TEXTURE_2D_ARRAY;
  function texture(name,target,filter){
    const tex=gl.createTexture();
    bind(name,tex,target);
    gl.texParameteri(target,gl.TEXTURE_MIN_FILTER,filter);
    gl.texParameteri(target,gl.TEXTURE_MAG_FILTER,filter);
    gl.texParameteri(target,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
    gl.texParameteri(target,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    return tex;
  }
  // Day and page units are rebound by Earth after the sky pass.
  const atlas=texture('galaxy',array,gl.LINEAR);
  gl.texStorage3D(array,1,gl.RGBA8,256,256,capacity);
  const table=texture('page',gl.TEXTURE_2D,gl.NEAREST);
  gl.texStorage2D(gl.TEXTURE_2D,1,gl.RGBA8,64,63);
  const overview=texture('day',gl.TEXTURE_2D,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.REPEAT);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,1,1,0,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array([0,0,0,255]));
  const map=new Image();
  map.decoding='async';
  map.src='gaia-dr4.jpg';
  map.decode().then(()=>{
    bind('day',overview);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,map);
    readyAt=performance.now();
  }).catch(()=>{status.dataset.skyFallback='true';});

  function allocate(){
    if(resident.size<capacity)return resident.size;
    for(const [id,tile] of resident){
      if(wanted.has(id))continue;
      pages[id*4]=0;
      resident.delete(id);
      return tile.layer;
    }
    return -1;
  }
  async function loadTile(id,path){
    loading.add(id);
    let bitmap;
    try {
      const response=await fetch('/gaia/dr4-v1/'+path+'.jpg');
      if(!response.ok)throw Error(String(response.status));
      if(!wanted.has(id))return;
      bitmap=await createImageBitmap(await response.blob());
      if(!wanted.has(id))return;
      if(bitmap.width!==256||bitmap.height!==256)throw Error('Gaia tile size');
      const layer=allocate();
      if(layer<0)return;
      bind('galaxy',atlas,array);
      gl.texSubImage3D(array,0,0,0,layer,256,256,1,gl.RGBA,gl.UNSIGNED_BYTE,bitmap);
      resident.set(id,{layer,born:performance.now()});
      pages[id*4]=layer+1;
      pages[id*4+1]=0;
      failed.delete(id);
    } catch {
      failed.set(id,performance.now()+30000);
    } finally {
      bitmap?.close();
      loading.delete(id);
      pump();
    }
  }
  function pump(){
    for(const [id,path] of wanted){
      if(loading.size>=4)return;
      if(!resident.has(id)&&!loading.has(id)&&!(failed.get(id)>performance.now()))loadTile(id,path);
    }
  }
  // Mirror galaxy.frag's inverse projection. Include the screen perimeter,
  // skip the solid planet and reduce LOD if the whole view cannot fit in VRAM.
  function selectTiles(c,s,scale,z){
    const rows=1<<z, cols=2*rows, seen=new Map();
    const nx=Math.ceil(W/36), ny=Math.ceil(H/36);
    for(let j=0;j<=ny;j++)for(let i=0;i<=nx;i++){
      const x=i/nx,y=j/ny;
      if(hidden(add(view.eye,ray(x*W,y*H),60)))continue;
      const a=((2*x-1)/scale-view.sx)*view.tx,b=((1-2*y)/scale-view.sy)*view.ty;
      const d=norm(add(add(view.fwd,view.right,a),view.up,b));
      const X=c*d[0]+s*d[2],Y=s*d[0]-c*d[2],Z=d[1];
      const gx=-.0548755604*X-.8734370902*Y-.4838350155*Z;
      const gy= .4941094279*X-.4448296300*Y+.7469822445*Z;
      const gz=-.8676661490*X-.1980763734*Y+.4559837762*Z;
      const col=floor((.5-atan2(gy,gx)/TAU)*cols)%cols;
      const row=clamp(floor((.5-asin(clamp(gz,-1,1))/PI)*rows),0,rows-1);
      const id=(rows-1+row)*64+col;
      const distance=(x-.5)**2+(y-.5)**2;
      if(!seen.has(id)||distance<seen.get(id).distance)
        seen.set(id,{distance,path:z+'/'+col+'/'+row});
    }
    return seen;
  }
  function update(now,c,s,scale){
    if(now-last>=130){
      last=now;
      const desired=PI*targets.h*scale/view.ty;
      let z=clamp(Math.round(Math.log2(desired/500)+.28),0,5);
      if(level>=0 && abs(Math.log2(desired/500)+.28-level)<.58)z=level;
      let seen=selectTiles(c,s,scale,z);
      while(seen.size>capacity && z>0)seen=selectTiles(c,s,scale,--z);
      level=z;
      wanted=new Map([...seen].sort((a,b)=>a[1].distance-b[1].distance).map(([id,t])=>[id,t.path]));
      for(const id of wanted.keys()){
        const tile=resident.get(id);
        if(tile){resident.delete(id);resident.set(id,tile);}
      }
      status.dataset.lod=String(z);
      status.dataset.galaxy=String(500<<z);
      status.dataset.visible=String(wanted.size);
      status.dataset.tiles=String([...wanted.keys()].filter(id=>resident.has(id)).length);
      pump();
    }
    for(const [id,tile] of resident)pages[id*4+1]=255*ease(0,320,now-tile.born);
    bind('page',table);
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,64,63,gl.RGBA,gl.UNSIGNED_BYTE,pages);
  }
  return (spin,scale,reveal,primary,aux)=>{
    const exposure=clamp(look.galaxy ?? 1,0,2);
    if(exposure===0){wanted.clear();return;}
    const c=cos(spin),s=sin(spin),now=performance.now();
    update(now,c,s,scale);
    const rays=new Float32Array([...mul(view.right,view.tx/scale),...mul(view.up,view.ty/scale),...view.fwd]);
    shader.set(F,{uGalaxy:bind('day',overview),uTiles:bind('galaxy',atlas,array),uPages:bind('page',table),
      uLevel:level,uRay:rays,uShift:[view.sx*scale,view.sy*scale],uRotation:[c,s],
      uSkyPrimary:primary,uSkyAux:aux,uExposure:exposure*reveal,
      uOverview:readyAt===null ? 0 : ease(0,850,now-readyAt)});
    gl.bindVertexArray(bare);
    gl.drawArrays(gl.TRIANGLES,0,3);
  };
})();
