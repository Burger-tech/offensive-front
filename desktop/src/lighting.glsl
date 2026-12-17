// One linear-light sun/sky model for buildings, foliage and terrain.
uniform sampler2D Scans;
uniform vec3 sun;
uniform float twilight;
vec3 blueHour(vec3 c){return mix(c,c*vec3(.35,.48,.76)+vec3(.015,.024,.052),twilight);}
vec2 scanUV(vec2 slot,vec2 st){
 // Address texel centres to prevent the neighboring tile bleeding into this one.
 return slot*.25+(fract(st)*511.+.5)/2048.;
}
vec3 albedo(vec2 coord){return texture2D(Scans,coord).rgb;}
vec3 relief(vec2 coord){return texture2D(Scans,coord+vec2(0.,.5)).rgb*2.-1.;}
float golden(){return 1.-smoothstep(.21,.76,sun.y);}
vec3 sunlightColor(){return mix(vec3(1.24,1.12,.96),vec3(1.79,.89,.39),golden());}
vec3 haze(vec3 rgb,vec3 direction,float distanceToEye){
 float glow=pow(max(dot(direction,sun),0.),6.);
 vec3 air=mix(vec3(.59,.71,.81),vec3(.93,.68,.48),golden()*.53+glow*.4);
 air=mix(air,vec3(.27,.30,.43),twilight);
 float low=1.-smoothstep(.02,.36,abs(direction.y));
 float thickness=distanceToEye*(.000076+.00155*low)+low*.21*smoothstep(70.,560.,distanceToEye);
 return mix(rgb,air,1.-exp(-thickness));
}
vec3 shadeSurface(vec3 base,vec3 n,vec3 v,float roughness,float light,float ao){
 // Cook-Torrance with GGX distribution and Schlick visibility/Fresnel.
 vec3 h=normalize(v+sun);
 float nl=max(dot(n,sun),0.);
 float nv=max(dot(n,v),.015);
 float nh=max(dot(n,h),0.);
 float vh=clamp(dot(v,h),0.,1.);
 float a=roughness*roughness;
 float den=nh*nh*(a*a-1.)+1.;
 float distribution=a*a/(3.14159*den*den);
 float k=(roughness+1.)*(roughness+1.)*.125;
 float visibility=.25/(mix(nv,1.,k)*mix(nl,1.,k));
 float fresnel=.035+.965*pow(1.-vh,5.);
 vec3 sky=mix(vec3(.17,.137,.103),vec3(.39,.50,.64),n.y*.5+.5);
 vec3 diffuse=base*base;
 vec3 direct=(diffuse*(1.-fresnel)+distribution*visibility*fresnel)*nl*light*sunlightColor();
 vec3 radiance=diffuse*sky*ao+direct;
 return sqrt(radiance/(1.+radiance*.39));
}
