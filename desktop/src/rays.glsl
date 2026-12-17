// RGB = top surface albedo; alpha = elevation / 63.75. The atlas only
// covers nearby terrain and visible objects. Fade back to sky before crossing its edge.
uniform vec2 rayOrigin;
uniform sampler2D Scene;
float coverage(vec2 uv){
 vec2 d=abs(uv-.5);
 return 1.-smoothstep(.34,.48,max(d.x,d.y));
}
// Sample the surrounding horizon for contact darkening at foundations.
float contact(vec3 p){
 vec2 uv=(p.xz-rayOrigin)/384.;
 float fade=coverage(uv);
 if(fade<=0.) return 1.;
 vec2 d=vec2(1.35/384.,0.);
 vec4 h=vec4(texture2D(Scene,uv+d).a,texture2D(Scene,uv-d).a,
             texture2D(Scene,uv+d.yx).a,texture2D(Scene,uv-d.yx).a);
 return 1.-fade*.19*dot(smoothstep(vec4(.32),vec4(2.7),h*63.75-p.y),vec4(1.));
}
float sunlight(vec3 p, vec3 sun){
 vec2 uv=(p.xz-rayOrigin)/384.;
 float fade=coverage(uv);
 if(fade<=0.)return 1.;
 vec2 dir=sun.xz/max(sun.y,.15);
 float visibility=1.;
 for(int i=0;i<20;i++){
  float k=float(i);
  float h=.32+k*(.27+.083*k);
  vec2 q=uv+dir*h/384.;
  if(coverage(q)<=.0)break;
  float clearance=p.y+h+.27-texture2D(Scene,q).a*63.75;
  visibility=min(visibility,smoothstep(-.08*h,.08*h,clearance));
  if(visibility<.01)break;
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
  vec2 sampleUV=uv+t*ray.xz/384.;
  vec4 hit=texture2D(Scene,sampleUV);
  if(hit.a*63.75>t*ray.y+.12){
   // Refine the first crossing so distant silhouettes don't stair-step.
   float lo=max(.0,t-(.7+.172*k)),hi=t;
   for(int j=0;j<4;j++){
    float mid=(lo+hi)*.5;
    vec4 closer=texture2D(Scene,uv+mid*ray.xz/384.);
    if(closer.a*63.75>mid*ray.y+.12){hit=closer;hi=mid;}else{lo=mid;}
   }
   return mix(sky,hit.rgb*.83,fade*coverage(sampleUV)*(1.-smoothstep(32.,82.,t)));
  }
 }
 return sky;
}
