// Shared sky radiance before adding the moon disc or its wave-broadened glint.
vec3 nightSky(vec3 direction,float cloudLight){
 float y=direction.y;
 vec3 afterglow=mix(vec3(.76,.39,.36),vec3(.08,.14,.31),smoothstep(0.,.29,y));
 vec3 zenith=mix(afterglow,vec3(.016,.038,.109),smoothstep(.18,.79,y));
 return mix(vec3(.27,.30,.43),zenith*(.68+.48*cloudLight),smoothstep(.0,.05,y));
}
float rand2(vec2 v){vec3 q=fract(vec3(v.xyx)*vec3(.1031,.1030,.0973));q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float f(vec2 v){
 vec2 a=floor(v),b=fract(v);b=b*b*(3.-2.*b);
 return mix(mix(rand2(a),rand2(a+vec2(1,0)),b.x),mix(rand2(a+vec2(0,1)),rand2(a+1.),b.x),b.y);
}

// The visible cloud deck, its mirror image and the shade on the ground
// all sample a single advected layer in world space.
vec2 cloudUV(vec3 p,vec3 ray){
 vec2 at=p.xz+ray.xz*((680.-p.y)/max(.035,ray.y));
 return at*.0017+clock*vec2(-.012,.004);
}
float cloudMass(vec2 q){
 return .67*f(q)+.33*f(q*2.47+vec2(7.,3.));
}
float cloudLightAt(vec3 p){
 float mass=cloudMass(cloudUV(p,sun));
 return 1.-.35*smoothstep(.52,.79,mass);
}
vec3 cloudLayer(vec3 sky,vec3 p,vec3 ray){
 if(ray.y<.035 || p.y>=680.)return sky;
 vec2 q=cloudUV(p,ray);
 float mass=cloudMass(q);
 if(mass<.39)return sky;
 float tufts=.13*(f(q*5.7)-.5)+.079*(f(q*13.9+clock*.014)-.5);
 float density=smoothstep(.46,.75,mass+tufts);
 float forwardGlow=pow(clamp(dot(ray,sun),0.,1.),12.);
 float rim=clamp(.48+3.2*(mass-cloudMass(q+sun.xz*.15))+tufts,.0,1.);
 float sunset=1.-smoothstep(.18,.63,sun.y);
 vec3 shade=mix(vec3(.46,.57,.71),vec3(.42,.32,.39),sunset);
 vec3 lit=mix(vec3(1.,.985,.94),vec3(1.,.66,.39),sunset);
 vec3 clouds=mix(shade,lit,rim)+lit*forwardGlow*(1.-density)*.92;
 clouds=mix(clouds,mix(vec3(.067,.085,.16),vec3(.34,.36,.54),rim),twilight);
 return mix(sky,clouds,density*.83*smoothstep(.035,.18,ray.y));
}
