// Decodeur GDeflate (DEFLATE a 32 voies). Ecrit pour ce projet.
const LB=[3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,3],LE=[0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,16];
const DB=[],DE=[];for(let i=0,b=1;i<32;i++){const e=i<4?0:(i>>1)-1;DB.push(b);DE.push(e);b+=2**e}
const PERM=[16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
function table(lens){const cnt=new Array(16).fill(0);lens.forEach(l=>cnt[l]++);cnt[0]=0;let code=0;const next=[0];for(let i=1;i<16;i++){code=(code+cnt[i-1])<<1;next[i]=code}
 const t=new Uint16Array(32768);for(let s=0;s<lens.length;s++){const l=lens[s];if(!l)continue;let c=next[l]++,r=0;for(let i=0;i<l;i++)r|=((c>>i)&1)<<(l-1-i);for(let k=r;k<32768;k+=1<<l)t[k]=s<<4|l}return t}
function tile(src,out,base,size){
 let p=0;const lo=new Uint32Array(32),hi=new Uint32Array(32),n=new Int32Array(32);
 const word=()=>{if(p+4>src.length){p+=4;return 0}const v=src.readUInt32LE(p);p+=4;return v};
 const refill=i=>{if(n[i]<32){const w=word(),k=n[i];lo[i]|=k?w<<k:w;hi[i]=k?w>>>(32-k):0;n[i]+=32}};
 const eat=(i,k)=>{if(!k)return;lo[i]=(lo[i]>>>k)|(hi[i]<<(32-k));hi[i]>>>=k;n[i]-=k};
 const bits=(i,k)=>{const v=k?lo[i]&((1<<k)-1):0;eat(i,k);return v};
 const sym=(i,t)=>{const e=t[lo[i]&32767];if(!(e&15))throw Error('code invalide');eat(i,e&15);return e>>4};
 for(let i=0;i<32;i++)refill(i);
 let o=0,last=0;
 while(!last){
  last=bits(0,1);const type=bits(0,2);
  if(type==0){refill(0);let k=bits(0,16);refill(0);let i=0;while(k--){out[base+o++]=bits(i,8);refill(i);i=(i+1)&31}continue}
  if(type==3)throw Error('bloc invalide');
  let lens=[],nl=288;
  if(type==1){for(let i=0;i<288;i++)lens.push(i<144?8:i<256?9:i<280?7:8);for(let i=0;i<32;i++)lens.push(5);refill(0)}
  else{refill(0);nl=bits(0,5)+257;const nd=bits(0,5)+1,nc=bits(0,4)+4;refill(0);const cl=new Array(19).fill(0);for(let i=0;i<nc;i++){cl[PERM[i]]=bits(i&31,3);refill(i&31)}
   const ct=table(cl);let i=0;while(lens.length<nl+nd){const s=sym(i,ct);let r=1,v=s;if(s==16){r=3+bits(i,2);v=lens[lens.length-1]}else if(s==17){r=3+bits(i,3);v=0}else if(s==18){r=11+bits(i,7);v=0}while(r--)lens.push(v);refill(i);i=(i+1)&31}}
  const lt=table(lens.slice(0,nl)),dt=table(lens.slice(nl));
  const len=new Int32Array(32),pos=new Int32Array(32);
  const copy=i=>{const s=sym(i,dt),d=DB[s]+bits(i,DE[s]);let q=base+pos[i];if(d>pos[i])throw Error('distance');for(let k=0;k<len[i];k++,q++)out[q]=out[q-d];len[i]=0;refill(i)};
  const lit=i=>{const s=sym(i,lt);if(s<256){out[base+o++]=s}else if(s==256){refill(i);return true}else{const L=LB[s-257]+bits(i,LE[s-257]);pos[i]=o;len[i]=L;o+=L}if(o>size)throw Error('trop long '+o);refill(i);return false};
  let end=false;
  while(!end){
   // Une voie qui a une copie en attente la fait, les autres lisent un symbole. A la fin du bloc,
   // les copies restantes se font dans l'ordre, a partir de la voie suivante.
   let i=0;for(;i<32&&!end;i++){if(len[i])copy(i);else end=lit(i)}
   if(end)for(let k=0;k<32;k++){const j=(i+k)&31;if(len[j])copy(j)}
  }
 }
 if(o!=size)throw Error('taille '+o+' au lieu de '+size);
}
exports.decode=(b,size)=>{if(b[0]!=4||b[1]!=0xfb)throw Error('pas GDeflate');const nt=b.readUInt16LE(2),out=Buffer.alloc(size);const start=8+4*nt,off=[0];for(let i=1;i<nt;i++)off.push(b.readUInt32LE(8+4*i));const lastSize=b.readUInt32LE(8);
 for(let i=0;i<nt;i++){const s=start+off[i],e=i+1<nt?start+off[i+1]:s+lastSize;tile(b.subarray(s,e),out,i*65536,Math.min(65536,size-i*65536))}return out};
