import {spawn,execFileSync} from 'node:child_process';
import {randomBytes} from 'node:crypto';
import {resolve} from 'node:path';
import dgram from 'node:dgram';
import assert from 'node:assert/strict';
import {setTimeout as wait} from 'node:timers/promises';
const compat=process.argv.includes('--compat');
const root=resolve(import.meta.dirname,compat?'../.local/embedded272':'../.local/dist272/easytier-windows-x86_64');
const binary=kind=>resolve(root,(compat?'laokuai':'easytier')+'-'+kind+'.exe');
const bench=process.argv.includes('--bench');
const direct=process.argv.includes('--direct');
const secret=process.env.LK_TEST_SECRET || randomBytes(18).toString('hex');
const foreign='lk-friends-v1', endpoint=process.env.LK_TEST_SECRET?'tcp://124.221.119.113:11015':null;
if(compat&&(direct||endpoint||bench))throw Error('Run --compat separately with a random local group');
const children=[];
function start(i,key=secret,peer){
 const rpc=29131+i;
 const args=['--bind-device','false','--secure-mode','true','--console-log-level','warn','--no-tun','--network-name',i?foreign:'lk-bootstrap','--hostname','LK-Probe-'+i,'--instance-name','LK-Probe-'+i,'--rpc-portal','127.0.0.1:'+rpc,'--disable-p2p','true','--stun-servers','--listeners','udp://127.0.0.1:'+(29031+i)];
 if(i)args.splice(-2,2,'--default-protocol','udp','--listeners','udp://127.0.0.1:0','--lazy-p2p','false');
 if(i)args.push('--private-mode','true','--ipv4','10.203.217.'+(210+i)+'/24','--dev-name','Laokuai-Friends','--peers',peer||endpoint||'udp://127.0.0.1:29031','--disable-relay-data','true');
 else args.push('--private-mode','true','--relay-network-whitelist',foreign,'--foreign-relay-bps-limit','375000','--instance-recv-bps-limit','375000');
 if(compat&&i===1)args.push('--disable-udp-hole-punching','true');
 if(compat&&i===2)args.splice(args.indexOf('--disable-p2p'),2);
 if((bench||direct||compat)&&i){
   if(i===1)args.push('--port-forward','udp://127.0.0.1:29601/10.203.217.212:29602');
 }
 const child=spawn(binary('core'),args,{cwd:root,env:{...process.env,ET_NETWORK_SECRET:key},windowsHide:true,stdio:['ignore','ignore','pipe']});
 children.push(child);
 let emitted=false;
 child.stderr.on('data',chunk=>{if(emitted||i!==1)return;
 const text=String(chunk);if(text.includes('reconnect_result=')){emitted=true;console.log('connector',text.match(/reconnect_result=(Ok|Err)[^\n]{0,135}/)?.[0]?.replaceAll(key,'***'))}});
 return (query='peer')=>JSON.parse(execFileSync(binary('cli'),['-p','127.0.0.1:'+rpc,'-o','json',query],{windowsHide:true,timeout:3000,stdio:['ignore','pipe','ignore']}));
}
try{
 if((bench||direct)&&endpoint||direct&&bench)throw Error('local checks must run separately');
 if(!endpoint){start(0);await wait(1200)}
 const a=start(1);
 let peer;
 if(direct){
   for(let i=0;i<15&&!peer;i++){
     await wait(250);
     try{peer=JSON.stringify(a('node')).match(/udp:\/\/127\.0\.0\.1:[1-9]\d*/)?.[0]}catch{}
   }
   assert.ok(peer,'ephemeral UDP listener not advertised');
 }
 const b=start(2,secret,peer),bad=start(3,randomBytes(18).toString('hex'),peer);
 let ok=false;
 for(let k=0;k<13;k++){
  await wait(1000);
  assert.ok(children.every(c=>c.exitCode===null),'core exited');
  let x,y,z;try{x=a();y=b();z=bad()}catch{continue}
  const match=(v,n)=>v.some(p=>p.hostname==='LK-Probe-'+(n-210)&&p.ipv4.startsWith('10.203.217.')&&(direct?p.cost==='p2p':p.cost.startsWith('relay')));
  if(k===0)console.log('latency, loss',x.map(p=>[p.lat_ms,p.loss_rate]));
  if(k%5===0)console.log('peer counts',x.length,y.length,z.length,x.map(p=>[p.hostname,p.ipv4,p.cost]));
  if(match(x,212)&&match(y,211)&&k>=4){
    assert.ok(z.length===1&&z[0].cost==='Local','wrong password not isolated');
    console.log('Passed:',direct?'UDP direct':'forced relay','on two clients and wrong password isolated',endpoint?'cloud':'local');
    ok=true;break;
  }
 }
 assert.ok(ok,'no expected path');
 if(direct||compat){
   const send=dgram.createSocket('udp4'),sink=dgram.createSocket('udp4');
   const packets=[64,512,1200].map(n=>randomBytes(n)),seen=new Set();
   sink.on('message',p=>{if(packets.some(q=>p.equals(q)))seen.add(p.length)});
   try{
     await new Promise((res,rej)=>{sink.once('error',rej);sink.bind(29602,'127.0.0.1',res)});
     for(let i=0;i<10&&seen.size<packets.length;i++){
       for(const packet of packets)send.send(packet,29601,'127.0.0.1');
       await wait(100);
     }
     assert.equal(seen.size,3,'UDP payload sizes');
     console.log('Passed:',compat?'pinned compatibility relay':'direct','UDP payloads',...seen);
   }finally{send.close();sink.close()}
 }
 if(bench){
   const send=dgram.createSocket('udp4'),sink=dgram.createSocket('udp4');
   let got=0;const packet=randomBytes(1000);
   sink.on('message',p=>{if(p.equals(packet))got+=p.length});
   try{
    await new Promise((res,rej)=>{sink.once('error',rej);sink.bind(29602,'127.0.0.1',res)});
    let count=0;
    const timer=setInterval(()=>{for(let i=0;i<12;i++){send.send(packet,29601,'127.0.0.1');count++}},5);
    try{
     await wait(2500);got=count=0;
     const begin=performance.now();await wait(6500);
     const elapsed=(performance.now()-begin)/1000;
     console.log('local UDP sent / received Bps',Math.round(count*1000/elapsed),Math.round(got/elapsed));
     assert.ok(count*1000/elapsed>425000&&got/elapsed>100000&&got/elapsed<390000);
    }finally{clearInterval(timer)}
   }finally{send.close();sink.close()}
 }
}finally{for(const child of children)child.kill()}
