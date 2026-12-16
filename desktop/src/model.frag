#version 100
precision highp float;
varying vec3 point;
varying vec3 surface;
varying vec3 tint;
uniform vec3 eye;
vec3 sunDir(float time){
 float a=time*.016-.85;
 return normalize(vec3(sin(a),.75+.52*cos(a),.47));
}
vec3 illuminate(vec3 albedo,vec3 sun){
 float dusk=1.-smoothstep(.25,.78,sun.y);
 float diffuse=max(dot(surface,sun),0.);
 vec3 skylight=mix(vec3(.66,.73,.84),vec3(.47,.51,.71),dusk);
 vec3 key=mix(vec3(1.,.95,.8),vec3(1.,.53,.24),dusk);
 float rim=pow(1.-abs(dot(surface,normalize(eye-point))),3.);
 return albedo*(skylight+.49*key*diffuse)+key*.065*rim;
}
uniform float clock;
void main(){
 float dist=length(point-eye);
 vec3 color=illuminate(tint,sunDir(clock))*(.92+.1*clamp(point.y/30.,0.,1.));
 color=mix(color,vec3(.56,.72,.84),smoothstep(900.,10500.,dist)*.42);
 color=mix(color,vec3(.62,.77,.88),smoothstep(14000.,38000.,dist)*.36);
 color=color*(1.+color*.12)/(1.+color*.12*color);
 gl_FragColor=vec4(color,1.);
}
