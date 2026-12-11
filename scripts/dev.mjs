import { spawn } from 'node:child_process';
const children=[];
function start(cmd,args){const p=spawn(cmd,args,{stdio:'inherit',windowsHide:true});children.push(p);p.on('error',e=>{console.error(e.message);stop();});p.on('exit',code=>{if(code)stop(code);});return p;}
function stop(code=0){for(const p of children){if(p.pid){if(process.platform==='win32')spawn('taskkill',['/pid',String(p.pid),'/t','/f'],{stdio:'ignore',windowsHide:true});else p.kill();}}process.exitCode=code;}
process.on('SIGINT',()=>{stop();process.exit();});process.on('SIGTERM',()=>{stop();process.exit();});
start('cargo',['run','-p','vpn-server','--','--demo']);
console.log('Servicio de demostración en 127.0.0.1:8787. Interfaz en http://127.0.0.1:4200');
start(process.execPath,['node_modules/@angular/cli/bin/ng.js','serve','--host','127.0.0.1','--port','4200']);
