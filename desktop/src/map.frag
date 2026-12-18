#version 100
precision highp float;
varying vec3 point;
varying vec3 surface;
varying vec3 tint;
uniform sampler2D Texture;
uniform sampler2D Shadows;
uniform sampler2D Shore;
// NATIVE_SKY
#ifdef NATIVE_SKY
uniform sampler2D Environment;
#endif
uniform float photo;
uniform float grid;
uniform float strongBorders;
uniform vec2 keep;
uniform vec4 beacon;
uniform sampler2D Heat;
uniform float clock;
uniform float fast;
uniform vec3 eye;
uniform sampler2D Grain;
// LIGHTING
// ATMOSPHERE
// RAY_FUNCTIONS
// Height and the two analytic slopes share the same four corner samples.
// This keeps the reflected sky steady as ripples travel across cell edges.
vec3 seaNoise(vec2 p,float frequency,vec2 drift){
 vec2 q=p*frequency+drift*clock;
 vec2 cell=floor(q),t=fract(q),u=t*t*(3.-2.*t);
 float a=rand2(cell),b=rand2(cell+vec2(1.,0.));
 float c=rand2(cell+vec2(0.,1.)),d=rand2(cell+1.);
 float h=mix(mix(a,b,u.x),mix(c,d,u.x),u.y);
 vec2 grad=vec2(mix(b-a,d-c,u.y),mix(c-a,d-b,u.x));
 return vec3(h,grad*(6.*frequency)*t*(1.-t));
}
vec3 swell(vec2 p,vec2 k,float speed){
 float angle=dot(p,k)+clock*speed;
 return vec3(sin(angle),cos(angle)*k);
}
vec3 sea(vec2 p){
 vec3 wave=.5*swell(p,vec2(.084,.063),1.25);
 wave+=.32*swell(p,vec2(-.1178,.1482),1.7);
 wave+=.2*swell(p,vec2(.3168,-.0924),2.35);
 wave+=.95*seaNoise(p,.085,vec2(.16,.1));
 wave+=.5*seaNoise(p,.23,vec2(-.27,.21));
 return wave;
}
uniform sampler2D Detail;
uniform vec2 origin;
vec3 realm(vec2 uv){
 vec2 q=(uv*vec2(14400.,9000.)-origin)/768.;
 if(min(q.x,q.y)>.0 && max(q.x,q.y)<1.) return texture2D(Detail,(floor(q*768.)+.5)/768.).rgb;
 return texture2D(Texture,uv).rgb;
}
float differs(vec3 owner,vec2 uv){return step(.05,length(owner-realm(uv)));}
// The global elevation atlas also works outside the local scene and on WebGL.
// March toward the sun in ten-tile cells, softening the distant penumbra.
float terrainLight(vec2 uv,float height){
 vec2 stepUV=normalize(sun.xz)*10./vec2(14400.,9000.);
 float rise=10.*sun.y/max(length(sun.xz),.01);
 float light=1.;
 for(int i=1;i<=7;i++){
  float d=float(i);
  float h=height+rise*d;
  if(h>45.)break;
  float blocker=(texture2D(Texture,uv+stepUV*d).a-.5)*85.;
  light=min(light,smoothstep(-3.-d,2.+d,h+2.-blocker));
 }
 return .34+.66*light;
}
#ifndef NATIVE_SKY
// WebGL has no local geometry atlas. Trace low grazing rays against the
// existing terrain and woodland textures instead, with no extra samplers.
vec3 reflectedCoast(vec3 p,vec3 ray,vec3 sky){
 if(ray.y<.015 || ray.y>.65)return sky;
 for(int i=0;i<11;i++){
  float k=float(i);
  float t=6.+k*(5.+.76*k);
  vec2 uv=(p.xz+ray.xz*t)/vec2(14400.,9000.);
  float y=max(0.,p.y)+ray.y*t;
  if(y>45.)break;
  vec4 shore=texture2D(Shore,uv);
  if(shore.r<.505)continue;
  float h=(texture2D(Texture,uv).a-.5)*85.;
  float top=h+shore.a*8.;
  if(top>y+1.){
   vec3 meadow=mix(vec3(.32,.44,.22),vec3(.08,.21,.15),shore.a);
   vec3 rock=mix(vec3(.4,.39,.37),vec3(.86,.9,.98),smoothstep(19.,34.,h));
   vec3 land=mix(meadow,rock,smoothstep(9.,20.,h))*(.48+.57*shore.b);
   float weight=(1.-smoothstep(45.,130.,t))*smoothstep(1.,4.,top-y);
   return mix(sky,blueHour(land),weight*(1.-smoothstep(.41,.65,ray.y)));
  }
 }
 return sky;
}
#endif
vec3 waterReflection(vec3 r){
  vec3 sky=mix(vec3(.7,.83,.92),vec3(.26,.5,.75),clamp(r.y*1.6,0.,1.));
  #ifdef NATIVE_SKY
  vec2 panorama=vec2(fract(.5+atan(r.z,r.x)*.15915494+clock*.00018),1.-asin(clamp(r.y,0.,1.))*.63661977);
  sky=mix(sky,texture2D(Environment,panorama).rgb,.83);
  #endif
  float cloudLight=sky.r;
  sky*=mix(vec3(1.),vec3(1.12,.84,.66),golden());
  float horizon=1.-smoothstep(0.,.28,r.y);
  sky=mix(sky,mix(vec3(.62,.76,.85),vec3(1.,.56,.29),golden()),horizon);
  // Only grade the water and solid objects. The reflected sky is already
  // in its final colors, and the moon glint follows the same shadow ray.
  if(twilight>.5)sky=nightSky(r,cloudLight);
  sky=cloudLayer(sky,point,r);
  #ifdef NATIVE_SKY
  return reflectedScene(point,r,sky);
  #else
  return reflectedCoast(point,r,sky);
  #endif
}
// Two repeating advection windows. Reset the displacement while its weight
// is zero, so a bend in the river never rotates distant world coordinates.
vec3 current(vec2 p,vec2 dir){
 float phase=fract(clock*.37);
 vec2 a=p-dir*phase*5.;
 vec2 b=p-dir*fract(phase+.5)*5.;
 vec3 one=texture2D(Grain,fract(a/13.)).rgb;
 vec3 two=texture2D(Grain,fract(b/13.+.37)).rgb;
 return mix(two,one,1.-abs(2.*phase-1.));
}
vec3 beaconGlint(vec3 r){
  // A warm glint crosses the surface as the nearest harbor lens turns.
  if(beacon.y>0. && (twilight>.5 || sun.y<.35)){
   vec3 light=beacon.xyz-point;
   float range=length(light);
   vec2 axis=vec2(sin(beacon.w),cos(beacon.w));
   float facing=dot(axis,-light.xz/max(.1,length(light.xz)));
   float sweep=smoothstep(.82,1.,facing);
   float align=clamp(dot(r,light/max(.1,range)),0.,1.);
   float power=(.13+.87*sweep)*(1.-smoothstep(16.,86.,range));
   return vec3(1.,.64,.24)*power*(1.75*pow(align,82.)+.23*pow(align,9.));
  }
  return vec3(0.);
}
vec3 distantSea(vec2 p,vec3 v,float depth,float dist){
 // Two filtered noise samples replace the full wave field on low-end GPUs.
 // Keep the same light direction, depth palette and angular response.
 vec2 swell=sin(vec2(dot(p,vec2(.084,.063)),dot(p,vec2(-.118,.148)))+clock*vec2(1.25,1.7));
 float detail=1.-smoothstep(260.,1300.,dist);
 vec2 chop=vec2(0.);
 if(detail>.0){
  chop=texture2D(Grain,fract(p*vec2(.031,.092)+clock*vec2(.009,.023))).rg-.5;
  chop+=texture2D(Grain,fract(p.yx*vec2(.12,.045)-clock*vec2(.029,.013))).gr-.5;
  chop*=detail;
 }
 vec2 slope=swell*vec2(.046,.034)+chop*vec2(.21,.28);
 vec3 n=normalize(vec3(slope.x,1.,slope.y));
 vec3 r=reflect(v,n);
 vec3 water=mix(vec3(.12,.62,.56),vec3(.028,.31,.44),smoothstep(0.,22.,depth));
 water=mix(water,vec3(.018,.125,.27),smoothstep(17.,59.,depth));
 water*=.88+.15*(swell.x+swell.y)+.22*chop.x;
 vec3 horizon=mix(vec3(.65,.78,.87),vec3(1.,.59,.32),golden());
 vec3 sky=mix(horizon,vec3(.23,.46,.73),smoothstep(.0,.58,r.y));
 if(twilight>.5)sky=nightSky(r,.48);
 float fres=.085+.84*pow(1.-clamp(dot(-v,n),0.,1.),3.5);
 vec3 color=mix(blueHour(water),sky,fres);
 float spec=clamp(dot(r,sun),0.,1.);
 color+=mix(sunlightColor(),vec3(.62,.78,1.),twilight)*(.76*pow(spec,168.)+.12*pow(spec,22.));
 if(detail>.0)color+=detail*beaconGlint(r);
 if(depth<5.){
  float wash=1.-smoothstep(.0,1.36,depth+.52*swell.x+.54*chop.y);
  float crest=smoothstep(.77,.99,sin(depth*3.+clock*1.9+chop.x*3.));
  float foam=max(wash,crest*(1.-smoothstep(.6,5.,depth))*.68);
  color=mix(color,blueHour(vec3(.88,.96,1.)),foam*(.75+.25*chop.y));
 }
 return color;
}
void main(){
 vec2 uv=point.xz/vec2(14400.,9000.);
 vec4 mask=texture2D(Texture,uv);
 vec4 atlas=texture2D(Shore,uv);
 vec2 coast=atlas.rg*255.-128.;
 float beach=coast.r*.5;
 if(abs(beach)<18.){
  vec2 p=point.xz;
  beach+=(f(p*.098)-.5)*3.6+(f(p*.39)-.5)*1.1+.45*sin(clock*1.35+f(p*.18)*6.);
 }
 float depth=max(0.,mix(-beach*.24,-coast.g*.6,smoothstep(38.,62.,-beach)));
 vec3 color=tint;
 vec3 view=point-eye;
 float dist=length(view);
 // Beyond the mesh patches the atlas still shows relief, borders and rivers.
 if(beach<0.){
  vec2 p=point.xz;
  if(fast>.5 || dist>1800.){
   color=distantSea(p,normalize(view),depth,dist);
  }else{
  // Shift the sample to the view ray's intersection with the long swells.
  // Fade it to zero at the shore and at altitude to keep the coastline fixed.
  vec3 v=normalize(view);
  float swellFade=smoothstep(1.,19.,depth)*(1.-smoothstep(190.,550.,dist));
  if(swellFade>.01){
   float swell=.38*sin(dot(p,vec2(.084,.063))+clock*1.25)
              +.23*sin(dot(p,vec2(-.118,.148))+clock*1.7);
   p-=v.xz*(swell*swellFade/max(.14,-v.y));
  }
  vec3 wave=sea(p);
  float h0=wave.x;
  vec2 chop=texture2D(Grain,fract(p*vec2(.065,.19)+clock*vec2(.013,.034))).rg-.5;
  chop+=texture2D(Grain,fract(p.yx*vec2(.14,.056)-clock*vec2(.021,.026))).gr-.5;
  vec2 slope=-.5833*wave.yz+chop*vec2(.222,.269);
  vec3 n=normalize(vec3(slope.x,1.,slope.y));
  n=normalize(mix(n,vec3(0.,1.,0.),smoothstep(350.,1600.,dist)));
  // Depth tint: turquoise shallows, teal shelf, navy deep water.
  vec3 shallow=vec3(.115,.61,.55),shelf=vec3(.026,.32,.45),deep=vec3(.014,.125,.29);
  vec3 base=mix(shallow,shelf,smoothstep(0.,20.,depth));
  base=mix(base,deep,smoothstep(14.,58.,depth));
  // A soft glow hugs every coastline.
  base+=vec3(.03,.075,.07)*(1.-smoothstep(1.,14.,depth));
  // Light scattered through wave crests.
  base+=vec3(.02,.13,.11)*clamp(h0-1.15,0.,1.)*(1.-smoothstep(30.,60.,depth)*.5);
  // Refract the visible bed in the direction of the wave slope. Warm sand
  // gives way to green-blue as the water absorbs red light first.
  if(depth<14.){
   vec2 bed=p+n.xz*min(depth,5.)*1.7;
   vec3 sand=albedo(scanUV(vec2(3.,1.),bed/46.));
   vec2 flow=bed*.64+chop*.58;
   vec2 c=sin(flow+clock*vec2(.8,-.61))+sin(flow.yx*1.43+clock*vec2(-.52,.7));
   float net=1.-smoothstep(.02,.43,abs(c.x+c.y));
   vec3 transmission=exp(-depth*vec3(.46,.24,.18));
   vec3 bottom=vec3(.86,.88,.66)*(.55+sand)+vec3(.42,.50,.37)*net;
   base=mix(base,bottom,transmission*(1.-smoothstep(7.,14.,depth))*.79);
  }
  // Fresnel blend toward the sky, which brightens toward the horizon.
  vec3 r=reflect(v,n);
  float fres=.085+.89*pow(1.-clamp(dot(-v,n),0.,1.),3.5);
  vec3 sky=waterReflection(r);
  float direct=sunlight(point,sun)*cloudLightAt(point);
  if(depth<18.)direct=min(direct,terrainLight(uv,0.));
  color=mix(blueHour(base*(.62+.38*direct)),sky,fres);
  float spec=clamp(dot(r,sun),0.,1.);
  vec3 beam=direct*mix(sunlightColor(),vec3(.63,.79,1.),twilight);
  color+=beam*(pow(spec,160.+60.*twilight)*(2.2-1.2*twilight)+pow(spec,18.)*.16);
  color+=beaconGlint(r);
  // Glittering highlights on the ripples, fading with distance.
  float glitter=smoothstep(1.62,1.95,f(p*vec2(.14,.56)+clock*.34)+f(p*vec2(.23,.62)-clock*.41));
  color+=beam*glitter*(.09+.85*pow(spec,8.))*(1.-smoothstep(500.,1800.,dist));
  // Sparse whitecaps where the open-sea chop peaks.
  float crestNoise=texture2D(Grain,fract(p*.13+clock*vec2(.041,.019))).g;
  float cap=smoothstep(1.68,2.07,h0+.23*chop.y)*smoothstep(14.,34.,depth);
  cap*=smoothstep(.25,.77,crestNoise+.32*chop.x);
  color=mix(color,blueHour(vec3(.84,.94,.97)),cap*.69*(1.-smoothstep(260.,980.,dist)));
  // Increasing phase moves crests into shallower water. Leave a ragged
  // aerated trail on their seaward side, with a separate wash at the edge.
  if(depth<7.){
   float wob=f(p*.13+clock*.045)*2.6;
   float phase=fract(depth*.38+clock*.29+wob*.14);
   float lace=texture2D(Grain,fract(p*.17+n.xz*.29+clock*vec2(.019,-.027))).g;
   float crest=smoothstep(.14,.31,phase)*(1.-smoothstep(.32,.83,phase));
   float bands=crest*(1.-smoothstep(.5,7.,depth));
   float lap=1.-smoothstep(0.,.85+.42*sin(clock*1.8+wob*2.),depth);
   float foam=smoothstep(.28,.94,max(bands,lap)+.74*(lace-.5));
   color=mix(color,blueHour(vec3(.91,.98,1.)*(.64+.36*direct)),foam*.92);
  }
  if(dist>1150.){
   color=mix(color,distantSea(point.xz,v,depth,dist),smoothstep(1150.,1800.,dist));
  }
  }
  }else{
  vec3 N=normalize(surface);
  float rough=.86;
  float ao=1.;
  if(point.y<0. && beach>6.){
   float h=(mask.a-.5)*85.;
   color=mix(vec3(.4,.63,.3),vec3(.65,.76,.42),f(point.xz*.007));
   color=mix(color,vec3(.57,.55,.5),smoothstep(8.,19.,h));
   color=mix(color,vec3(.94,.97,1.),smoothstep(20.,35.,h));
   color*=.87+.22*f(point.xz*.027);
  }
  // Blend materials continuously across mesh edges. The tiled detail field
  // is sampled in world coordinates, so camera movement never slides it.
  // World-scale rainfall breaks up the repetition of the detail tiles.
  // Blend from dark moorland through grass into sun-baked ochre on flats.
  vec2 climateUV=point.xz*.0018;
  float rain=f(climateUV+vec2(1.7,4.6))*.68+.32*f(climateUV*2.81);
  if(point.y>=0.){
   vec2 p=point.xz;
   vec4 field=texture2D(Grain,fract(p/298.));
   vec4 herb=texture2D(Grain,fract(vec2(p.x*.82+p.y*.57,p.y*.82-p.x*.57)/67.));
   float climate=field.r*.39+herb.r*.14+field.g*.07+.4*(1.-rain);
   vec3 meadow=mix(vec3(.17,.345,.22),vec3(.62,.708,.315),smoothstep(.2,.79,climate));
   meadow=mix(meadow,vec3(.76,.64,.345),smoothstep(.66,.83,field.r*.6+herb.g*.4));
   float slope=1.-normalize(surface).y;
   float cliff=smoothstep(.046,.24,slope+.062*(herb.a-.5));
   float high=point.y+field.g*4.+herb.r*2.;
   vec3 granite=mix(vec3(.27,.265,.235),vec3(.61,.585,.49),herb.g);
   color=mix(meadow,granite,max(cliff,smoothstep(17.,23.,high)));
   color=mix(color,vec3(.84,.86,.87),smoothstep(24.,33.,high)*(1.-cliff*.8));

   color*=.79+.23*herb.g+.19*field.g;
   if(dist<650. && (fast<.5 || dist<155.)){
    vec2 q=p+vec2(field.r,field.g)*2.1;
    float rock=max(cliff,smoothstep(17.,23.,high));
    vec2 slot=vec2(rock>.5?2.:0.,0.);
    vec2 st=scanUV(slot,q/(rock>.5?12.:18.));
    vec3 detail=albedo(st);
    vec3 dry=detail*vec3(1.27,1.48,1.08);
    vec3 meadowScan=mix(detail*vec3(.72,1.27,.75),dry,smoothstep(.37,.75,climate));
    float amount=1.-smoothstep(220.,650.,dist);
    if(fast<.5){
     vec2 broad=scanUV(vec2(1.,0.),p/79.);
     vec3 moss=albedo(broad);
     meadowScan*=.66+.86*moss.g;
     vec3 bump=relief(st);
     N=normalize(N+vec3(bump.x,0.,-bump.y)*amount*.57);
     ao*=.77+.23*bump.z;
    }
    vec3 scan=mix(meadowScan,detail*1.05,rock);
    color=mix(color,scan,amount*.79*(1.-smoothstep(24.,33.,high)));
   }
  }
  if(beach<15.){
   vec4 sand=texture2D(Grain,fract(point.xz*.045));
   vec3 dune=mix(vec3(.39,.34,.245),vec3(.81,.71,.54),smoothstep(.2,3.,beach));
   vec2 st=scanUV(vec2(3.,1.),point.xz/46.);
   dune*=.49+albedo(st)*1.26;
   rough=mix(.23,.85,smoothstep(.1,3.,beach));
   color=mix(dune,color,smoothstep(3.,13.,beach+3.*(sand.r-.5)));
  }

  if(dist>295.){
   float wide=smoothstep(295.,1050.,dist);
   float elevation=max(point.y,(mask.a-.5)*85.);
   vec3 crowns=texture2D(Grain,fract(point.xz/228.)).rgb;
   float openLand=(1.-smoothstep(9.,18.,elevation))*smoothstep(8.,33.,beach);
   float moisture=rain+.21*(crowns.r-.5);
   vec3 moor=mix(vec3(.59,.49,.28),vec3(.34,.49,.24),smoothstep(.2,.53,moisture));
   moor=mix(moor,vec3(.15,.34,.26),smoothstep(.48,.84,moisture));
   color=mix(color,moor*(.77+.42*crowns.g),wide*openLand*.57);
   // Tree crowns catch light on their sunny edges; dark gaps soften into
   // a continuous canopy as the individual tree meshes leave view.
   vec2 lightDir=normalize(sun.xz);
   float canopy=texture2D(Grain,fract(point.xz/111.)).g;
   float neighbor=texture2D(Grain,fract((point.xz+lightDir*2.)/111.)).g;
   float rim=clamp(.48+1.38*(canopy-neighbor),0.,1.);
   float wood=smoothstep(.04,.76,atlas.a+.24*(crowns.g-.5));
   vec3 forest=mix(vec3(.048,.17,.142),vec3(.28,.435,.176),rim);
   forest*=.76+.36*crowns.r+.18*canopy;
   color=mix(color,forest,wide*wood*.92);
   // Exposed rock strata wind around the high slopes below the snowline.
   float stone=smoothstep(9.,19.,elevation)*(1.-smoothstep(26.,40.,elevation));
   float seam=sin(elevation*1.9+crowns.r*6.+crowns.g*1.7);
   color*=1.+wide*(atlas.b-.5)*.86+.095*wide*stone*seam;
  }
  // Rotated crop parcels with worn gaps. Bend the edges with the same
  // world-space moisture map so the fields stay fixed while panning.
  vec2 yard=point.xz-keep;
  float radial=length(yard);
  if(radial>40. && radial<148. && point.y>0. && dist<1750.){
   vec2 warp=texture2D(Grain,fract(point.xz/240.)).rg;
   vec2 q=mat2(.93,.366,-.366,.93)*yard+vec2(9.,6.)*warp;
   vec2 cell=q/vec2(24.,16.);
   vec2 plot=floor(cell);
   float crop=rand2(plot+floor(keep*.1));
   float sow=smoothstep(.16,.34,crop)*smoothstep(40.,57.,radial)*(1.-smoothstep(99.,148.,radial));
   sow*=smoothstep(.91,.987,N.y)*(1.-smoothstep(660.,1750.,dist))*smoothstep(5.,19.,beach);
   vec2 toEdge=(.5-abs(fract(cell)-.5))*vec2(24.,16.);
   float border=min(toEdge.x,toEdge.y);
   float furrow=sin((crop>.62?q.y:q.x)*4.3)*.073*(1.-smoothstep(120.,340.,dist));
   float edgeWear=texture2D(Grain,fract(point.xz/54.)).g;
   border+=.79*(edgeWear-.5);
   vec3 plants=mix(vec3(.31,.47,.148),vec3(.88,.672,.274),smoothstep(.43,.78,crop));
   plants=mix(plants,vec3(.56,.382,.211),smoothstep(.84,.91,crop));
   plants*=.67+warp.g*.38+edgeWear*.26+furrow;
   plants=mix(vec3(.18,.307,.117),plants,smoothstep(.04,.67,border));
   color=mix(color,plants,sow*.79);
  }
  vec2 local=(point.xz-origin)/768.;
  vec3 owner=photo>.5?vec3(0.):realm(uv);
  vec4 sh=texture2D(Shadows,uv);
  // Rivers: G holds channel strength, B and A the downstream direction.
  float wet=smoothstep(.28,.52,sh.g);
  color=mix(color,vec3(.47,.45,.31),smoothstep(.04,.34,sh.g)*(1.-wet)*.6);
  // A fine enamel line and a darker inner ribbon. Four bilinear samples
  // smooth stair-steps while retaining the exact tile under the pointer.
  float edge=0.;
  float inner=0.;
  vec3 trim=owner;
  if(photo<.5 && min(local.x,local.y)>.004 && max(local.x,local.y)<.996 && dist<670.){
   float width=clamp(dist*.0034,.58,1.8)*(1.+strongBorders);
   vec2 h=vec2(width,0.)/768.;
   vec3 a=texture2D(Detail,local+h).rgb;
   vec3 b=texture2D(Detail,local-h).rgb;
   vec3 c=texture2D(Detail,local+h.yx).rgb;
   vec3 d=texture2D(Detail,local-h.yx).rgb;
   vec3 avg=(a+b+c+d)*.25;
   if(length(owner)>.05){
    float delta=length(owner-avg)/max(.15,length(owner));
    inner=smoothstep(.016,.19,delta);
    edge=smoothstep(.125,.39,delta);
    if(strongBorders>.5){
     float contrast=max(length(a-b),length(c-d));
     edge=smoothstep(.065,.16,contrast);
     inner=smoothstep(.015,.065,contrast);
    }
   }else if(length(avg)>.06){
    trim=avg/max(max(avg.r,avg.g),avg.b);
    edge=smoothstep(.12,.41,length(avg));
   }
  }else if(length(owner)>.05){
   vec2 d=clamp(dist/360.,1.,24.)*(1.+strongBorders)/vec2(14400.,9000.);
   edge=min(1.,differs(owner,uv+vec2(d.x,0.))+differs(owner,uv-vec2(d.x,0.))+differs(owner,uv+vec2(0.,d.y))+differs(owner,uv-vec2(0.,d.y)));
  }
  if(length(owner)>.05){
   vec3 dyed=owner*(.43+color.g*.81);
   color=mix(color,dyed,.095+.49*smoothstep(155.,1250.,dist)+.25*inner);
  }
  if(wet>.001){
   vec2 dir=sh.ba*2.-1.;
   dir/=max(length(dir),.12);
   vec3 flow=current(point.xz,dir);
   float deep=smoothstep(.43,.97,sh.g+.09*(flow.r-.5));
   vec3 river=mix(vec3(.17,.51,.46),vec3(.036,.24,.315),deep);
   float clarity=1.-smoothstep(180.,670.,dist);
   float froth=smoothstep(.61,.87,flow.g+.17*flow.r);
   float bank=1.-smoothstep(.39,.64,sh.g);
   river+=vec3(.22,.29,.26)*froth*(.3+bank)*clarity;
   river=mix(river,owner,.16*step(.05,length(owner)));
   color=mix(color,river,wet*.97);
   vec2 slope=(flow.rg-.5)*(.36+.19*bank)*clarity;
   N=normalize(mix(N,vec3(slope.x,1.,slope.y),wet));
   rough=mix(rough,.31,wet);
  }
  // Evaluate worn lanes continuously, independently of the tactical tile grid.
  if(radial<45.){
   vec4 dust=texture2D(Grain,fract(point.xz*.072));
   float lane=min(abs(radial-14.),abs(radial-25.));
   if(radial>14.) lane=min(lane,min(abs(yard.x+.56*yard.y),abs(yard.x-.56*yard.y))+.4);
   if(yard.y>9.) lane=min(lane,abs(yard.x-sin((yard.y-10.)*.35)));
   float wear=1.-smoothstep(.6,2.8,lane+dust.r+1.1*dust.g-.86);
   wear*=1.-smoothstep(32.,42.,radial);
   vec3 earth=vec3(.54,.41,.26)*(.74+.34*dust.g+.2*dust.b);
   vec2 st=scanUV(vec2(3.,0.),point.xz/5.5);
   earth=mix(earth,albedo(st),.86);
   vec3 bump=relief(st);
   N=normalize(N+vec3(bump.x,0.,-bump.y)*wear*.7);
   color=mix(color,earth,.89*wear);
  }
  float road=texture2D(Detail,local).a;
  if(road>.1 && min(local.x,local.y)>0. && max(local.x,local.y)<1.){
   vec3 stone=mix(vec3(.34,.24,.16),vec3(.86,.69,.43),smoothstep(.4,.9,road));
   color=mix(color,stone*(.47+albedo(scanUV(vec2(3.,0.),point.xz/5.5))),.94);
  }
  ao*=1.-sh.r*.42;
  vec3 v=normalize(-view);
  if(fast>.5) color*=ao*(vec3(.57,.64,.67)+vec3(.72,.65,.48)*max(dot(N,sun),0.));
  else {
   float direct=min(sunlight(point,sun),terrainLight(uv,max(point.y,(mask.a-.5)*85.)))*cloudLightAt(point);
   color=shadeSurface(color,N,v,rough,direct,ao*indirect(point,N)*(.7+.3*direct));
  }
  // Preserve territorial boundaries in dark light without tinting the UI.
  color=blueHour(color);
  if(wet>.01 && fast<.5 && dist<720.){
   vec3 reflection=waterReflection(reflect(-v,N));
   float fres=.12+.74*pow(1.-clamp(dot(v,N),0.,1.),3.);
   color=mix(color,reflection,wet*fres*(1.-smoothstep(490.,720.,dist)));
  }
  color=mix(color,trim*.74+vec3(.01,.02,.04),inner*.89);
  if(strongBorders>.5){
   color=mix(color,vec3(.026,.045,.07),max(inner,edge));
   color=mix(color,vec3(1.),smoothstep(.25,.8,edge));
  }else color=mix(color,mix(trim,vec3(1.,.97,.78),.56),edge);
  float heat=texture2D(Heat,uv).r;
  if(heat>.01 && photo<.5){
   float flicker=.75+.25*sin(clock*11.+f(point.xz*.6)*9.);
   color=mix(color,vec3(1.,.62,.25),heat*.55*flicker);
   color+=vec3(.55,.18,.03)*heat*heat*flicker;
  }
 }
 // Warm highlights and cool shadows at campaign scale.
 float art=smoothstep(85.,195.,dist)*(1.-twilight);
 float lum=dot(color,vec3(.26,.62,.12));
 color=mix(color,vec3(lum)+(color-vec3(lum))*1.15+vec3(.034,.023,.004),art);
 color=fast>.5 && view.y<-.37*dist ? mix(color,blueHour(vec3(.61,.72,.81)),smoothstep(400.,6900.,dist)*.5) : haze(color,normalize(view),dist);
 if(grid>.5 && dist<1750.){
  // Nearest of two offset triangular lattices gives a regular hex cell.
  vec2 pitch=vec2(1.,1.7320508);
  vec2 a=mod(point.xz/24.+pitch*.5,pitch)-pitch*.5;
  vec2 b=mod(point.xz/24.,pitch)-pitch*.5;
  vec2 q=abs(dot(a,a)<dot(b,b)?a:b);
  float gap=(.5-max(q.x,dot(q,vec2(.5,.8660254))))*24.;
  float width=clamp(dist*.00075,.055,.8);
  float fade=1.-smoothstep(790.,1750.,dist);
  color=mix(color,vec3(.09,.13,.13),.42*fade*(1.-smoothstep(width,width*2.,gap)));
  color=mix(color,vec3(.99,.89,.61),.62*fade*(1.-smoothstep(0.,width,gap)));
 }
 gl_FragColor=vec4(color,1.);
}
