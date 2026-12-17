#version 100
precision highp float;
varying vec3 tint;
varying vec3 surface;
varying vec2 uv;
varying vec3 point;
uniform float clock;
void main(){
 float r=dot(uv,uv);
 if(r>=1.)discard;
 float a=1.-sqrt(r);
 if(surface.x>.5){
  float roll=sin(point.y*3.-clock*2.4+sin(point.x*3.));
  a*=.75+.25*roll;
 }else{
  a=a*a;
 }
 gl_FragColor=vec4(tint,surface.y*a);
}
