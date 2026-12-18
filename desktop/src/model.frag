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
uniform float clock;
// LIGHTING
// ATMOSPHERE
// RAY_FUNCTIONS
void main(){
 vec3 v=normalize(eye-point);
 vec3 n=normalize(surface);
 vec3 base=tint;
 float night=max(twilight,1.-smoothstep(.08,.32,sun.y));
 vec3 emission=vec3(0.);
 if(kind< -3.5){
  // Thin linen transmits warm light through both faces. Roll the strips
  // between stitched seams to break up the flat triangular highlights.
  float detail=1.-smoothstep(64.,155.,distance(point,eye));
  float panel=fract(uv.x*1.32+.025*sin(uv.y*2.3+clock*1.7));
  float stitch=1.-smoothstep(.01,.05,min(panel,1.-panel));
  float fold=cos(6.28318*panel);
  float diffuse=abs(dot(n,sun));
  float through=pow(max(0.,dot(-v,sun)),3.);
  vec3 fabric=base*(vec3(.61,.66,.73)+sunlightColor()*(.35*diffuse+.31*through));
  fabric*=1.-detail*(.13*stitch+.036*fold);
  gl_FragColor=vec4(haze(blueHour(fabric),-v,distance(point,eye)),1.);
  return;
 }else if(kind< -2.5){
  // Intersecting bow waves, with broken foam streaming aft between them.
  float x=abs(uv.x),y=uv.y;
  float trail=1.-smoothstep(12.,36.,y);
  float phase=y-clock*6.;
  float curl=sin(phase*1.7+uv.x*.8)+.5*sin(phase*3.2-uv.x*2.);
  float crest=abs(x-.36*y-.24*curl);
  float froth=1.-smoothstep(.08,.95,crest);
  froth+=.68*smoothstep(10.,16.,y)*(1.-smoothstep(0.,5.,x))*smoothstep(-.6,.9,curl);
  float bubbles=fract(sin(dot(floor(vec2(uv.x,phase)*5.),vec2(12.9898,78.233)))*43758.5453);
  if(froth*trail<.17+.68*bubbles) discard;
  vec3 foam=mix(vec3(.27,.68,.72),vec3(.94,1.,1.),froth*trail);
  gl_FragColor=vec4(haze(blueHour(foam),-v,distance(point,eye)),1.);
  return;
 }else if(kind< -1.5){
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
 float light=cloudLightAt(point);
 if(dist<560. && kind<3.5 && dot(n,sun)>.0) light*=sunlight(point+n*.48,sun);
 vec3 ambient=vec3(ao);
 if(dist<560. && kind<3.5)ambient*=indirect(point+n*.48,n);
 vec3 color=shadeSurface(base,n,v,rough,light,ambient);
 color+=transmission*vec3(1.,.83,.28)*max(dot(-v,sun),.0);
 color=blueHour(color)+emission;
 gl_FragColor=vec4(haze(color,-v,dist),1.);
}
