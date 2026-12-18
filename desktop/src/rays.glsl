// RGB = top surface albedo; alpha = elevation / 63.75. The atlas only
// covers nearby terrain and visible objects. Fade back to sky before crossing its edge.
uniform vec2 rayOrigin;
uniform sampler2D Scene;
uniform sampler2D Horizon;
float coverage(vec2 uv){
 vec2 d=abs(uv-.5);
 return 1.-smoothstep(.34,.48,max(d.x,d.y));
}
float horizonVisibility(vec2 blocker,float height){
 float width=.24+blocker.g*3.8;
 return smoothstep(-width,width,height+.36-blocker.r*63.75);
}
// Four fixed diffuse rays, avoiding frame-to-frame noise without a history buffer.
// A nearby hit replaces part of the ambient sky with light from the facing wall.
vec3 indirect(vec3 p,vec3 n){
 vec2 uv=(p.xz-rayOrigin)/384.;
 float fade=coverage(uv);
 if(fade<=0.)return vec3(1.);
 vec3 change=vec3(0.);
 vec2 dir=vec2(.8944,.4472);
 for(int i=0;i<4;i++){
  float weight=max(dot(n,vec3(dir.x,.55,dir.y)),0.);
  for(int j=0;j<4;j++){
   float d=.85+float(j)*(.78+.58*float(j));
   vec2 q=uv+dir*d/384.;
   vec4 hit=texture2D(Scene,q);
   float block=smoothstep(.12,.52+d*.18,hit.a*63.75-p.y-d*.42);
   float fraction=weight*block;
   // One diffuse bounce, attenuated by distance and the incident sun angle.
   float facing=max(dot(-dir,sun.xz),0.);
   if(fraction>.001){
    // Test the bounce point against the same sunlight horizon as the
    // primary surface. A wall in shadow only returns diffuse skylight.
    float direct=horizonVisibility(texture2D(Horizon,q).rg,hit.a*63.75);
    vec3 bounce=hit.rgb*hit.rgb*(.35+1.65*facing*sunlightColor()*direct);
    change+=fraction*(bounce-1.)/(1.+.24*d);
   }
   weight-=fraction;
   if(weight<.01)break;
  }
  dir=vec2(-dir.y,dir.x);
 }
 return clamp(1.+fade*.46*change,vec3(.32),vec3(1.35));
}
float sunlight(vec3 p, vec3 sun){
 vec2 uv=(p.xz-rayOrigin)/384.;
 float fade=coverage(uv);
 if(fade<=0.)return 1.;
 vec2 dir=sun.xz/max(sun.y,.15);
 // Trace the first few tiles at contact resolution. Beyond that point the
 // swept height field covers the entire ray without skipping thin casters.
 float stepHeight=.52/max(length(dir),.5);
 float visibility=1.;
 for(int i=0;i<9;i++){
  float h=(float(i)+.8)*stepHeight;
  float clearance=p.y+h+.27-texture2D(Scene,uv+dir*h/384.).a*63.75;
  visibility=min(visibility,smoothstep(-.13,.13+.055*h,clearance));
  if(visibility<.01)break;
 }
 if(visibility>.01){
  float h=9.*stepHeight;
  vec2 q=uv+dir*h/384.;
  vec2 blocker=texture2D(Horizon,q).rg;
  // Filter across the projected rays, not along them. Long shadows have
  // wider penumbrae while the bases of masts and walls stay sharp.
  vec2 across=normalize(vec2(-dir.y,dir.x))/384.;
  vec2 offset=across*(.53+min(1.3,blocker.g*5.));
  float lit=.4*horizonVisibility(blocker,p.y+h);
  lit+=.2*horizonVisibility(texture2D(Horizon,q+offset*.5).rg,p.y+h);
  lit+=.2*horizonVisibility(texture2D(Horizon,q-offset*.5).rg,p.y+h);
  lit+=.1*horizonVisibility(texture2D(Horizon,q+offset).rg,p.y+h);
  lit+=.1*horizonVisibility(texture2D(Horizon,q-offset).rg,p.y+h);
  visibility=min(visibility,lit);
 }
 return mix(1.,.06+.94*visibility,fade);
}
vec3 reflectedScene(vec3 p,vec3 ray,vec3 sky){
 vec2 uv=(p.xz-rayOrigin)/384.;
 float fade=coverage(uv);
 if(fade<=0. || ray.y<.015)return sky;
 for(int i=0;i<28;i++){
  float k=float(i);
  float t=.75+k*(.7+.086*k);
  if(t>82. || p.y+.18+t*ray.y>=63.75)break;
  vec2 sampleUV=uv+t*ray.xz/384.;
  if(coverage(sampleUV)<=0.)break;
  vec4 hit=texture2D(Scene,sampleUV);
  if(hit.a*63.75>p.y+t*ray.y+.18){
   // Refine the first crossing so distant silhouettes don't stair-step.
   float lo=max(.0,t-(.7+.172*k)),hi=t;
   for(int j=0;j<4;j++){
    float mid=(lo+hi)*.5;
    vec4 closer=texture2D(Scene,uv+mid*ray.xz/384.);
    if(closer.a*63.75>p.y+mid*ray.y+.18){hit=closer;hi=mid;}else{lo=mid;}
   }
   vec3 pos=p+ray*hi;
   float light=sunlight(vec3(pos.x,hit.a*63.75,pos.z),sun);
   vec3 reflected=hit.rgb*(vec3(.47,.55,.64)+.48*light*sunlightColor());
   return mix(sky,blueHour(reflected),fade*coverage(sampleUV)*(1.-smoothstep(32.,82.,hi)));
  }
 }
 return sky;
}
