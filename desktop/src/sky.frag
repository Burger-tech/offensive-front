#version 100
precision highp float;
varying vec3 surface;
uniform sampler2D Texture;
uniform vec3 sun;
uniform float twilight;
uniform float clock;
float hash(vec2 s){
 vec3 q=fract(s.xyx*vec3(.1031,.103,.0973));
 q+=dot(q,q.yzx+33.33);
 return fract((q.x+q.y)*q.z);
}
// Periodic noise around the azimuth: no seam when the camera crosses north.
float relief(float x,float frequency,float seed){
 float u=fract(x)*frequency;
 return mix(hash(vec2(floor(u),seed)),hash(vec2(mod(floor(u)+1.,frequency),seed)),smoothstep(0.,1.,fract(u)));
}
float ridge(float x,float seed){
 return .5*relief(x,19.,seed)+.26*relief(x,47.,seed)+.14*relief(x,109.,seed)
       +.065*relief(x,281.,seed)+.035*relief(x,920.,seed);
}
void main(){
 vec3 d=normalize(surface);
 float az=.5+atan(d.z,d.x)*.15915494;
 vec2 st=vec2(fract(az+clock*.00018),1.-asin(clamp(d.y,0.,1.))*.63661977);
 vec3 sky=texture2D(Texture,st).rgb;
 float dusk=1.-smoothstep(.21,.76,sun.y);
 float facing=clamp(dot(d,sun),0.,1.);
 vec3 horizon=mix(vec3(.59,.71,.81),vec3(1.,.57,.3),dusk*.58+.42*pow(facing,6.));
 sky*=mix(vec3(1.),vec3(1.12,.76,.58),dusk);
 sky=mix(horizon,sky,smoothstep(.0,.27,d.y));
 sky+=vec3(1.,.78,.49)*(.28*pow(facing,28.)+.47*pow(facing,330.)+smoothstep(.99991,.99996,facing));
 if(twilight>.5){
  vec3 afterglow=mix(vec3(.76,.39,.36),vec3(.08,.14,.31),smoothstep(0.,.29,d.y));
  vec3 night=mix(afterglow,vec3(.016,.038,.109),smoothstep(.18,.79,d.y));
  night*=.68+.48*texture2D(Texture,st).r;
  vec2 cell=st*vec2(2800.,700.);
  night+=smoothstep(.993,1.,hash(floor(cell)))*(1.-smoothstep(.01,.44,length(fract(cell)-.5)))*smoothstep(.14,.45,d.y);
  float moon=max(dot(d,normalize(vec3(-.39,.175,-1.))),0.);
  sky=night+vec3(.76,.86,1.)*(smoothstep(.99979,.99983,moon)+.15*pow(moon,600.));
  horizon=vec3(.27,.30,.43);
 }
 if(d.y<.21){
  float farPeak=.022+.18*ridge(az,2.);
  float midPeak=.003+.119*ridge(az,11.);
  float nearPeak=.047*ridge(az,22.);
  vec3 stone=mix(vec3(.32,.39,.48),vec3(.125,.145,.26),twilight);
  float spurs=relief(az+d.y*.26,166.,14.)*.6+relief(az-d.y*.19,422.,21.)*.4;
  float snow=smoothstep(.106,.14,d.y+.06*(spurs-.57));
  stone*=.82+.32*spurs;
  vec3 back=mix(stone,horizon,.45)+snow*vec3(.31,.28,.24)*(1.-.77*twilight);
  sky=mix(sky,back,1.-smoothstep(farPeak-.001,farPeak+.001,d.y));
  sky=mix(sky,mix(stone,horizon,.33),1.-smoothstep(midPeak-.001,midPeak+.001,d.y));
  sky=mix(sky,stone,1.-smoothstep(nearPeak-.001,nearPeak+.001,d.y));
  float mist=.3*(1.-smoothstep(.0,.036,abs(d.y-.039+.019*spurs)));
  sky=mix(sky,horizon,mist);
  sky=mix(horizon,sky,smoothstep(-.008,.034,d.y));
 }
 gl_FragColor=vec4(sky,1.);
}
