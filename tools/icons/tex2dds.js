// Convertit les textures .tex du jeu en .dds (premier niveau de detail seulement).
// node tex2dds.js <dossier de sortie> <fichiers .tex...>
const fs=require('fs'),path=require('path'),g=require('./gdeflate.js');const [,,outdir,...files]=process.argv;
let failed=0;
for(const f of files){try{
 const b=fs.readFileSync(f);if(b.toString('latin1',0,4)!='TEX\0')throw Error('pas une texture');
 const w=b.readUInt16LE(8),h=b.readUInt16LE(10),n=b[15]>>4,fmt=b.readUInt32LE(16),size=b.readUInt32LE(0x28+12),q=0x28+16*n,cs=b.readUInt32LE(q),co=b.readUInt32LE(q+4),d=q+8*n;
 const raw=b.subarray(d+co,d+co+cs),px=(raw[0]==4&&raw[1]==0xfb)?g.decode(raw,size):raw;
 const H=Buffer.alloc(148);H.write('DDS ',0);H.writeUInt32LE(124,4);H.writeUInt32LE(0x81007,8);H.writeUInt32LE(h,12);H.writeUInt32LE(w,16);H.writeUInt32LE(size,20);H.writeUInt32LE(32,76);H.writeUInt32LE(4,80);H.write('DX10',84);H.writeUInt32LE(0x1000,108);H.writeUInt32LE(fmt,128);H.writeUInt32LE(3,132);H.writeUInt32LE(1,140);
 fs.writeFileSync(path.join(outdir,path.basename(f).split('.')[0]+'.dds'),Buffer.concat([H,px]))}
 catch(e){failed++;console.error(path.basename(f)+' : '+e.message)}}
process.exit(failed?1:0);
