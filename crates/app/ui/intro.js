  'use strict';
  (function(){
  function ZekMotion(asset){
  const {blade,ribbon,letters,glyphs,ink,scarlet}=asset;
  const {sin,cos,exp,min,max,pow,sqrt,PI,abs}=Math, TAU=2*PI;
  const f=n=>Math.round(n*100)/100;
  const clamp=x=>max(0,min(1,x)),range=(t,a,b)=>clamp((t-a)/(b-a)),smooth=x=>x*x*(3-2*x);
  const ramp=(t,a,b)=>smooth(range(t,a,b)),exit=x=>1-(1-x)**3;
  const glide=x=>x*x*x*(10+x*(6*x-15));
  const curve=(a,b,u)=>a+(b-a)*u;
  const P=(x,y)=>f(x)+' '+f(y);
  const atten=(v)=>Math.round(v*1000)/1000;
  const T=(x,y)=>'translate('+P(x,y)+')';
  const g=(tx,body,a=1,attr='')=>a<.001||!body?'':'<g'+(tx?' transform="'+tx+'"':'')+(a<.999?' opacity="'+atten(a)+'"':'')+attr+'>'+body+'</g>';
  const op=a=>a<.999?' fill-opacity="'+atten(a)+'"':'';
  const p=(d,c,a=1)=>a<.001?'':'<path d="'+d+'" fill="'+c+'"'+op(a)+'/>';
  const fill=(d,c)=>'<path fill="'+c+'" fill-rule="evenodd" d="'+d+'"/>';
  const rect=(x,y,w,h,c,a=1)=>a<.001?'':'<rect x="'+f(x)+'" y="'+f(y)+'" width="'+f(w)+'" height="'+f(h)+'" fill="'+c+'"'+op(a)+'/>';
  const ellipse=(x,y,w,h,c,a=1)=>a<.001?'':'<ellipse cx="'+f(x)+'" cy="'+f(y)+'" rx="'+f(w)+'" ry="'+f(h)+'" fill="'+c+'"'+op(a)+'/>';
  const radial=(id,stops)=>'<radialGradient id="'+id+'">'+stops.map(([off,col,a])=>'<stop offset="'+off+'" stop-color="'+col+'" stop-opacity="'+a+'"/>').join('')+'</radialGradient>';
  const hot='url(#hot)',cool='url(#cold)',ember='url(#ember)',ash='url(#ash)';
  const seeds=(s)=>()=>((s=Math.imul(1664525,s)+1013904223>>>0)/4294967296);
  const r=seeds(45276);
  const defs='<defs>'+
    radial('hot',[[0,'#FFFFEE',1],[.045,'#FFF1BD',1],[.13,'#FFAD6C',.93],[.27,'#F7491D',.59],[.54,'#F4240C',.16],[1,'#C11903',0]])+
    radial('cold',[[0,'#FFFFFF',1],[.07,'#FFFCEB',1],[.2,'#E5F4FF',.66],[.5,'#A9DDFF',.16],[1,'#72A2C0',0]])+
    radial('ember',[[0,'#FF9070',.87],[.2,'#FF4022',.7],[.52,'#E42411',.4],[1,'#9D1C0B',0]])+
    radial('ash',[[0,'#D6EDF9',.85],[.46,'#A0B7CB',.41],[1,'#7291AE',0]])+
    '<linearGradient id="lumen"><stop stop-color="#FFF9DF" stop-opacity="0"/><stop offset=".46" stop-color="#FFF9DF" stop-opacity=".18"/><stop offset=".53" stop-color="#FFFFFF" stop-opacity=".92"/><stop offset=".57" stop-color="#FFF7D8" stop-opacity=".68"/><stop offset="1" stop-color="#FFECDB" stop-opacity="0"/></linearGradient>'+
    '<clipPath id="form"><path clip-rule="evenodd" fill-rule="evenodd" d="'+blade+'"/></clipPath>'+
    '<clipPath id="topcut"><path d="M-50 -100H800V280L642 270L613 260L422 298L300 338H-50Z"/></clipPath>'+
    '<clipPath id="footcut"><path d="M70 678L128 633C316 506 473 635 664 524C518 749 239 604 70 678Z"/></clipPath>'+
    '</defs>';
  const clip=(id,b)=>'<g clip-path="url(#'+id+')">'+b+'</g>';
  const dust=Array.from({length:89},()=>[r()*2220-100,r()*1100,.49+r()**3*2.88,10+r()*50,r()*TAU,r()<.57]);
  const sparks=Array.from({length:128},(_,i)=>{
    const origin=i<46?0:i<75?1:i<107?2:3;
    const a=origin===0?PI+r()*PI*.96:origin===1?PI*1.28+r()*PI*.92:origin===2?PI*.35+PI*r()*.83:(r()-.47)*PI;
    const v=90+r()**2*1050;
    return {origin,dx:cos(a)*v,dy:sin(a)*v,wait:r()*.095,life:.33+r()**2*.85,
      radius:1.04+r()**3*3.23,white:r(),grav:78+r()*317,offset:r(),w:r()*TAU};
  });
  const point=(a,t)=>{
    let m=1-t;
    return [0,1].map(i=>m*m*m*a[i]+3*m*m*t*a[i+2]+3*m*t*t*a[i+4]+t*t*t*a[i+6]);
  };
  const top=[57,307,214,178,422,229,567,213];
  const katana=[571,224,429,436,177,554,70,678];
  const base=[70,678,257,531,484,678,665,523];
  const slash=[785,-200,608,344,166,617,-371,914];
  const swoosh=(x,y,x2,y2,width,color,a)=>{
    let dx=x2-x,dy=y2-y,len=sqrt(dx*dx+dy*dy)||1;
    dx*=width/len;dy*=width/len;
    return p('M'+P(x2,y2)+'L'+P(x-dy,y+dx)+'L'+P(x+dy,y-dx)+'Z',color,a)
  };
  function streak(c,u0,u1,w,col,a,offset=0){
    if(u1-u0<.0002||a<.002)return '';
    let left=[],right=[];
    for(let i=0;i<=26;i++){
      const m=i/26, u=curve(u0,u1,m);
      const [x,y]=point(c,u),[x1,y1]=point(c,u+.001);
      const len=Math.hypot(x1-x,y1-y)||1, nx=(y-y1)/len,ny=(x1-x)/len;
      const weight=w*pow(sin(m*PI),.68);
      left.push(P(x+nx*(offset+weight),y+ny*(offset+weight)));
      right.push(P(x+nx*(offset-weight),y+ny*(offset-weight)));
    }
    return p('M'+left.concat(right.reverse()).join('L')+'Z',col,a);
  }
  function star(x,y,a,s=1){
    if(a<.003)return '';
    return g(T(x,y)+' scale('+f(s)+')',
      ellipse(0,0,124,111,hot,.76)+ellipse(0,0,372,5.5,hot,.6)+ellipse(0,0,130,2.4,cool)+
      g('rotate(-52)',ellipse(0,0,73,3,cool,.98)+ellipse(0,0,179,1.3,cool,.88))+
      p('M-159 0L-8 -1.6L0 -5L8 -1.6L159 0L8 1.6L0 5L-8 1.6Z','#FFFDE8')+
      ellipse(0,0,22,22,cool),a);
  }
  function atmosphere(t,flash){
    let s='';
    const fade=ramp(t,0,.35)*(1-ramp(t,2.52,3.43));
    if(fade<.002)return '';
    s+=ellipse(180-t*105,688-58*t,647,138,ash,.055*fade)+ellipse(1832-t*95,835-38*t,642,126,ash,.063*fade);
    s+=ellipse(1040-120*t,556,880,640,ember,(.065+.18*flash)*fade);
    for(const [x0,y0,size,v,phase,red] of dust){
      const x=x0-v*t-size*45*ramp(t,.83,1.98)+14*sin(phase+t*2),y=y0-v*t*.37+10*sin(phase+t*2.1);
      const strength=fade*(.49+.32*sin(4*t+phase))*(red?.97:.5);
      if(x<-15||x>1940)continue;
      if(red&&size>1.3)s+=ellipse(x,y,10*size,9*size,ember,strength*.32);
      s+=ellipse(x,y,size,size*(.37+.41*abs(sin(t+phase))),red?'#FF7951':'#E3EFFB',strength)
    }
    return s
  }
  const rings=Array.from({length:39},(_,i)=>({r:432+(r()-.5)*61,s:r()*.8-1.6,l:3.7+r()*2.2,w:i===0?11:r()**3*5+.42,a:i===0?.97:r()*.81}));
  function brushRing(t){
    const u=exit(range(t,.714,1.40)),fade=ramp(t,.73,.93)*(1-ramp(t,1.27,1.88));
    if(fade<=.001)return '';
    let s='';
    for(let i=0;i<rings.length;i++){
      const d=rings[i],to=d.s+d.l*u,from=d.s+1.9*ramp(t,1.2,1.95);
      if(to<=from)continue;
      let a=[],b=[];
      for(let j=0;j<=48;j++){
        const z=j/48,theta=curve(from,to,z),q=d.r+7*sin(theta*2.6+.7)+i*.102*sin(theta*7+i);
        const w=d.w*sin(PI*z)**.72*(1.5-z);
        const x=cos(theta)*1.076,y=sin(theta)*.97;
        a.push(P(368+(q-w)*x,367+(q-w)*y));
        b.push(P(368+(q+w)*x,367+(q+w)*y));
      }
      s+=p('M'+a.concat(b.reverse()).join('L')+'Z',i%3===0?'#FF452D':'#CB2A17',d.a);
    }
    return g('rotate(45 368 367)',s,fade*.64)
  }
  // With the knot as its fixed end, a damped travelling wave runs toward the free end.
  function silk(t){
    if(t<.414)return '';
    if(t>=2.83)return fill(ribbon,scarlet);
    const u=exit(range(t,.414,.897)),env=1-ramp(t,1.03,2.83);
    const wave=env*(1-ramp(t,.72,1.81)*.42);
    let i=0,X;
    const d=ribbon.replace(/-?\d+(?:\.\d+)?/g,n=>{
      const v=Number(n);
      if(i++%2===0){X=clamp((612-v)/296);return f(612+(v-612)*(.042+.958*u)+6*wave*X*sin(10*t-X*5))}
      return f(88+(v-88)*(.16+.84*u)+X*wave*(26*sin(t*12-X*6)+13*sin(t*8-X*4.1))-42*X*sin(PI*u));
    });
    return g('',fill(d,scarlet),ramp(t,.414,.50));
  }
  function debris(t){
    if(t<.365||t>2.65)return '';
    let b='';
    for(const q of sparks){
      const k=q.origin,dt=t-[.89,.388,.738,1.17][k]-q.wait-(k===2?.18*q.offset:0);
      if(dt<=0||dt>q.life)continue;
      const [ox,oy]=k===0?[78,666]:k===1?[584,199]:k===2?point(katana,q.offset):[639,544];
      const dx=q.dx*(k===1?.51:1),dy=q.dy*(k===1?.62:1);
      const get=z=>{let m=(1-exp(-z*3.2))*.3125;return [ox+dx*m-60*z*z,oy+dy*m+q.grav*z*z]};
      const [x,y]=get(dt),[x0,y0]=get(max(0,dt-.028));
      const a=clamp(dt/.016)*(1-dt/q.life)**1.07;
      const c=q.white<.26?'#FFE8AE':q.white<.68?'#FF642C':'#FF351B';
      if(q.radius>1.25)b+=ellipse(x,y,q.radius*8,q.radius*8,hot,a*.5);
      b+=swoosh(x,y,x0,y0,q.radius,c,a)+ellipse(x,y,q.radius*.84,q.radius*.79,c,a)
    }
    return b
  }
  // A rough moving brush front is clipped against the original Bézier contours.
  const teeth=Array.from({length:45},()=>r()**1.5*2-1);
  function fray(ax,ay,bx,by,vx,vy,w){
    let d='L'+P(ax,ay);
    for(let j=1;j<teeth.length;j++){
      const u=j/teeth.length,amp=w*teeth[j]*sin(u*PI);
      d+='L'+P(curve(ax,bx,u)+amp*vx,curve(ay,by,u)+amp*vy);
    }
    return d+'L'+P(bx,by);
  }
  function inkLayer(t){
    const u=range(t,.078,.515),a=range(t,.68,.957),b=range(t,.939,1.284);
    if(u<=0)return '';
    if(b>=1)return fill(blade,ink);
    let s='';
    if(a===0){
      const l=glide(u),x=11+l*825;
      let d='M-10 -50H'+f(x-75)+fray(x-75,-50,x+21,348,.94,.18,29)+'H-10Z';
      s=clip('topcut',p(d,ink));
    }else if(a<1){
      let m=a*a*(2.15-1.15*a);
      const [rx,ry]=point([613,260,489,456,245,535,128,633],m);
      const [lx,ly]=point([422,298,356,385,177,515,70,678],m);
      const d='M-50 -50H750V310L657 283L616 259C'+P(613-124*m+4,260+196*m-4)+' '+P(613-248*m-121*m*m+4,260+392*m-117*m*m-4)+' '+P(rx+4,ry-4)+fray(rx+4,ry-4,lx-27,ly-2,-.68,.74,12*sin(PI*m))+'L345 330L-50 348Z';
      s=p(d,ink);
    }else{
      s=p('M-40 -40H760V450L614 480L350 507L128 631L71 682L-20 720Z',ink);
      const x=54+exit(b)*682;
      s+=clip('footcut',p('M0 460H'+f(x+46)+fray(x+46,460,x-43,700,1,.14,27)+'H0Z',ink));
    }
    return clip('form',s);
  }
  function swordFX(t){
    let b='';
    // A cut traverses the full diagonal and vanishes into a thin incandescent trail.
    let u=range(t,.639,1.042),a=ramp(t,.63,.77)*(1-ramp(t,.97,1.245));
    if(a>.001){
      let v=clamp((u-.6)*1.1+.56*ramp(t,1,1.375)),head=clamp(.05+1.045*u);
      const [x,y]=point(slash,head);
      b+=streak(slash,v,head,64,'#EC290D',.046*a)+streak(slash,v,head,35,'#FF3513',.098*a)+streak(slash,v,head,11,'#FF4724',.52*a);
      for(let i=0;i<8;i++)b+=streak(slash,v+i*.026,head-.018*i*i*.24,i===0?5:1.75,i%3===0?'#FFD78D':'#FF4632',a*(i===0?1:.6),i===0?0:sin(5*i+2)*i*3.9);
      b+=streak(slash,v,head,2.5,'#FFFFFF',a)+star(x,y,a*(1-ramp(t,.882,1.061)),.88);
    }
    for(const [c,start,duration,end] of [[top,.06,.36,.723],[base,.925,.25,1.52]]){
      const m=range(t,start,start+duration),k=ramp(t,start,start+.11)*(1-ramp(t,start+duration-.025,end));
      if(k<.005)continue;
      const v=c===top?glide(m):exit(m);
      const tail=clamp(v-.8+.86*ramp(t,start+duration-.03,end));
      for(let j=0;j<7;j++)b+=streak(c,tail+j*.014,v+.10-.009*j,j===0?3:.82,j%3===0?'#FC4B27':'#FFE3BB',k*(j===0?.77:.43),sin(j*3.5)*j*4.7);
      const [x,y]=point(c,v);
      b+=star(x,y,k*.83,c===top?.65:.86)
    }
    b+=star(586,207,ramp(t,.365,.603)*(1-ramp(t,.635,.831)),1.12)+star(79,666,ramp(t,.875,.94)*(1-ramp(t,.955,1.22)),1.55)
    return b+debris(t)
  }
  function title(t){
    if(t<1.985)return '';
    if(t>=2.82)return asset.type;
    let n='';
    for(let i=0;i<3;i++){
      let m=range(t,1.985+.062*i,2.37+.062*i);
      if(m===0)continue;
      const u=exit(m),x=120*i+u*177-36;
      const msk='<clipPath id="z'+i+'"><path d="M-80 -10H'+f(x)+'L'+P(x-20,110)+'H-80Z"/></clipPath>';
      n+=msk+clip('z'+i,g(T(-26*(1-u),0),fill(letters[i],ink),ramp(m,0,.36)));
    }
    let b=g('translate(-240 0) scale(1.38) skewX(-11) translate(20)',n);
    let sub='';
    for(let i=0;i<glyphs.length;i++){
      let m=range(t,2.205+.0125*i,2.588+.0125*i);
      if(m===0)continue;
      sub+=g(T((i-8)*1.8*(1-exit(m)),7*(1-exit(m))),glyphs[i],smooth(m));
    }
    return b+g('translate(-317 177) scale(1.71305)',sub,1,' fill="#FF654F"')
  }
  function frame(t){
    const move=glide(range(t,1.542,2.295)),impact=exp(-(((t-.958)/.105)**2));
    const u=clamp((t-.91)/.54),kick=t>.91?(1-u)**3:0;
    const locked=.643;
    const size=curve(.822-.045*ramp(t,.04,.72)+.032*impact-.037*ramp(t,1.05,1.6),.74*locked,move);
    const x=curve(960,960+locked*(.74*360-820),move)+kick*sin((t-.91)*59)*5;
    const y=curve(535,540+locked*(11+.74*360-277.5),move)-kick*sin((t-.91)*47)*4;
    let s=atmosphere(t,impact);
    const titleX=960+locked*(1088-820),titleY=540+locked*(110-277.5);
    s+=g(T(titleX,titleY)+' scale('+(1.59*locked)+')',title(t));
    let emblem=brushRing(t)+inkLayer(t)+silk(t)+swordFX(t);
    const transform=T(x,y)+' scale('+size.toFixed(5)+') translate(-368 -373)';
    s+=g(transform,emblem);
    s+=rect(-10,-10,1940,1100,'#040609',1-ramp(t,-.14,.36));
    return s
  }
  return {defs,frame,duration:3.5}
}
  const film=ZekMotion({"blade":"M59 308C194 163 380 175 502 189L531 150L570 162L630 60Q658 67 680 94L624 192L671 221L654 278L613 260C489 456 245 535 128 633C316 506 473 635 664 524C518 749 239 604 70 678C177 515 356 385 422 298C318 261 172 245 59 308ZM502 189C549 182 611 205 638 236L637 247C581 211 582 263 516 317C574 233 578 196 502 189ZM599 142L621 131L625 154L603 165Z M622 102L644 91L648 114L626 125Z","ribbon":"M312 120C400 16 465 126 541 82Q585 54 613 80Q620 69 627 77Q633 81 625 92L618 104Q611 114 604 99C568 56 535 156 433 108Q365 76 312 120Z","type":"<g transform=\"translate(-240 0) scale(1.38) skewX(-11) translate(20)\" ><path fill=\"#F6F5F1\" fill-rule=\"evenodd\" d=\"M0 0H111V21L50 76H112L99 100H-1V79L61 24H-12Z M123 0H222L210 23H151V39H208V60H151V77H222L210 100H123Z M232 0H260V38L301 0H339L285 48L332 100H294L260 60V100H232Z\"/></g><g transform=\"translate(-317 177) scale(1.71305)\" fill=\"#FF654F\"><g transform=\"translate(0 0)\" ><path fill-rule=\"evenodd\" d=\"M15.6 3.1L13.3 5.2Q11.1 2.8 7.6 2.8C5 2.8 3.7 3.8 3.7 5.4C3.7 7.2 5.4 7.7 8.7 8.5C13.4 9.5 15.7 10.9 15.7 14.4C15.7 18 12.6 20.4 8.1 20.4Q2.7 20.4 -.2 16.9L2.1 14.5Q4.6 17.3 8.3 17.3C10.8 17.3 12.2 16.4 12.2 14.7C12.2 13.1 10.9 12.4 7.1 11.6C2.5 10.5 .2 9 .2 5.7C.2 2 3.3 -.4 7.8 -.4Q12.7 -.4 15.6 3.1Z\"/></g><g transform=\"translate(20.3 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.7C13.2 0 16 2.6 16 6.7C16 10.8 13.2 13.5 8.7 13.5H3.5V20H0ZM3.5 3.2V10.3H8.5C11.1 10.3 12.5 9 12.5 6.7C12.5 4.5 11.1 3.2 8.5 3.2Z\"/></g><g transform=\"translate(40.6 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H14.5V3.1H3.5V8.4H13.3V11.5H3.5V16.9H14.5V20H0Z\"/></g><g transform=\"translate(59.4 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H14.5V3.1H3.5V8.4H13.3V11.5H3.5V16.9H14.5V20H0Z\"/></g><g transform=\"translate(78.2 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.1C14.3 0 18.5 4.1 18.5 10S14.3 20 8.1 20H0ZM3.5 3.2V16.8H8C12.3 16.8 14.9 14.1 14.9 10S12.3 3.2 8 3.2Z\"/></g><g transform=\"translate(101 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.9C13.3 0 16 2.5 16 6.5Q16 11.2 11.5 12.6L16.9 20H12.6L7.8 13.1H3.5V20H0ZM3.5 3.2V10H8.6Q12.5 10 12.5 6.6Q12.5 3.2 8.6 3.2Z\"/></g><g transform=\"translate(122.3 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.6V11.4Q3.6 17.1 8.8 17.1Q14 17.1 14 11.4V0H17.5V11.5Q17.5 20.4 8.8 20.4Q0 20.4 0 11.5Z\"/></g><g transform=\"translate(144.1 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g><g transform=\"translate(180.1 0)\" ><path fill-rule=\"evenodd\" d=\"M18.5 3.3L16 5.7Q13.7 2.9 10.3 2.9C6.5 2.9 3.6 5.9 3.6 10S6.5 17.1 10.3 17.1Q13.7 17.1 16.1 14.3L18.6 16.6Q15.6 20.4 10.1 20.4C4.4 20.4 0 16 0 10S4.4 -.4 10.3 -.4Q15.5 -.4 18.5 3.3Z\"/></g><g transform=\"translate(202.9 0)\" ><path fill-rule=\"evenodd\" d=\"M10.45 -.4A10.45 10.4 0 1 1 10.45 20.4A10.45 10.4 0 1 1 10.45 -.4ZM10.45 2.9A6.85 7.1 0 1 0 10.45 17.1A6.85 7.1 0 1 0 10.45 2.9Z\"/></g><g transform=\"translate(228.1 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.7L10.2 9.8L16.7 0H20.4V20H16.9V5.8L10.2 15.6L3.5 5.8V20H0Z\"/></g><g transform=\"translate(252.8 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.7C13.2 0 16 2.6 16 6.7C16 10.8 13.2 13.5 8.7 13.5H3.5V20H0ZM3.5 3.2V10.3H8.5C11.1 10.3 12.5 9 12.5 6.7C12.5 4.5 11.1 3.2 8.5 3.2Z\"/></g><g transform=\"translate(270.9 0)\" ><path fill-rule=\"evenodd\" d=\"M0 20L8.8 0H12.2L21 20H17.2L15.3 15.4H5.7L3.8 20ZM7 12.3H14L10.5 4.1Z\"/></g><g transform=\"translate(296.2 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g><g transform=\"translate(318.8 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.5V20H0Z\"/></g><g transform=\"translate(327.2 0)\" ><path fill-rule=\"evenodd\" d=\"M10.45 -.4A10.45 10.4 0 1 1 10.45 20.4A10.45 10.4 0 1 1 10.45 -.4ZM10.45 2.9A6.85 7.1 0 1 0 10.45 17.1A6.85 7.1 0 1 0 10.45 2.9Z\"/></g><g transform=\"translate(352.4 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g></g>","letters":["M0 0H111V21L50 76H112L99 100H-1V79L61 24H-12Z","M123 0H222L210 23H151V39H208V60H151V77H222L210 100H123Z","M232 0H260V38L301 0H339L285 48L332 100H294L260 60V100H232Z"],"glyphs":["<g transform=\"translate(0 0)\" ><path fill-rule=\"evenodd\" d=\"M15.6 3.1L13.3 5.2Q11.1 2.8 7.6 2.8C5 2.8 3.7 3.8 3.7 5.4C3.7 7.2 5.4 7.7 8.7 8.5C13.4 9.5 15.7 10.9 15.7 14.4C15.7 18 12.6 20.4 8.1 20.4Q2.7 20.4 -.2 16.9L2.1 14.5Q4.6 17.3 8.3 17.3C10.8 17.3 12.2 16.4 12.2 14.7C12.2 13.1 10.9 12.4 7.1 11.6C2.5 10.5 .2 9 .2 5.7C.2 2 3.3 -.4 7.8 -.4Q12.7 -.4 15.6 3.1Z\"/></g>","<g transform=\"translate(20.3 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.7C13.2 0 16 2.6 16 6.7C16 10.8 13.2 13.5 8.7 13.5H3.5V20H0ZM3.5 3.2V10.3H8.5C11.1 10.3 12.5 9 12.5 6.7C12.5 4.5 11.1 3.2 8.5 3.2Z\"/></g>","<g transform=\"translate(40.6 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H14.5V3.1H3.5V8.4H13.3V11.5H3.5V16.9H14.5V20H0Z\"/></g>","<g transform=\"translate(59.4 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H14.5V3.1H3.5V8.4H13.3V11.5H3.5V16.9H14.5V20H0Z\"/></g>","<g transform=\"translate(78.2 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.1C14.3 0 18.5 4.1 18.5 10S14.3 20 8.1 20H0ZM3.5 3.2V16.8H8C12.3 16.8 14.9 14.1 14.9 10S12.3 3.2 8 3.2Z\"/></g>","<g transform=\"translate(101 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.9C13.3 0 16 2.5 16 6.5Q16 11.2 11.5 12.6L16.9 20H12.6L7.8 13.1H3.5V20H0ZM3.5 3.2V10H8.6Q12.5 10 12.5 6.6Q12.5 3.2 8.6 3.2Z\"/></g>","<g transform=\"translate(122.3 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.6V11.4Q3.6 17.1 8.8 17.1Q14 17.1 14 11.4V0H17.5V11.5Q17.5 20.4 8.8 20.4Q0 20.4 0 11.5Z\"/></g>","<g transform=\"translate(144.1 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g>","<g transform=\"translate(180.1 0)\" ><path fill-rule=\"evenodd\" d=\"M18.5 3.3L16 5.7Q13.7 2.9 10.3 2.9C6.5 2.9 3.6 5.9 3.6 10S6.5 17.1 10.3 17.1Q13.7 17.1 16.1 14.3L18.6 16.6Q15.6 20.4 10.1 20.4C4.4 20.4 0 16 0 10S4.4 -.4 10.3 -.4Q15.5 -.4 18.5 3.3Z\"/></g>","<g transform=\"translate(202.9 0)\" ><path fill-rule=\"evenodd\" d=\"M10.45 -.4A10.45 10.4 0 1 1 10.45 20.4A10.45 10.4 0 1 1 10.45 -.4ZM10.45 2.9A6.85 7.1 0 1 0 10.45 17.1A6.85 7.1 0 1 0 10.45 2.9Z\"/></g>","<g transform=\"translate(228.1 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.7L10.2 9.8L16.7 0H20.4V20H16.9V5.8L10.2 15.6L3.5 5.8V20H0Z\"/></g>","<g transform=\"translate(252.8 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H8.7C13.2 0 16 2.6 16 6.7C16 10.8 13.2 13.5 8.7 13.5H3.5V20H0ZM3.5 3.2V10.3H8.5C11.1 10.3 12.5 9 12.5 6.7C12.5 4.5 11.1 3.2 8.5 3.2Z\"/></g>","<g transform=\"translate(270.9 0)\" ><path fill-rule=\"evenodd\" d=\"M0 20L8.8 0H12.2L21 20H17.2L15.3 15.4H5.7L3.8 20ZM7 12.3H14L10.5 4.1Z\"/></g>","<g transform=\"translate(296.2 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g>","<g transform=\"translate(318.8 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.5V20H0Z\"/></g>","<g transform=\"translate(327.2 0)\" ><path fill-rule=\"evenodd\" d=\"M10.45 -.4A10.45 10.4 0 1 1 10.45 20.4A10.45 10.4 0 1 1 10.45 -.4ZM10.45 2.9A6.85 7.1 0 1 0 10.45 17.1A6.85 7.1 0 1 0 10.45 2.9Z\"/></g>","<g transform=\"translate(352.4 0)\" ><path fill-rule=\"evenodd\" d=\"M0 0H3.3L14.2 13.9V0H17.7V20H14.6L3.5 5.8V20H0Z\"/></g>"],"ink":"#F6F5F1","scarlet":"#FF513B"});
  const intro=document.getElementById('intro'), scene=document.getElementById('scene');
  const settings=new URLSearchParams(location.search);
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');
  const speed=Math.max(.5,Math.min(3,Number(settings.get('speed'))||1));
  const preview=settings.get('preview')!=='0';
  if(settings.get('transparent')==='1')document.documentElement.setAttribute('data-clear','');
  function fit(){
    const ratio=innerWidth/Math.max(1,innerHeight);
    const w=Math.min(1920,Math.max(1180,1080*ratio));
    intro.setAttribute('viewBox',[(1920-w)/2,0,w,1080].join(' '));
  }
  fit();
  addEventListener('resize', fit, {passive:true});
  let raf=0, start=0, state='idle', resolve, timeout=0, last=-1, pending;
  function reset(){pending=new Promise(done=>{resolve=done})}
  reset();
  function draw(time){
    if(last!==time){scene.innerHTML=film.frame(time);last=time;}
  }
  function finish(reason){
    if(state==='done')return;
    state='done';
    cancelAnimationFrame(raf);clearTimeout(timeout);
    draw(film.duration);
    const detail={type:'zek:ready',reason};
    resolve(detail);
    window.dispatchEvent(new CustomEvent(detail.type,{detail}));
  }
  function frame(now){
    if(state!=='playing')return;
    const t=Math.max(0,(now-start)*.001*speed);
    if(t>=film.duration){finish('complete');return}
    if(t-last>=1/120)draw(t);
    raf=requestAnimationFrame(frame);
  }
  function play(auto=false){
    if(state==='playing')return pending;
    if(state==='done')reset();
    state='playing';
    if(reduced.matches&&auto){finish('reduced-motion');return pending}
    draw(0);start=performance.now();
    raf=requestAnimationFrame(frame);
    timeout=setTimeout(()=>finish('complete'),film.duration*1000/speed+85);
    return pending;
  }
  window.ZekIntro=Object.freeze({
    play:()=>play(),skip:()=>finish('skipped'),
    get state(){return state},get finished(){return pending},duration:film.duration/speed
  });
  function act(){
    if(state==='playing')finish('skipped');
    else if(preview)play();
  }
  addEventListener('keydown',e=>{
    if(e.repeat||e.altKey||e.ctrlKey||e.metaKey)return;
    if(e.key==='Escape')finish('skipped');
    if(e.code==='Space'||e.key==='Enter'){e.preventDefault();act()}
  });
  addEventListener('click',act);
  if(reduced.addEventListener)reduced.addEventListener('change',()=>{if(reduced.matches)finish('reduced-motion')});
  const ready=()=>{if(state==='idle'&&settings.get('manual')!=='1')play(true)};
  const back=document.getElementById('landscape');
  if(back.decode)Promise.race([back.decode().catch(()=>{}),new Promise(r=>setTimeout(r,140))]).then(ready);
  else ready();
  })();
  
