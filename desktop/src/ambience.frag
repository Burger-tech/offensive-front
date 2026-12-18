#version 100
precision highp float;
varying vec3 tint;
varying vec3 surface;
varying vec2 uv;
varying vec3 point;
uniform float clock;
void main(){
 if(surface.x>4.5){
  float ripple=sin(point.x*3.6+point.z*5.4+clock*3.)+sin(point.z*8.1-clock*4.1);
  vec2 q=uv+vec2(.09*ripple,0.);
  float glint=(1.-smoothstep(.0,1.,dot(q,q)))*(.48+.25*ripple);
  gl_FragColor=vec4(tint,surface.y*max(0.,glint));
  return;
 }
 if(surface.x>3.5){
  float along=uv.x*.5+.5;
  float cone=1.-smoothstep(.03,.14+.86*along,abs(uv.y));
  float fade=1.-smoothstep(0.,1.,along);
  gl_FragColor=vec4(tint,surface.y*cone*fade*fade);
  return;
 }
 float r=dot(uv,uv);
 if(r>=1.)discard;
 float a=1.-sqrt(r);
 if(surface.x>2.5){
  a=1.-smoothstep(.4,.87,r);
 }else if(surface.x>1.5){
  float ripple=sqrt(r)+.035*sin(point.x*4.+clock*3.)*sin(point.z*3.);
  a=1.-smoothstep(.025,.15,abs(ripple-.79));
 }else if(surface.x>.5){
  float roll=sin(point.y*3.-clock*2.4+sin(point.x*3.));
  a*=.75+.25*roll;
 }else{
  a=a*a;
 }
 gl_FragColor=vec4(tint,surface.y*a);
}
