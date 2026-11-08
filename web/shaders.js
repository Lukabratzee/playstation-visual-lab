/**
 * Original GLSL ES 3.0 procedural studies (not copied from console firmware).
 * We intentionally keep this renderer asset-free. These are reference *targets*,
 * not validated 1:1 ports. A later wgpu/WGSL renderer can implement the same
 * uniform contract and effects, then replace approximations with measured ones.
 */
export const VERTEX = `#version 300 es
precision highp float;
void main() {
  // A single triangle covers the viewport with no vertex buffers.
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

export const FRAGMENT = `#version 300 es
precision highp float;
precision highp int;

out vec4 outColor;
uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 u_audio; // bass, midrange, treble: smoothed 0..1
uniform float u_reactivity;
uniform float u_intensity;
uniform float u_hue;
uniform float u_authentic;
uniform int u_mode;

#define PI 3.14159265359

float hash21(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123); }
float noise2(vec2 p) {
  vec2 i=floor(p), f=fract(p);
  f=f*f*(3.0-2.0*f);
  return mix(mix(hash21(i),hash21(i+vec2(1,0)),f.x),
             mix(hash21(i+vec2(0,1)),hash21(i+vec2(1,1)),f.x),f.y);
}
float fbm(vec2 p) {
  float v=0.0, a=0.5;
  for(int j=0;j<5;j++){ v+=a*noise2(p); p=p*2.03+vec2(17.2,9.1); a*=0.51; }
  return v;
}
mat2 rot(float a){float s=sin(a),c=cos(a);return mat2(c,-s,s,c);}
float sat(float x){ return clamp(x,0.0,1.0); }
vec3 hueShift(vec3 col,float angle){
  // Rotate hue approximately in RGB space while retaining lightness.
  vec3 k=vec3(0.577350269);
  return col*cos(angle)+cross(k,col)*sin(angle)+k*dot(k,col)*(1.0-cos(angle));
}
vec3 tone(vec3 col) { return pow(clamp(col,0.0,1.0), vec3(0.92)); }
float luminance(vec3 c){return dot(c,vec3(0.2126,0.7152,0.0722));}

vec3 xmbWaves(vec2 uv,float t,vec3 a) {
  float beat=a.x*u_reactivity;
  vec3 low=mix(vec3(0.035,0.09,0.20),vec3(0.14,0.33,0.43),uv.y);
  vec3 bg=mix(low,vec3(0.18,0.26,0.37),smoothstep(0.18,1.0,uv.y)*0.32);
  bg+=0.045*vec3(0.1,0.5,1.0)*sin(uv.x*3.0+t*0.12);
  vec3 c=bg;
  // Layered smooth silk ribbons. This is a visual study, not the PS3 B-spline mesh.
  for(int i=0;i<6;i++) {
    float fi=float(i);
    float phase=t*(0.22+fi*0.012)+fi*0.73;
    float y=0.45+0.052*sin(uv.x*7.6+phase)+0.03*sin(uv.x*13.0-phase*0.65)
            +0.017*sin(uv.x*3.0+t*0.13)-fi*0.009;
    y += sin(uv.x*9.0+phase)*beat*0.020;
    float d=abs(uv.y-y);
    float broad=exp(-d*d*540.0);
    float bright=exp(-d*d*6400.0);
    vec3 tint=mix(vec3(0.10,0.33,0.78),vec3(0.53,0.86,0.95),sat((fi+1.0)/6.0));
    c+=tint*(0.17*broad + 0.14*bright)*(0.75+u_intensity*0.75);
  }
  // Small drifting glints evoke the PS3 particle field without Sony textures.
  vec2 cells=uv*vec2(88.0,53.0);
  vec2 id=floor(cells), f=fract(cells);
  float point=0.0;
  for(int yy=-1; yy<=1; yy++) for(int xx=-1; xx<=1; xx++) {
    vec2 cell=id+vec2(float(xx),float(yy));
    float rnd=hash21(cell);
    vec2 location=vec2(0.15+hash21(cell+3.7)*0.7,0.18+hash21(cell+4.1)*0.65);
    location.y+=0.10*sin(t*(0.10+rnd*0.19)+rnd*6.0);
    float d=length(f-vec2(float(xx),float(yy))-location);
    float mask=step(0.983,rnd);
    point+=mask*exp(-d*d*140.0)*(0.12+0.55*hash21(cell+17.0));
  }
  c+=vec3(0.43,0.68,1.0)*point*u_intensity*0.7;
  return c;
}

float sphereLand(vec2 lonlat) {
  vec2 q=vec2(lonlat.x*1.4,lonlat.y*2.2);
  float n=fbm(q*3.1+vec2(7.4,3.2));
  float regional=0.18*sin(q.x*4.0+sin(q.y*2.2)*1.4)*cos(q.y*2.5);
  return smoothstep(0.51,0.62,n+regional);
}
vec3 earth(vec2 uv,float t,vec3 a){
  vec2 p=(uv-0.5)*vec2(u_resolution.x/u_resolution.y,1.0)*2.0;
  vec2 center=vec2(0.18,-0.015);
  float radius=0.62;
  vec2 q=(p-center)/radius;
  float r2=dot(q,q);
  // A sparse star field, no images / NASA textures bundled in prototype.
  vec2 starCell=floor(uv*vec2(420.0,220.0));
  float starHash=hash21(starCell);
  float star=step(0.9984,starHash)*(0.3+0.7*hash21(starCell+19.5));
  vec3 col=vec3(0.002,0.006,0.019)+vec3(0.7,0.82,1.0)*star*0.60;
  float rr=sqrt(r2);
  // Emissive atmosphere just beyond the limb.
  float halo=exp(-pow((rr-1.00)/0.070,2.0))*0.38;
  col+=vec3(0.055,0.26,0.85)*halo;
  if (r2<1.0) {
    float z=sqrt(max(0.0,1.0-r2));
    vec3 n=normalize(vec3(q,z));
    n.xz=rot(t*0.025)*n.xz;
    float longitude=atan(n.z,n.x)+t*0.013;
    float latitude=asin(clamp(n.y,-1.0,1.0));
    vec2 geo=vec2(longitude,latitude);
    float land=sphereLand(geo);
    float coast=fbm(geo*7.0);
    vec3 ocean=mix(vec3(0.004,0.027,0.10),vec3(0.015,0.14,0.28),coast);
    vec3 ground=mix(vec3(0.13,0.18,0.085),vec3(0.30,0.23,0.10),fbm(geo*8.0));
    vec3 surface=mix(ocean,ground,land);
    vec3 lightDir=normalize(vec3(-0.78,0.28,0.65));
    float ndl=dot(n,lightDir);
    float daylight=smoothstep(-0.16,0.27,ndl);
    surface*=0.025+daylight*(0.68+0.24*sat(ndl));
    // Sparse cloud formations generated procedurally.
    float cloud=fbm(geo*13.0+vec2(t*0.003,-0.5));
    cloud=smoothstep(0.56,0.70,cloud)*0.58*daylight;
    surface=mix(surface,vec3(0.58,0.72,0.81),cloud);
    float spec=pow(max(0.0,dot(reflect(-lightDir,n),vec3(0.0,0.0,1.0))),45.0);
    surface+=vec3(0.48,0.62,0.70)*spec*(1.0-land)*daylight*0.4;
    float rim=pow(1.0-z,4.0);
    surface+=vec3(0.06,0.38,0.88)*rim*daylight*(0.65+u_intensity*0.6);
    // Enhancement: slight glow change, no beat-driven camera in authentic mode.
    float enhancement=1.0+(1.0-u_authentic)*u_reactivity*0.16*a.x;
    col=surface*enhancement;
  }
  // Soft distant sunrise glare.
  float sun=exp(-length(p-vec2(-1.1,0.5))*1.6);
  col+=vec3(0.12,0.19,0.29)*sun*0.12;
  return col;
}

vec3 canyon(vec2 uv,float t,vec3 a){
  vec2 p=uv*2.0-1.0;
  p.x*=u_resolution.x/u_resolution.y;
  float move=t*0.17;
  float vanishing=0.12+0.12*sin(t*0.09);
  vec3 c=mix(vec3(0.010,0.014,0.035),vec3(0.028,0.09,0.12),uv.y);
  float stripes=0.0;
  // Angular moving corridor of bands / fragmented shapes, inspired by Canyon.
  for(int i=0;i<14;i++){
    float fi=float(i);
    float depth=fract(fi/14.0+move*0.22);
    float scale=0.20+2.5*depth*depth;
    float bend=sin(move+fi*0.8)*0.18;
    float ry=abs(p.y-vanishing - bend*0.2);
    float edge=abs(abs(p.x-bend)-scale*(0.25+ry*0.8));
    float light=exp(-edge*42.0)*(1.0-depth)*0.36;
    float bars=exp(-abs(ry-scale*0.48)*24.0)*smoothstep(scale*0.15,scale*0.9,abs(p.x));
    stripes+=light+bars*(1.0-depth)*0.06;
  }
  float turbulence=fbm(p*5.0+vec2(0.0,move*1.5))*0.13;
  float audioLift=(1.0+u_reactivity*(a.x*0.6+a.y*0.3));
  c+=mix(vec3(0.06,0.28,0.46),vec3(0.22,0.72,0.8),sat(uv.x))*stripes*audioLift*u_intensity*1.5;
  c+=vec3(0.03,0.08,0.14)*turbulence;
  return c;
}

vec3 pspWave(vec2 uv,float t,vec3 a){
  vec3 c=mix(vec3(0.075,0.29,0.58),vec3(0.012,0.095,0.27),uv.y);
  c+=0.10*vec3(0.25,0.58,0.85)*exp(-pow((uv.y-0.48)/0.3,2.0));
  for(int i=0;i<6;i++){
    float fi=float(i);
    float y=0.45+0.036*sin(uv.x*6.0+fi*0.25+t*0.33)
                +0.036*sin(uv.x*3.2-fi*0.55-t*0.21)
                +(fi-3.0)*0.010;
    y+=a.x*u_reactivity*0.015*sin(uv.x*9.0+t*0.7);
    float d=abs(uv.y-y);
    c+=vec3(0.45,0.73,0.96)*(exp(-d*d*1250.0)*0.13+exp(-d*d*10000.0)*0.07)*u_intensity;
  }
  return c;
}
vec3 pspSpectrum(vec2 uv,float t,vec3 a){
  vec2 p=(uv-0.5)*vec2(u_resolution.x/u_resolution.y,1.0);
  float r=length(p), angle=atan(p.y,p.x);
  float spoke=pow(0.5+0.5*sin(angle*64.0+t*0.08),6.0);
  float warped=0.33+0.07*sin(angle*4.0+t*0.55)+u_reactivity*a.x*0.09;
  float ring=exp(-pow((r-warped)*23.0,2.0));
  float halo=exp(-pow((r-0.31)*7.0,2.0));
  vec3 c=mix(vec3(0.025,0.011,0.07),vec3(0.10,0.035,0.18),uv.y);
  vec3 tint=vec3(0.70,0.20,0.86)+vec3(0.04,0.22,0.10)*sin(angle*2.0);
  c+=tint*(ring*(0.4+spoke*0.9)+halo*0.10)*u_intensity;
  c+=vec3(0.26,0.10,0.48)*exp(-r*9.0);
  return c;
}
vec3 pspRipple(vec2 uv,float t,vec3 a){
  vec2 p=(uv-0.5)*vec2(u_resolution.x/u_resolution.y,1.0);
  vec2 center=0.21*vec2(cos(t*0.14),sin(t*0.12));
  float r=length(p-center);
  float wave=sin(r*62.0-t*2.5+fbm(p*3.4)*1.5);
  float rip=pow(0.5+0.5*wave,8.0)*exp(-r*1.0);
  vec3 bg=mix(vec3(0.012,0.10,0.20),vec3(0.01,0.21,0.23),uv.y);
  bg+=vec3(0.02,0.2,0.28)*rip*u_intensity*(0.7+u_reactivity*a.x);
  bg+=vec3(0.02,0.06,0.11)*fbm(p*6.0+vec2(t*0.05,0.0));
  return bg;
}
vec3 pspParticles(vec2 uv,float t,vec3 a){
  vec3 c=mix(vec3(0.035,0.04,0.10),vec3(0.11,0.03,0.18),uv.y);
  vec2 q=uv*vec2(35.0,20.0);
  vec2 id=floor(q);
  float pts=0.0;
  for(int x=-1;x<=1;x++) for(int y=-1;y<=1;y++){
    vec2 cell=id+vec2(float(x),float(y));
    float seed=hash21(cell);
    vec2 loc=cell+vec2(hash21(cell+7.0),hash21(cell+11.0));
    loc.y+=t*(0.11+seed*0.2);
    loc.y=mod(loc.y,20.0);
    float d=length(q-loc);
    pts+=exp(-d*d*19.0)*step(0.55,seed)*(0.6+seed);
  }
  float pulse=0.6+u_reactivity*(0.5*a.x+0.6*a.z);
  c+=vec3(0.28,0.32,0.80)*pts*pulse*u_intensity*0.9;
  c+=vec3(0.10,0.03,0.18)*fbm(q*0.4+vec2(t*0.05));
  return c;
}

void main(){
  vec2 uv=gl_FragCoord.xy/u_resolution;
  vec3 a=clamp(u_audio,0.0,1.0);
  vec3 col;
  if(u_mode==0) col=xmbWaves(uv,u_time,a);
  else if(u_mode==1) col=earth(uv,u_time,a);
  else if(u_mode==2) col=canyon(uv,u_time,a);
  else if(u_mode==3) col=pspWave(uv,u_time,a);
  else if(u_mode==4) col=pspSpectrum(uv,u_time,a);
  else if(u_mode==5) col=pspRipple(uv,u_time,a);
  else col=pspParticles(uv,u_time,a);
  col=hueShift(col,u_hue);
  col=tone(col);
  outColor=vec4(col,1.0);
}`;
