in vec3 vC;
in float vRadius;
out vec4 o;
void main(){
    vec2 p=(gl_PointCoord-.5)*2.*vRadius;
    float r2=dot(p,p);
    float halo=smoothstep(1.65,5.,vRadius);
    float core=exp(-r2*mix(1.9,.94,halo));
    float veil=halo*(.115*exp(-.23*r2)+.028*exp(-.06*r2));
    float fade=1.-smoothstep(.69,1.,r2/(vRadius*vRadius));
    o=vec4(vC*(core+veil)*fade,0.);
}
