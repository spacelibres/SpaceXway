// ESA/Gaia/DPAC, DR4 Cartesian map in Galactic coordinates. See sky-credits.txt.
in vec3 vD;
uniform sampler2D uGalaxy;
uniform vec2 uRotation;
uniform float uExposure;
out vec4 o;
void main(){
    // Undo sidereal rotation and map the engine's x,y,z to ICRS X,Y,Z.
    vec3 d=normalize(vD);
    float c=uRotation.x,s=uRotation.y;
    vec3 p=vec3(c*d.x+s*d.z,s*d.x-c*d.z,d.y);
    vec3 g=vec3(dot(p,vec3(-.0548755604,-.8734370902,-.4838350155)),
                dot(p,vec3( .4941094279,-.4448296300, .7469822445)),
                dot(p,vec3(-.8676661490,-.1980763734, .4559837762)));
    vec2 uv=vec2(.5-atan(g.y,g.x)/(2.*PI),.5-asin(clamp(g.z,-1.,1.))/PI);
    // Correct texture derivatives at the Galactic longitude wrap.
    vec2 dx=dFdx(uv),dy=dFdy(uv);
    dx.x-=round(dx.x); dy.x-=round(dy.x);
    vec3 survey=textureGrad(uGalaxy,uv,dx,dy).rgb;
    float lum=dot(survey,vec3(.2126,.7152,.0722));
    vec3 light=pow(max(mix(vec3(lum),survey,1.55),vec3(0.)),vec3(1.51));
    vec3 base=vec3(.009,.015,.031);
    o=vec4((base+light*vec3(.39,.38,.43))*uExposure*(1.-uMap),0.);
}
