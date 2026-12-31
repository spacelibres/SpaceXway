// Project a catalogue direction in the same frame as the constellations.
layout(location=0) in vec3 p;
layout(location=1) in vec4 s;
layout(location=2) in float aOrder;
uniform float uSpin;
uniform float uLight;
uniform float uDensity,uTwinkle;
out vec3 vC;
out float vRadius;
void main(){
    float c=cos(uSpin), k=sin(uSpin);
    vec3 d=vec3(p.x*c+p.z*k, p.y, p.z*c-p.x*k);
    gl_Position=uVP*vec4(uEye+d*60.,1.);
    gl_Position.z=gl_Position.w*.99999;
    // A perspective lens spreads a solid angle over 1/cos(theta)^3 times
    // as many pixels near the edge. Limit compensation in very wide views.
    float mu=clamp(gl_Position.w/60.,0.,1.);
    float budget=clamp(24./max(.34,mu*mu*mu),24.,70.)*uDensity;
    float weight=1.-smoothstep(.76,1.24,(aOrder+.5)/budget);
    // s.w is observed G in magnitudes. Compress the flux range for display.
    float flux=exp2(-1.328771238*(s.w-6.));
    float light=pow(flux,.40);
    float bright=smoothstep(.50,1.8,light);
    // Preserve navigation stars and resolve fainter neighbours with zoom.
    weight=mix(weight*min(1.,.8*uDensity),1.,bright);
    float halo=smoothstep(.28,3.,light);
    vRadius=mix(1.6,5.2,halo)+min(.8,.035*light);
    gl_PointSize=2.*vRadius*max(uPx,1.25);
    float peak=7.*(1.-exp(-.072*light));
    // Fixed sky coordinates seed two independent smooth waves per star.
    // Integer cycles per minute meet continuously at the engine's hour wrap.
    uint seed=floatBitsToUint(p.x) ^ (floatBitsToUint(p.z)*1664525u);
    seed=(seed^(seed>>16u))*2246822519u;
    seed^=seed>>13u;
    vec2 phase=vec2(seed&255u,(seed>>8u)&255u)/256.;
    vec2 cycles=vec2(12u+((seed>>16u)&31u),49u+((seed>>21u)&63u));
    vec2 wave=sin(6.2831853*(phase+cycles*(mod(uT,60.)/60.)));
    float pulse=1.+uTwinkle*mix(.24,.13,bright)*dot(wave,vec2(.68,.32));
    vC=s.rgb*(peak*weight*uLight*pulse*(1.-uMap));
}
