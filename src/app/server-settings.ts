import { Component, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Api } from './api.service';
import { message } from './contracts';
import { ServerSchema, ServerStatus } from './connection-contracts';
import { ConnectionSetup } from './connection-setup';

@Component({imports:[FormsModule,ConnectionSetup],template:`
<div class="page-heading"><div><div class="eyebrow">ADMINISTRACIÓN / RED LOCAL</div><h1>Servidor y conexión</h1><p>Un equipo central. La misma información para toda la mesa de atención.</p></div></div>
@if(api.user()?.role!=='admin'){<div class="notice error">Esta función requiere un administrador.</div>}@else{
  @if(error()){<div class="notice error" role="alert">{{error()}}</div>}
  @if(success()){<div class="notice success" role="status">{{success()}}</div>}
  <div class="network-overview"><div><span class="eyebrow">DÓNDE VIVEN LOS EXPEDIENTES</span><h2>La base de datos permanece<br>en el equipo central.</h2><p>Los demás equipos consultan y registran cambios a través de SIGES. Mantenga el equipo central encendido y el servicio iniciado.</p></div><ol><li><strong>Equipo central</strong><span>Servicio SIGES + base de datos</span></li><li><strong>Red local · HTTPS</strong><span>Conexión cifrada</span></li><li><strong>Equipos de atención</strong><span>Cada usuario con su propio rol</span></li></ol></div>
  <div class="network-grid">
    <section class="panel form-panel">
      <div class="connection-heading"><span class="step-number">01</span><div><h2>Servidor central</h2><p class="muted">Administre el servicio al que está conectado.</p></div></div>
      @if(loading()){<p role="status">Consultando configuración…</p>}
      @if(status();as s){
        <div class="server-state"><span class="badge" [attr.data-state]="s.active?'conforme':'pendiente'">{{s.active?'Acceso de red activo':'Acceso de red desactivado'}}</span><button type="button" class="text-button" (click)="load()" [disabled]="busy()">Actualizar</button></div>
        @if(s.error){<div class="notice error" role="alert">{{s.error}}</div>}
        <dl class="server-facts"><div><dt>Equipo que aloja el servicio</dt><dd>{{s.computer_name}}</dd></div><div><dt>Base de datos principal</dt><dd>{{s.database_path}}</dd></div></dl>
        <form ngNativeValidate (ngSubmit)="save()">
          <fieldset [disabled]="busy()"><legend class="sr-only">Acceso desde la red local</legend>
            <label class="checkbox-line"><input type="checkbox" name="enabled" [(ngModel)]="form.enabled"> Permitir conexiones de otros equipos</label>
            <label>Nombre o IP del equipo central<input name="hostname" [(ngModel)]="form.hostname" maxlength="253" required autocomplete="off" placeholder="equipo-central"></label>
            <label>Puerto HTTPS<input name="port" [(ngModel)]="form.port" type="number" min="1024" max="65535" step="1" required></label>
          </fieldset>
          <p class="form-hint">Use un nombre que resuelva en su red o una IP fija. Al cambiarlo, exporte el archivo actualizado e impórtelo en los clientes. El firewall de Windows debe permitir el puerto en la red local.</p>
          <button class="primary" [disabled]="busy()">{{busy()?'Guardando…':'Guardar configuración del servidor'}}</button>
        </form>
        @if(s.profile;as p){<div class="profile-export"><span class="eyebrow">PARA LOS DEMÁS EQUIPOS</span><strong>{{p.url}}</strong><p>Comparta este archivo con los usuarios que instalarán SIGES. Contiene solo la conexión y el certificado público.</p><button type="button" class="secondary" (click)="exportProfile()" [disabled]="busy()||!s.active">Exportar archivo de conexión</button><small>Certificado válido hasta {{s.certificate_expires_at.slice(0,10)}}.</small></div>}
      }@else if(!loading()){<button class="secondary" (click)="load()">Volver a consultar</button>}
    </section>
    <section class="panel form-panel"><app-connection-setup /></section>
  </div>
}
`})
export class ServerSettings {
  api=inject(Api);status=signal<ServerStatus|null>(null);loading=signal(false);busy=signal(false);error=signal('');success=signal('');form={enabled:false,hostname:'',port:8443};
  constructor(){if(this.api.user()?.role==='admin')void this.load();}
  assign(s:ServerStatus){this.status.set(s);this.form={enabled:s.enabled,hostname:s.hostname,port:s.port};}
  async load(){if(this.loading())return;this.loading.set(true);this.error.set('');try{this.assign(await this.api.request('GET','/api/admin/server',ServerSchema));}catch(e){this.error.set(message(e));}finally{this.loading.set(false);}}
  async save(){const s=this.status();if(!s||this.busy())return;this.busy.set(true);this.error.set('');this.success.set('');try{this.assign(await this.api.request('PUT','/api/admin/server',ServerSchema,{version:s.version,...this.form}));this.success.set('Configuración guardada. '+(this.form.enabled?'Exporte el archivo de conexión actualizado para los clientes.':'El acceso local del equipo central sigue disponible.'));}catch(e){this.error.set(message(e));}finally{this.busy.set(false);}}
  async exportProfile(){const p=this.status()?.profile;if(!p||this.busy())return;this.busy.set(true);this.error.set('');try{if(await this.api.saveProfile(p))this.success.set('Archivo de conexión exportado. Importe este archivo desde SIGES en cada equipo cliente.');}catch(e){this.error.set(message(e));}finally{this.busy.set(false);}}
}
