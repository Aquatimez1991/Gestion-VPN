import { Injectable, signal } from '@angular/core';
import { z } from 'zod';
import { User, UserSchema, OkSchema } from './contracts';
import { Profile, ProfileSchema, ConnectionInfoSchema, ProbeSchema } from './connection-contracts';

@Injectable({providedIn:'root'})
export class Api {
  readonly user=signal<User|null>(null);
  readonly demo=signal(false);
  readonly sessionMessage=signal('');
  private token:string|null=null;
  readonly desktop='__TAURI_INTERNALS__' in window;
  async native<T>(command:string,schema:z.ZodType<T>,args?:Record<string,unknown>):Promise<T>{
    if(!this.desktop)throw new Error('Abra SIGES de escritorio para configurar la conexión de este equipo.');
    try{const {invoke}=await import('@tauri-apps/api/core');return schema.parse(await invoke(command,args));}
    catch(e){throw new Error(typeof e==='string'?e:'No se pudo completar la configuración de conexión.');}
  }
  connectionInfo(){return this.native('connection_info',ConnectionInfoSchema);}
  readProfile(){return this.native('read_connection_profile',ProfileSchema.nullable());}
  testConnection(profile:Profile){return this.native('check_connection',ProbeSchema,{profile});}
  async configureConnection(profile:Profile,username:string,password:string){
    const result=await this.native('configure_connection',ConnectionInfoSchema,{profile,username,password});
    this.token=null;this.user.set(null);this.demo.set(false);this.sessionMessage.set('Conexión guardada. Inicie sesión en el servidor seleccionado.');
    await this.health().catch(()=>{});return result;
  }
  async saveProfile(profile:Profile){
    if(this.desktop)return this.native('save_connection_profile',z.boolean(),{profile});
    const url=URL.createObjectURL(new Blob([JSON.stringify(ProfileSchema.parse(profile),null,2)],{type:'application/json'}));
    const a=document.createElement('a');a.href=url;a.download='SIGES-conexion.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);return true;
  }
  async request<T>(method:string,path:string,schema:z.ZodType<T>,body?:unknown):Promise<T> {
    let status:number;let data:unknown;
    try {
      if(this.desktop){
        const {invoke}=await import('@tauri-apps/api/core');
        const reply=await invoke<{status:number;body:unknown}>('api_request',{method,path,body:body??null});status=reply.status;data=reply.body;
      } else {
        const response=await fetch(path,{method,headers:{'Content-Type':'application/json',...(this.token?{Authorization:`Bearer ${this.token}`}:{})},...(body?{body:JSON.stringify(body)}:{}),signal:AbortSignal.timeout(20000),credentials:'omit'});
        status=response.status;data=await response.json().catch(()=>({message:'El servicio devolvió una respuesta no válida.'}));
      }
    } catch(error){throw new Error(typeof error==='string'?error:'No se pudo conectar con el servicio. Compruebe que está iniciado y vuelva a intentarlo.');}
    if(status>=400){
      if(status===401&&path!='/api/login'){this.token=null;this.user.set(null);this.sessionMessage.set('La sesión expiró. Inicie sesión nuevamente.');}
      const result=z.object({message:z.string()}).safeParse(data);throw new Error(result.success?result.data.message:`No se pudo completar la operación (${status}).`);
    }
    const parsed=schema.safeParse(data);
    if(!parsed.success)throw new Error('La versión del servicio no es compatible con esta pantalla.');
    return parsed.data;
  }
  async health(){const result=await this.request('GET','/api/health',z.object({api_version:z.literal(1),demo:z.boolean()}));this.demo.set(result.demo);}
  async login(username:string,password:string){
    const result=await this.request('POST','/api/login',z.object({user:UserSchema,token:z.string().optional(),expires_at:z.string()}),{username,password});
    this.token=result.token??null;this.user.set(result.user);this.sessionMessage.set('');
  }
  async logout(){try{await this.request('POST','/api/logout',OkSchema);}finally{this.token=null;this.user.set(null);}}
  async saveCsv(filename:string,csv:string):Promise<boolean>{
    if(this.desktop){const {invoke}=await import('@tauri-apps/api/core');return invoke<boolean>('save_export',{filename,csv});}
    const url=URL.createObjectURL(new Blob([csv],{type:'text/csv;charset=utf-8'}));const a=document.createElement('a');a.href=url;a.download=filename;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);return true;
  }
  canEdit(){return ['admin','analyst'].includes(this.user()?.role??'');}
  canReport(){return ['admin','supervisor'].includes(this.user()?.role??'');}
}
