// Project a catalogue direction in the same frame as the constellations.
layout(location=0) in vec3 p;
layout(location=1) in vec4 s;
layout(location=2) in float aOrder;
uniform float uSpin;
out vec3 vC;
void main(){
    float c=cos(uSpin), k=sin(uSpin);
    vec3 d=vec3(p.x*c+p.z*k, p.y, p.z*c-p.x*k);
    gl_Position=uVP*vec4(uEye+d*60.,1.);
    gl_Position.z=gl_Position.w*.99999;
    // A perspective lens spreads a solid angle over 1/cos(theta)^3 times
    // as many pixels near the edge. Limit compensation in very wide views.
    float mu=clamp(gl_Position.w/60.,0.,1.);
    float budget=clamp(24./max(.34,mu*mu*mu),24.,70.);
    float weight=1.-smoothstep(.76,1.24,(aOrder+.5)/budget);
    float b=s.w;
    float bright=smoothstep(.086,.12,b);
    weight=mix(weight,1.,bright);
    gl_PointSize=(2.3+3.2*smoothstep(.10,1.,b))*max(uPx,1.3);
    float glow=(.071+b*1.05+b*b*2.2)*(.92+.08*sin(uT*(1.+2.*fract(b*91.))+p.x*90.));
    vC=s.rgb*glow*weight*(1.-uMap);
}
