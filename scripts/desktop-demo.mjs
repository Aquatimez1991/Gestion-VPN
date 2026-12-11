import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, openSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
const root=fileURLToPath(new URL('../',import.meta.url));
const profile=existsSync(path.join(root,'target/release/gestion-vpn.exe'))?'release':'debug';
const desktop=path.join(root,`target/${profile}/gestion-vpn.exe`);
const server=['release','debug'].map(p=>path.join(root,`target/${p}/vpn-server.exe`)).find(existsSync);
if(!existsSync(desktop)||!server){console.error('Compile primero: npm.cmd run desktop:build -- --debug y cargo build -p vpn-server');process.exit(1);}
let ownedServer;
async function health(){try{const r=await fetch('http://127.0.0.1:8787/api/health',{signal:AbortSignal.timeout(1200)});return await r.json();}catch{return null;}}
try{
  let state=await health();
  if(state && state.demo!==true)throw new Error('El puerto 8787 está ocupado por un servicio ajeno a la demostración. No se conectará el cliente.');
  if(!state){
    const runtime=path.join(root,'.runtime');mkdirSync(runtime,{recursive:true});
    const out=openSync(path.join(runtime,'demo-server.log'),'a');
    ownedServer=spawn(server,['--demo'],{cwd:root,env:{...process.env,VPN_DB:path.join(runtime,'demo.sqlite'),VPN_PORT:'8787'},windowsHide:true,stdio:['ignore',out,out]});
    ownedServer.on('error',e=>console.error(e.message));
    for(let i=0;i<60&&!state;i++){await new Promise(resolve=>setTimeout(resolve,500));state=await health();if(ownedServer.exitCode!==null)break;}
    if(!state||state.demo!==true)throw new Error('No se inició el servicio. Revise .runtime/demo-server.log');
  }
  console.log('SIGES · demostración. Usuario: analista. Contraseña: Demo-Vpn-2026!');
  const app=spawn(desktop,[],{cwd:root,env:{...process.env,VPN_API_URL:'http://127.0.0.1:8787',SIGES_CONFIG_PATH:path.join(root,'.runtime','demo-connection.json')},stdio:'inherit',windowsHide:true});
  await new Promise((resolve,reject)=>{app.on('exit',resolve);app.on('error',reject);});
}catch(e){console.error(e.message);process.exitCode=1;}finally{ownedServer?.kill();}
