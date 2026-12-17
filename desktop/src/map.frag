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
uniform sampler2D Heat;
uniform float clock;
uniform float fast;
uniform vec3 eye;
uniform sampler2D Grain;
// LIGHTING
// RAY_FUNCTIONS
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
 if(min(q.x,q.y)>.0 && max(q.x,q.y)<1.) return texture2D(Detail,(floor(q*768.)+.5)/768.).rgb;
 return texture2D(Texture,uv).rgb;
}
float differs(vec3 owner,vec2 uv){return step(.05,length(owner-realm(uv)));}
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
   // Distant water needs moving highlights, not three full wave-height samples.
   float wave=sin(dot(p,vec2(.07,.04))+clock*1.3)+sin(dot(p,vec2(-.05,.08))+clock);
   color=mix(vec3(.11,.79,.72),vec3(.03,.24,.45),smoothstep(0.,42.,depth));
  color=mix(color,vec3(.035,.128,.297),smoothstep(37.,68.,depth));
  color+=.029*(1.-smoothstep(.03,.14,abs(fract(depth*.21)-.5)))*(1.-smoothstep(3.,29.,depth));
   color+=vec3(.03,.05,.07)*(1.+wave*.45);
   color+=vec3(.55,.67,.7)*(1.-smoothstep(.5,4.,depth+wave));
  }else{
  // Layered swell and chop; normals come from finite differences of this height field.
  float e=.45;
  float h0=sea(p),hx=sea(p+vec2(e,0.)),hz=sea(p+vec2(0.,e));
  vec2 chop=texture2D(Grain,fract(p*vec2(.065,.19)+clock*vec2(.013,.034))).rg-.5;
  chop+=texture2D(Grain,fract(p.yx*vec2(.14,.056)-clock*vec2(.021,.026))).gr-.5;
  vec3 n=normalize(vec3((h0-hx)*1.4+chop.x*.24,e*2.4,(h0-hz)*1.4+chop.y*.29));
  n=normalize(mix(n,vec3(0.,1.,0.),smoothstep(350.,1600.,dist)));
  vec3 v=normalize(view);
  // Depth tint: turquoise shallows, teal shelf, navy deep water.
  vec3 shallow=vec3(.115,.61,.55),shelf=vec3(.026,.32,.45),deep=vec3(.014,.125,.29);
  vec3 base=mix(shallow,shelf,smoothstep(0.,20.,depth));
  base=mix(base,deep,smoothstep(14.,58.,depth));
  // A soft glow hugs every coastline.
  base+=vec3(.03,.075,.07)*(1.-smoothstep(1.,14.,depth));
  // Light scattered through wave crests.
  base+=vec3(.02,.13,.11)*clamp(h0-1.15,0.,1.)*(1.-smoothstep(30.,60.,depth)*.5);
  // Sunlit caustics on the sandy bottom of the shallows.
  float c1=f(p*.55+vec2(clock*.21,clock*.13)),c2=f(p*.71-vec2(clock*.17,-clock*.19));
  float caustic=pow(1.-abs(c1-c2),9.);
  base+=vec3(.5,.62,.5)*caustic*(1.-smoothstep(1.5,11.,depth))*.32;
  // Fresnel blend toward the sky, which brightens toward the horizon.
  vec3 r=reflect(v,n);
  vec3 sky=mix(vec3(.7,.83,.92),vec3(.26,.5,.75),clamp(r.y*1.6,0.,1.));
  #ifdef NATIVE_SKY
  vec2 panorama=vec2(fract(.5+atan(r.z,r.x)*.15915494),1.-asin(clamp(r.y,0.,1.))*.63661977);
  sky=mix(sky,texture2D(Environment,panorama).rgb,.83);
  #endif
  sky*=mix(vec3(1.),vec3(1.12,.84,.66),golden());
  float fres=.07+.86*pow(1.-clamp(dot(-v,n),0.,1.),3.);
  sky=reflectedScene(point,r,sky);
  float direct=sunlight(point,sun);
  color=mix(base*(.62+.38*direct),sky,fres);
  // Sun: a tight sparkle plus a soft sheen.

  float spec=max(dot(r,sun),0.);
  color+=direct*sunlightColor()*(pow(spec,160.)*2.2+pow(spec,18.)*.16);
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
  color=blueHour(color);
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
  if(point.y>=0.){
   vec2 p=point.xz;
   vec4 field=texture2D(Grain,fract(p/298.));
   vec4 herb=texture2D(Grain,fract(vec2(p.x*.82+p.y*.57,p.y*.82-p.x*.57)/67.));
   float climate=field.r*.64+herb.r*.24+field.g*.12;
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

  // Painted canopy stipple takes over from individual tree crowns at distance.
  if(dist>295.){
   float wide=smoothstep(295.,1050.,dist);
   vec3 crowns=texture2D(Grain,fract(point.xz/228.)).rgb;
   float wood=atlas.a*smoothstep(.13,.68,crowns.g+crowns.b*.19);
   vec3 forest=mix(vec3(.056,.218,.177),vec3(.236,.467,.157),crowns.g);
   color=mix(color,forest,wide*wood*.94);
   color*=1.+wide*(atlas.b-.5)*.86;
  }
  // Rotated crop parcels with worn gaps. Bend the edges with the same
  // world-space moisture map so the fields stay fixed while panning.
  vec2 yard=point.xz-keep;
  float radial=length(yard);
  if(radial>40. && radial<148. && point.y>0. && dist<890.){
   vec2 warp=texture2D(Grain,fract(point.xz/240.)).rg;
   vec2 q=mat2(.93,.366,-.366,.93)*yard+vec2(9.,6.)*warp;
   vec2 cell=q/vec2(24.,16.);
   vec2 plot=floor(cell);
   float crop=rand2(plot+floor(keep*.1));
   float sow=smoothstep(.16,.34,crop)*smoothstep(40.,57.,radial)*(1.-smoothstep(99.,148.,radial));
   sow*=smoothstep(.91,.987,N.y)*(1.-smoothstep(410.,890.,dist))*smoothstep(5.,19.,beach);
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
  if(fast>.5) color*=vec3(.57,.64,.67)+vec3(.72,.65,.48)*max(dot(N,sun),0.);
  else {
   float direct=sunlight(point,sun);
   color=shadeSurface(color,N,v,rough,direct,ao*contact(point)*(.67+.33*direct));
  }
  // Preserve territorial boundaries in dark light without tinting the UI.
  color=blueHour(color);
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
 if(fast<.5){
 float cloud=f(point.xz*.002+vec2(clock*.013,0.))+.3*f(point.xz*.004);
 color*=1.-.17*smoothstep(.73,1.14,cloud);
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
