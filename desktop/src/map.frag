#version 100
precision highp float;
varying vec3 point;
varying vec3 surface;
varying vec3 tint;
uniform sampler2D Texture;
uniform sampler2D Shadows;
uniform sampler2D Heat;
uniform float clock;
uniform float fast;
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
float rand2(vec2 v){vec3 q=fract(vec3(v.xyx)*vec3(.1031,.1030,.0973));q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float f(vec2 v){
 vec2 a=floor(v),b=fract(v);b=b*b*(3.-2.*b);
 return mix(mix(rand2(a),rand2(a+vec2(1,0)),b.x),mix(rand2(a+vec2(0,1)),rand2(a+1.),b.x),b.y);
}
float sea(vec2 p){
 float h=.5*sin(dot(p,vec2(.8,.6))*.105+clock*1.25);
 h+=.32*sin(dot(p,vec2(-.62,.78))*.19+clock*1.7);
 h+=.2*sin(dot(p,vec2(.96,-.28))*.33+clock*2.35);
 h+=.95*f(p*.085+vec2(clock*.16,clock*.1));
 h+=.5*f(p*.23-vec2(clock*.27,-clock*.21));
 return h;
}
uniform sampler2D Detail;
uniform vec2 origin;
vec3 realm(vec2 uv){
 vec2 q=(uv*vec2(14400.,9000.)-origin)/768.;
 if(min(q.x,q.y)>.0 && max(q.x,q.y)<1.) return texture2D(Detail,q).rgb;
 return texture2D(Texture,uv).rgb;
}
float differs(vec3 owner,vec2 uv){return step(.05,length(owner-realm(uv)));}
void main(){
 vec2 uv=point.xz/vec2(14400.,9000.);
 vec4 mask=texture2D(Texture,uv);
 float depth=max(0.,(0.502-mask.a)*128.);
 vec3 color=tint;
 vec3 view=point-eye;
 float dist=length(view);
 // Beyond the mesh patches the atlas still shows relief, borders and rivers.
 if(point.y<0. && mask.a<.5){
  vec2 p=point.xz;
  if(fast>.5 || dist>1800.){
   // Distant water needs moving highlights, not three full wave-height samples.
   float wave=sin(dot(p,vec2(.07,.04))+clock*1.3)+sin(dot(p,vec2(-.05,.08))+clock);
   color=mix(vec3(.13,.74,.7),vec3(.016,.15,.31),smoothstep(0.,45.,depth));
   color+=vec3(.03,.05,.07)*(1.+wave*.45);
   color+=vec3(.55,.67,.7)*(1.-smoothstep(.5,4.,depth+wave));
  }else{
  // Layered swell and chop; normals come from finite differences of this height field.
  float e=.45;
  float h0=sea(p),hx=sea(p+vec2(e,0.)),hz=sea(p+vec2(0.,e));
  vec3 n=normalize(vec3((h0-hx)*5.5,e*2.4,(h0-hz)*5.5));
  n=normalize(mix(n,vec3(0.,1.,0.),smoothstep(350.,1600.,dist)));
  vec3 v=normalize(view);
  // Depth tint: turquoise shallows, teal shelf, navy deep water.
  vec3 shallow=vec3(.13,.74,.7),shelf=vec3(.04,.44,.58),deep=vec3(.016,.15,.31);
  vec3 base=mix(shallow,shelf,smoothstep(0.,20.,depth));
  base=mix(base,deep,smoothstep(14.,58.,depth));
  // A soft glow hugs every coastline.
  base+=vec3(.06,.2,.17)*(1.-smoothstep(1.,14.,depth));
  // Light scattered through wave crests.
  base+=vec3(.02,.13,.11)*clamp(h0-1.15,0.,1.)*(1.-smoothstep(30.,60.,depth)*.5);
  // Sunlit caustics on the sandy bottom of the shallows.
  float c1=f(p*.55+vec2(clock*.21,clock*.13)),c2=f(p*.71-vec2(clock*.17,-clock*.19));
  float caustic=pow(1.-abs(c1-c2),9.);
  base+=vec3(.5,.62,.5)*caustic*(1.-smoothstep(1.5,11.,depth))*.32;
  // Fresnel blend toward the sky, which brightens toward the horizon.
  vec3 r=reflect(v,n);
  vec3 sky=mix(vec3(.7,.83,.92),vec3(.26,.5,.75),clamp(r.y*1.6,0.,1.));
  float fres=.08+.7*pow(1.-max(dot(-v,n),0.),3.);
  color=mix(base,sky,fres);
  // Sun: a tight sparkle plus a soft sheen.
  vec3 sun=sunDir(clock);
  float spec=max(dot(r,sun),0.);
  color+=vec3(1.,.94,.78)*(pow(spec,160.)*2.2+pow(spec,18.)*.16);
  // Glittering highlights on the ripples, fading with distance.
  float glitter=smoothstep(1.62,1.95,f(p*vec2(.14,.56)+clock*.34)+f(p*vec2(.23,.62)-clock*.41));
  color+=vec3(.8,.94,1.)*glitter*.4*(1.-smoothstep(500.,1800.,dist));
  // Sparse whitecaps where the open-sea chop peaks.
  float cap=smoothstep(1.95,2.3,h0+.45*f(p*.8+clock*.6))*smoothstep(14.,34.,depth);
  color=mix(color,vec3(.9,.95,.98),cap*.55*(1.-smoothstep(600.,1500.,dist)));
  // Breakers roll toward the shore and lap at the waterline.
  float wob=f(p*.17+clock*.05)*4.;
  float bands=smoothstep(.72,.97,sin(depth*1.35-clock*2.1+wob))*(1.-smoothstep(.6,6.5,depth));
  float lap=1.-smoothstep(0.,1.1+.7*sin(clock*1.25+wob*1.6),depth);
  float foam=max(bands*.8,lap)*(.55+.45*f(p*1.4+vec2(clock*.45,0.)));
  color=mix(color,vec3(.93,.97,1.),clamp(foam,0.,1.)*.9);
  }
  }else{
  if(point.y<0.){
   float h=(mask.a-.5)*85.;
   color=mix(vec3(.4,.63,.3),vec3(.65,.76,.42),f(point.xz*.007));
   color=mix(color,vec3(.57,.55,.5),smoothstep(8.,19.,h));
   color=mix(color,vec3(.94,.97,1.),smoothstep(20.,35.,h));
   color*=.87+.22*f(point.xz*.027);
  }
  color=illuminate(color,sunDir(clock));
  vec3 owner=realm(uv);
  vec4 sh=texture2D(Shadows,uv);
  // Rivers: G holds channel strength, B and A the downstream direction.
  float wet=smoothstep(.28,.52,sh.g);
  color=mix(color,vec3(.47,.45,.31),smoothstep(.04,.34,sh.g)*(1.-wet)*.6);
  float edge=0.;
  if(length(owner)>.05){
   vec2 d=clamp(dist/450.,1.,10.)/vec2(14400.,9000.);
   edge=differs(owner,uv+vec2(d.x,0.))+differs(owner,uv-vec2(d.x,0.))+differs(owner,uv+vec2(0.,d.y))+differs(owner,uv-vec2(0.,d.y));
   // Fill is stronger near the frontier and calmer in the interior.
   float near=0.;
   if(fast<.5) for(int k=1;k<=3;k++){
    float s=float(k)*2.5;
    near+=differs(owner,uv+vec2(d.x,d.y)*s)+differs(owner,uv+vec2(-d.x,d.y)*s)+differs(owner,uv+vec2(d.x,-d.y)*s)+differs(owner,uv-vec2(d.x,d.y)*s);
   }
   near=min(near/5.,1.);
   vec3 dyed=owner*(.38+color.g*.75);
   color=mix(color,dyed,.38+.3*near);
   color+=owner*.05*(.5+.5*sin(clock*.9+(point.x+point.z)*.04));
  }
  if(wet>.001){
   vec2 dir=sh.ba*2.-1.;
   dir/=max(length(dir),.05);
   vec2 p=point.xz;
   float along=dot(p,dir),across=dot(p,vec2(-dir.y,dir.x));
   vec3 river=mix(vec3(.2,.66,.64),vec3(.06,.38,.52),smoothstep(.62,1.,sh.g));
   // Current streaks drift downstream; ripples catch the sun.
   float streak=f(vec2(along*.16-clock*1.5,across*.8));
   float ripple=f(vec2(along*.55-clock*2.6,across*1.7))+f(vec2(along*.9-clock*3.1,across*2.3+7.));
   river+=vec3(.16,.24,.22)*smoothstep(.55,.92,streak);
   river+=vec3(.9,.95,.85)*smoothstep(1.45,1.8,ripple)*.5*(1.-smoothstep(400.,1500.,dist));
   river=mix(river,vec3(.9,.95,.94),smoothstep(.36,.45,sh.g)*(1.-smoothstep(.45,.6,sh.g))*.55);
   river=mix(river,owner,.16*step(.05,length(owner)));
   color=mix(color,river,wet*.94);
  }
  if(edge>.5){
   float pulse=.8+.2*sin(clock*3.2-(point.x-point.z)*.08);
   color=mix(color,owner*1.25+.22,.92*pulse);
  }
  vec2 local=(point.xz-origin)/768.;
  float road=texture2D(Detail,local).a;
  if(road>.1 && min(local.x,local.y)>0. && max(local.x,local.y)<1.){
   vec3 stone=mix(vec3(.34,.24,.16),vec3(.86,.69,.43),smoothstep(.4,.9,road));
   color=mix(color,illuminate(stone,sunDir(clock)),.94);
  }
  color*=1.-sh.r*.59;
  if(fast<.5) color*=.965+.07*f(point.xz*1.9);
  float heat=texture2D(Heat,uv).r;
  if(heat>.01){
   float flicker=.75+.25*sin(clock*11.+f(point.xz*.6)*9.);
   color=mix(color,vec3(1.,.62,.25),heat*.55*flicker);
   color+=vec3(.55,.18,.03)*heat*heat*flicker;
  }
 }
 if(fast<.5){
 float cloud=f(point.xz*.002+vec2(clock*.013,0.))+.3*f(point.xz*.004);
 color*=1.-.17*smoothstep(.73,1.14,cloud);
 }
 // Aerial perspective: distant land turns blue-grey, then fades into the horizon.
 vec3 haze=vec3(.56,.72,.84);
 color=mix(color,haze,smoothstep(900.,10500.,dist)*.42);
 color=mix(color,vec3(.62,.77,.88),smoothstep(14000.,38000.,dist)*.36);
 // Mild filmic curve for richer contrast.
 color=color*(1.+color*.12)/(1.+color*.12*color);
 gl_FragColor=vec4(color,1.);
}
