#version 100
attribute vec3 position;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 surface;
uniform mat4 Model;
uniform mat4 Projection;
varying vec3 point;
varying vec3 tint;
void main(){
 surface=normal.xyz;
 point=position;
 tint=color0.rgb/255.0;
 gl_Position=Projection*Model*vec4(position,1.);
}
