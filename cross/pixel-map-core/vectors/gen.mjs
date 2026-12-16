import { buildSacnPacket } from "<lighting-nodes checkout>/packages/output/src/sacn.ts";
import { buildArtDmx } from "<lighting-nodes checkout>/packages/output/src/artnet.ts";
const cid = Uint8Array.from({length:16},(_,i)=>i+1);
const hex = u => [...u].map(b=>b.toString(16).padStart(2,"0")).join("");
const mk = n => Array.from({length:n},(_,i)=>(i*7+3)&0xff);
const cases=[];
for (const [universe,n,seq,pri,name] of [[1,3,0,100,"lighting-nodes"],[2,512,255,100,"lighting-nodes"],[63999,10,7,150,"abc"],[257,1,300,100,"x".repeat(70)]]) {
  const slots=mk(n);
  cases.push({kind:"sacn",universe,sequence:seq,priority:pri,name,cid:hex(cid),slots,hex:hex(buildSacnPacket({universe,sequence:seq,slots,cid,sourceName:name,priority:pri}))});
}
for (const [universe,n,seq] of [[0,4,0],[0x0102,3,9],[32767,512,256],[5,1,1]]) {
  const slots=mk(n);
  cases.push({kind:"artnet",universe,sequence:seq,slots,hex:hex(buildArtDmx({universe,sequence:seq,slots}))});
}
console.log(JSON.stringify({note:"generated from lighting-nodes packages/output (TypeScript) by tools; see PR",cases}));
