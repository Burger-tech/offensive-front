#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying vec2 uv;
varying float kind;
uniform float clock;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 surface;
uniform mat4 Model;
uniform mat4 Projection;
varying vec3 point;
varying vec3 tint;
void main(){
 uv=texcoord;
 kind=normal.w;
 surface=normal.xyz;
 point=position;
 if(kind>3.5){
  float sway=sin(clock*1.42+position.x*.21+position.z*.15);
  point.xz+=vec2(.18,.09)*uv.y*uv.y*sway;
 }
 tint=color0.rgb/255.0;
 gl_Position=Projection*Model*vec4(point,1.);
}
