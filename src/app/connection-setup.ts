import { Component, inject, output, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Api } from './api.service';
import { Profile } from './connection-contracts';
import { message } from './contracts';

@Component({selector:'app-connection-setup',imports:[FormsModule],template:`
<div class="connection-heading"><span class="step-number">02</span><div><h2>Conexión de este equipo</h2><p class="muted">Elija el servidor que utilizará esta instalación de SIGES.</p></div></div>
@if(!api.desktop){<div class="notice">Esta opción se utiliza desde la aplicación de escritorio. Abra SIGES para importar el archivo de conexión del servidor.</div>}@else{
  <p class="connection-current">Conexión actual <strong>{{current()||'Consultando…'}}</strong></p>
  @if(error()){<div class="notice error" role="alert">{{error()}}</div>}
  @if(success()){<div class="notice success" role="status">{{success()}}</div>}
  <p class="muted">Importe el archivo <strong>SIGES-conexion.json</strong> que exportó el administrador desde el equipo central. Incluye la dirección y el certificado público.</p>
  <button type="button" class="secondary" (click)="importProfile()" [disabled]="busy()">Importar archivo de conexión</button>
  @if(profile();as p){
    <form ngNativeValidate class="connection-form" (ngSubmit)="save()">
      <label>Dirección del servidor<input name="serverUrl" type="url" [(ngModel)]="url" (ngModelChange)="success.set('')" required maxlength="2048" placeholder="https://equipo-central:8443"></label>
      <p class="form-hint">Si cambió el nombre o la IP del servidor, importe su nuevo archivo para actualizar también el certificado.</p>
      <details class="certificate-details"><summary>Identidad del servidor</summary><p>Instancia: <code>{{p.instance_id}}</code></p><p>Huella SHA-256: <code>{{p.fingerprint}}</code></p></details>
      <button type="button" class="secondary" (click)="test()" [disabled]="busy()">Probar conexión HTTPS</button>
      <fieldset [disabled]="busy()"><legend>Autorizar el cambio</legend><p class="form-hint">Ingrese una cuenta Administrador del servidor de destino. La contraseña se usa para esta comprobación y no se guarda.</p>
        <label>Usuario administrador<input name="connectionUsername" [(ngModel)]="username" autocomplete="username" required maxlength="80"></label>
        <label>Contraseña del administrador<input name="connectionPassword" [(ngModel)]="password" type="password" autocomplete="current-password" required maxlength="128"></label>
      </fieldset>
      <p class="form-hint">Al guardar, se cerrará la sesión actual. Los expedientes permanecen en su servidor; este cambio no mueve la base de datos.</p>
      <button class="primary" [disabled]="busy()">{{busy()?'Comprobando…':'Guardar conexión y volver al acceso'}}</button>
    </form>
  }
}
`})
export class ConnectionSetup {
  api=inject(Api);saved=output<void>();profile=signal<Profile|null>(null);current=signal('');busy=signal(false);error=signal('');success=signal('');url='';username='';password='';
  constructor(){if(this.api.desktop)void this.api.connectionInfo().then(v=>this.current.set(v.url)).catch(e=>this.error.set(message(e)));}
  async importProfile(){if(this.busy())return;this.busy.set(true);this.error.set('');this.success.set('');try{const p=await this.api.readProfile();if(p){this.profile.set(p);this.url=p.url;this.password='';}}catch(e){this.error.set(message(e));}finally{this.busy.set(false);}}
  candidate(){const p=this.profile();if(!p)throw new Error('Importe el archivo del servidor.');return {...p,url:this.url.trim()};}
  async test(){if(this.busy())return;this.busy.set(true);this.error.set('');this.success.set('');try{const v=await this.api.testConnection(this.candidate());this.success.set('Servidor disponible por HTTPS. '+(v.demo?'Contiene datos ficticios de demostración.':'Servidor operativo.'));}catch(e){this.error.set(message(e));}finally{this.busy.set(false);}}
  async save(){if(this.busy())return;this.busy.set(true);this.error.set('');this.success.set('');try{await this.api.configureConnection(this.candidate(),this.username,this.password);this.saved.emit();}catch(e){this.error.set(message(e));}finally{this.password='';this.busy.set(false);}}
}
