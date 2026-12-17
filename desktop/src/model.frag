#version 100
precision highp float;
varying vec3 point;
varying vec3 surface;
varying vec3 tint;
varying vec2 uv;
varying float kind;
uniform vec3 eye;
uniform sampler2D Pine;
uniform sampler2D Oak;
uniform float fast;
// LIGHTING
// RAY_FUNCTIONS
void main(){
 vec3 v=normalize(eye-point);
 vec3 n=normalize(surface);
 vec3 base=tint;
 float night=max(twilight,1.-smoothstep(.08,.32,sun.y));
 vec3 emission=vec3(0.);
 if(kind< -1.5){
  vec2 d=abs(uv-vec2(.29,.5));
  float diamond=d.x/.15+d.y/.345;
  float gold=max(1.-smoothstep(.95,1.04,diamond),1.-smoothstep(.042,.057,min(uv.y,1.-uv.y)));
  base=mix(base,vec3(1.,.83,.46),gold);
  base*=.85+.15*abs(dot(n,sun));
 }else if(kind< -.5){
  emission=vec3(1.,.57,.155)*night;
 }
 float dist=distance(point,eye);
 float rough=.77;
 float ao=1.;
 float transmission=0.;
 if(kind>3.5 && kind<4.5){
  vec4 needles=kind>4.2?texture2D(Oak,uv):texture2D(Pine,uv);
  if(needles.a<.38)discard;
  base*=needles.rgb*(.57+.83*uv.y);
  n=normalize(vec3((uv.x-.5)*1.4,.85,.24));
  transmission=.11*uv.y;
 }else if(kind>4.5){
  ao=.34+.66*uv.y;
  transmission=.14*uv.y;
  n=normalize(vec3(n.x,.75,n.z));
 }else if(kind>.5){
  bool roof=kind>1.5;
  float detail=1.-smoothstep(95.,310.,dist);
  vec2 st=vec2(uv.x,-uv.y)/(roof?8.:10.);
  vec2 coord=scanUV(vec2(roof?1.:0.,1.),st);
  vec3 scan=albedo(coord);
  if(fast<.5 && dist>29.){
   vec2 o=vec2(.00051,.00031);
   scan=(scan+albedo(coord+o)+albedo(coord-o)+albedo(coord+vec2(-o.y,o.x)))*.25;
  }
  vec3 stone=scan*vec3(1.78,1.79,1.87);
  vec3 tile=scan*vec3(.57,.65,.8)*(.65+tint*1.15);
  base=mix(roof?tint:tint*.85,roof?tile:stone,detail);
  vec3 tangent=normalize(vec3(-n.z,0.,n.x));
  vec3 bump=relief(coord);
  n=normalize(n+detail*.4*(bump.x*tangent+bump.y*cross(tangent,n)));
  rough=roof?.45:.82;
  ao=.68+.32*smoothstep(.0,1.3,uv.y);
 }else if(kind>-.5 && dist<185.){
  // Project the rough timber of carts, masts, doors and railings along the grain.
  bool timber=tint.r>tint.g*1.16 && tint.b<tint.g*.9 && tint.r<.8;
  vec2 q=abs(n.y)>.65?point.xz:vec2(abs(n.x)>.65?point.z:point.x,-point.y);
  vec2 coord=scanUV(timber?vec2(2.,1.):vec2(2.,0.),q/4.);
  vec3 detail=albedo(coord);
  base*=mix(vec3(1.),detail*2.27,timber?.74:.23);
  rough=timber?.72:.58;
 }
 if(fast>.5){
  vec3 lit=base*(vec3(.55,.61,.69)+vec3(.82,.72,.53)*max(dot(n,sun),0.))*ao;
  gl_FragColor=vec4(haze(blueHour(lit)+emission,-v,dist),1.);
  return;
 }
 if(kind>1.5 && kind<3.5) base*=vec3(.97,1.16,1.36);
 float light=1.;
 if(dist<560. && kind<3.5 && dot(n,sun)>.0) light=sunlight(point+n*.48,sun);
 vec3 color=shadeSurface(base,n,v,rough,light,ao);
 color+=transmission*vec3(1.,.83,.28)*max(dot(-v,sun),.0);
 color=blueHour(color)+emission;
 gl_FragColor=vec4(haze(color,-v,dist),1.);
}
