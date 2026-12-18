#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying vec2 uv;
varying float kind;
uniform float clock;
uniform vec3 grassFocus;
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
  float gust=sin(clock*.83-position.x*.053-position.z*.027);
  float flutter=sin(clock*4.6+position.z*1.3+position.x*.74);
  float bend=uv.y*uv.y*(.19*sway+.27*gust+.065*flutter);
  if(kind>4.5){
   // UV.x stores blade height, so short grass doesn't bend like a treetop.
   bend*=uv.x*.77;
   if(kind>5.5){
    // Sink the edge of the cached meadow before the next grid snap.
    float edge=smoothstep(39.,58.,length(position.xz-grassFocus.xz));
    float fade=max(edge,smoothstep(106.,154.,grassFocus.y));
    point.y-=fade*(uv.x+.16);
    bend*=1.-fade;
   }
  }
  point.xz+=vec2(1.,.46)*bend;
 }
 tint=color0.rgb/255.0;
 gl_Position=Projection*Model*vec4(point,1.);
}
