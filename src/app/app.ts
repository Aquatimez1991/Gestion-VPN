import { Component, inject, signal } from '@angular/core';
import { Router, NavigationEnd, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { filter } from 'rxjs';
import { FormsModule } from '@angular/forms';
import { Api } from './api.service';
import { roles, message } from './contracts';
import { Icon } from './ui';
import { ConnectionSetup } from './connection-setup';

@Component({selector:'app-root',imports:[RouterLink,RouterLinkActive,RouterOutlet,FormsModule,Icon,ConnectionSetup],template:`
@if(api.user(); as user){
  <a class="skip-link" href="#main">Ir al contenido</a>
  <div class="workspace">
    <aside class="sidebar" aria-label="Navegación principal">
      <a class="brand" routerLink="/requests" aria-label="SIGES, expedientes"><span class="brand-mark"><app-icon name="mark" /></span><span>SIGES<small>GESTIÓN DE SOLICITUDES VPN</small></span></a>
      <div class="workspace-label"><span class="workspace-dot"></span> Mesa de atención</div>
      <nav>
        <div class="nav-label">OPERACIÓN</div>
        <a routerLink="/requests" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="inbox" /> Expedientes</a>
        @if(api.canReport()){
          <a routerLink="/reports" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="chart" /> Supervisión</a>
          <a routerLink="/audit" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="history" /> Auditoría</a>
        }
        @if(user.role==='admin'){
          <div class="nav-label">CONFIGURACIÓN</div>
          <a routerLink="/users" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="users" /> Usuarios y roles</a>
          <a routerLink="/criteria" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="checklist" /> Criterios documentales</a>
          <a routerLink="/server" routerLinkActive="active" ariaCurrentWhenActive="page"><app-icon name="server" /> Servidor y conexión</a>
        }
      </nav>
      <div class="sidebar-foot">
        <div class="workspace-edition">SIGES <span>01 / ESCRITORIO</span></div>
        <div class="user"><span class="avatar">{{initials(user.name)}}</span><span class="user-identity"><strong>{{user.name}}</strong><small>{{roles[user.role]}}</small></span></div>
        <button class="text-button logout" (click)="logout()"><app-icon name="logout" /> Cerrar sesión</button>
      </div>
    </aside>
    <div class="main-column">
      <header class="topbar"><div class="breadcrumb"><span>Área de ciberseguridad</span><span aria-hidden="true">/</span><strong>{{section()}}</strong></div>@if(api.demo()){<span class="demo-tag"><span></span> DEMOSTRACIÓN <small>Datos ficticios</small></span>}</header>
      <main id="main" tabindex="-1"><router-outlet /></main>
      <footer class="app-footer"><span>SIGES <span class="footer-divider">/</span> Seguimiento administrativo</span><span>@if(api.demo()){Sin conexión con sistemas institucionales <span class="footer-divider">·</span> }Hora de Lima, Perú</span></footer>
    </div>
  </div>
} @else if(configuring()){
  <div class="connection-access"><a class="brand" href="/" (click)="$event.preventDefault();configuring.set(false)"><span class="brand-mark"><app-icon name="mark" /></span><span>SIGES<small>GESTIÓN DE SOLICITUDES VPN</small></span></a><section class="panel form-panel"><button type="button" class="text-button back-to-login" (click)="configuring.set(false)">← Volver al inicio de sesión</button><app-connection-setup (saved)="connectionSaved()" /></section><p class="muted">La conexión solo se guarda tras validar una cuenta Administrador del servidor de destino.</p></div>
} @else {
  <div class="login-shell">
    <section class="login-story">
      <div class="brand"><span class="brand-mark"><app-icon name="mark" /></span><span>SIGES<small>GESTIÓN DE SOLICITUDES VPN</small></span></div>
      <div class="story-copy"><div class="eyebrow">MESA DE ATENCIÓN / VPN</div><h1>Cada solicitud.<br><em>Todo su recorrido.</em></h1><p>Una mesa de trabajo para registrar, revisar y dar continuidad a las solicitudes de acceso.</p>
        <div class="process-map" aria-label="Flujo de atención: recepción, revisión, seguimiento y cierre"><div class="process-caption">EL RECORRIDO DE UN EXPEDIENTE <app-icon name="arrow" /></div><ol><li><span>01</span><strong>Recepción</strong><small>El punto de partida</small></li><li><span>02</span><strong>Revisión</strong><small>Documentación y conformidad</small></li><li><span>03</span><strong>Seguimiento</strong><small>Responsables y actuaciones</small></li><li><span>04</span><strong>Cierre</strong><small>Resultado y evidencia</small></li></ol></div>
      </div>
      <div class="story-foot"><span>ESTADO ACTUAL + HISTORIAL</span><span>Un registro, toda la trazabilidad.</span></div>
    </section>
    <section class="login-form"><div class="login-edition">APLICACIÓN DE ESCRITORIO <span>SIGES / 01</span></div><form ngNativeValidate (ngSubmit)="login()"><span class="login-symbol"><app-icon name="lock" /></span><div class="eyebrow">ACCESO AL ESPACIO DE TRABAJO</div><h2>Iniciar sesión</h2><p class="muted">Ingrese con su cuenta para continuar la atención.</p>
      @if(error()||api.sessionMessage()){<div class="notice error" role="alert">{{error()||api.sessionMessage()}}</div>}
      <label>Usuario<input name="username" [(ngModel)]="username" required autocomplete="username" maxlength="80" placeholder="Su identificador de usuario"></label>
      <label>Contraseña<input name="password" [(ngModel)]="password" required type="password" autocomplete="current-password" maxlength="128" placeholder="Ingrese su contraseña"></label>
      <button class="primary full" [disabled]="busy()">{{busy()?'Validando acceso…':'Entrar al espacio de trabajo'}} <app-icon name="arrow" /></button>
      <p class="form-hint">El administrador de la aplicación asigna su perfil de acceso.</p>
      @if(api.desktop){<button type="button" class="text-button connection-link" (click)="configuring.set(true)"><app-icon name="server" /> Configurar conexión de este equipo</button>}
      @if(api.demo()){<div class="demo-login"><div><span class="demo-pill">DEMO</span><strong>Explore con datos ficticios</strong></div><p>Usuario <code>analista</code> · Contraseña <code>Demo-Vpn-2026!</code></p><details><summary>Otros perfiles disponibles</summary><p><code>tecnico</code>, <code>supervisor</code> y <code>admin</code>. Utilizan la misma contraseña de demostración.</p></details></div>}
    </form><div class="login-footer">Seguimiento administrativo de solicitudes VPN.</div></section>
  </div>
}`})
export class App {
  api=inject(Api);roles=roles;username='';password='';busy=signal(false);error=signal('');section=signal('Expedientes');configuring=signal(false);
  constructor(){
    const router=inject(Router);this.setSection(router.url);
    router.events.pipe(filter(event=>event instanceof NavigationEnd),takeUntilDestroyed()).subscribe(event=>{this.setSection(event.urlAfterRedirects);requestAnimationFrame(()=>{window.scrollTo({top:0,left:0,behavior:'instant'});document.getElementById('main')?.focus({preventScroll:true});});});
    void this.api.health().catch(e=>this.error.set(message(e)));
  }
  setSection(url:string){this.section.set(url.startsWith('/server')?'Servidor y conexión':url.startsWith('/reports')?'Supervisión':url.startsWith('/audit')?'Auditoría':url.startsWith('/users')?'Usuarios y roles':url.startsWith('/criteria')?'Criterios documentales':'Expedientes');}
  connectionSaved(){this.configuring.set(false);this.error.set('');this.password='';}
  initials(name:string){return name.trim().split(/\s+/).slice(0,2).map(part=>part.charAt(0)).join('').toUpperCase();}
  async login(){if(this.busy())return;this.busy.set(true);this.error.set('');try{await this.api.health();await this.api.login(this.username,this.password);this.password='';}catch(e){this.error.set(message(e));}finally{this.busy.set(false);}}
  async logout(){try{await this.api.logout();}catch(e){this.error.set(message(e));}}
}
