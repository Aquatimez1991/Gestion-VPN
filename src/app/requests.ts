import { Component, inject, signal } from '@angular/core';
import { DatePipe, KeyValuePipe } from '@angular/common';
import { FormsModule } from '@angular/forms';
import { RouterLink } from '@angular/router';
import { Api } from './api.service';
import { Case, CaseListSchema, Summary, SummarySchema, channels, kinds, statuses, actions, message } from './contracts';
import { StatusBadge, Icon } from './ui';
import { z } from 'zod';
@Component({imports:[DatePipe,KeyValuePipe,FormsModule,RouterLink,StatusBadge,Icon],template:`
  <div class="page-heading"><div><div class="eyebrow">OPERACIÓN / BANDEJA DE TRABAJO</div><h1>Expedientes<span class="heading-period">.</span></h1><p>Cada solicitud, su estado y el siguiente paso.</p></div>@if(api.canEdit()){<a class="primary button" routerLink="/requests/new"><app-icon name="plus" /> Nueva solicitud</a>}</div>
  @if(summary(); as s){
    <div class="queue-overview"><div><strong>{{s.total}}</strong><span>expedientes en su ámbito <span class="overview-divider">/</span> <b>{{s.total-(s.counts['cerrado']||0)}}</b> abiertos</span></div><span class="attention-note" [class.has-overdue]="s.overdue>0"><app-icon name="clock" /><span><strong>{{s.overdue}}</strong> {{s.overdue===1?'acción con fecha vencida':'acciones con fecha vencida'}}</span></span></div>
  }
  <section class="panel queue-panel" aria-label="Bandeja de expedientes">
    <div class="status-tabs" role="group" aria-label="Filtrar por estado">
      <button type="button" [class.selected]="filters.status===''" [attr.aria-pressed]="filters.status===''" (click)="selectStatus('')">Todos @if(summary();as s){<span>{{s.total}}</span>}</button>
      @for(state of stateOrder;track state){<button type="button" [class.selected]="filters.status===state" [attr.aria-pressed]="filters.status===state" (click)="selectStatus(state)">{{statuses[state]}} @if(summary();as s){<span>{{s.counts[state]||0}}</span>}</button>}
    </div>
    <form ngNativeValidate class="filters" (ngSubmit)="search()">
      <label class="search-field"><span class="sr-only">Buscar expedientes</span><app-icon name="search" /><input [(ngModel)]="filters.q" name="q" placeholder="ID, beneficiario, solicitante o área" maxlength="200"></label>
      <label class="kind-filter"><span class="sr-only">Tipo de trámite</span><select name="kind" [(ngModel)]="filters.kind"><option value="">Todos los trámites</option>@for(k of kinds|keyvalue;track k.key){<option [value]="k.key">{{k.value}}</option>}</select></label>
      <button class="secondary" [disabled]="loading()">Buscar</button><button class="text-button filter-toggle" type="button" (click)="advanced.set(!advanced())" [attr.aria-expanded]="advanced()"><app-icon name="filter" /> Más filtros</button>
      @if(advanced()){<div class="filter-extra"><label>Canal de recepción<select name="channel" [(ngModel)]="filters.channel"><option value="">Todos los canales</option>@for(c of channels|keyvalue;track c.key){<option [value]="c.key">{{c.value}}</option>}</select></label><label>Recepción desde<input name="from" [(ngModel)]="filters.from" type="date"></label><label>Recepción hasta<input name="to" [(ngModel)]="filters.to" type="date"></label></div>}
    </form>
    <div class="table-toolbar"><div role="status">@if(!error()){<span><strong>{{total()}}</strong> resultados</span>}@else{<span>Consulta no disponible</span>}@if(hasFilters()){<button class="text-button clear-filters" (click)="clear()"><app-icon name="close" /> Limpiar filtros</button>}</div><div>@if(api.canReport()){<button class="text-button" (click)="exportCsv()" [disabled]="exporting()"><app-icon name="download" /> {{exporting()?'Preparando…':'Exportar CSV'}}</button>}<button class="text-button" (click)="load()" [disabled]="loading()"><app-icon name="refresh" /> Actualizar</button></div></div>
    @if(error()){<div class="notice error" role="alert">{{error()}}</div>}
    @if(notice()){<div class="notice success" role="status">{{notice()}}</div>}
    @if(loading()){<div class="empty" role="status"><app-icon name="refresh" /><h2>Consultando expedientes</h2><p>Preparando su bandeja de trabajo…</p></div>}
    @else if(error()){<div class="empty"><app-icon name="inbox" /><h2>No pudimos cargar la bandeja</h2><p>Compruebe la conexión y pulse Actualizar para volver a intentarlo.</p></div>}
    @else if(items().length){<div class="table-scroll" tabindex="0" role="region" aria-label="Tabla de expedientes"><table class="case-table"><thead><tr><th>Expediente / recepción</th><th>Beneficiario / solicitante</th><th>Trámite / canal</th><th>Estado actual</th><th>Última actuación</th><th><span class="sr-only">Abrir expediente</span></th></tr></thead><tbody>@for(c of items();track c.id){<tr><td><a class="case-link" [routerLink]="['/requests',c.id]">{{c.code}}</a><small class="mono">{{c.received_at|date:'dd MMM yyyy':'-0500'}}</small></td><td><strong>{{c.beneficiary}}</strong><small>{{c.requester}}</small></td><td><span class="kind-name">{{kinds[c.kind]}}</span><small>{{channels[c.channel]}}</small></td><td><status-badge [value]="c.status" /></td><td><span class="last-action">{{actions[c.last_action]||c.last_action}}</span><small>{{c.updated_at|date:'dd MMM, HH:mm':'-0500'}} <span aria-hidden="true">·</span> {{c.assigned_name||'Sin técnico asignado'}}</small></td><td><a class="row-arrow" [routerLink]="['/requests',c.id]" [attr.aria-label]="'Abrir '+c.code"><app-icon name="arrow" /></a></td></tr>}</tbody></table></div>}
    @else{<div class="empty"><app-icon name="search" /><h2>{{hasFilters()?'Ningún expediente coincide':'Todavía no hay expedientes'}}</h2><p>{{hasFilters()?'Ajuste la búsqueda o limpie los filtros para volver a la bandeja.':'Las solicitudes registradas aparecerán en este espacio.'}}</p>@if(hasFilters()){<button class="secondary" (click)="clear()">Ver todos los expedientes</button>}</div>}
    <div class="pagination"><span>Página <strong>{{page()}}</strong> de {{pages()}} <span class="pagination-scope">· Recuentos por estado de todo su ámbito</span></span><div><button class="secondary" (click)="changePage(-1)" [disabled]="page()<=1||loading()"><app-icon name="back" /> Anterior</button><button class="secondary" (click)="changePage(1)" [disabled]="page()>=pages()||loading()">Siguiente <app-icon name="arrow" /></button></div></div>
  </section>
`})
export class Requests {
  api=inject(Api);statuses=statuses;kinds=kinds;channels=channels;actions=actions;
  stateOrder: (keyof typeof statuses)[]=['recibido','observado','conforme','derivado','pendiente','reprogramado','cerrado'];
  items=signal<Case[]>([]);summary=signal<Summary|null>(null);total=signal(0);page=signal(1);loading=signal(true);error=signal('');notice=signal('');advanced=signal(false);exporting=signal(false);
  filters={q:'',status:'',kind:'',channel:'',from:'',to:''};private sequence=0;
  constructor(){void this.load();}
  pages(){return Math.max(1,Math.ceil(this.total()/20));}
  query(){const p=new URLSearchParams();for(const [k,v]of Object.entries(this.filters)){if(v)p.set(k,v);}return p;}
  hasFilters(){return Object.values(this.filters).some(Boolean);}
  selectStatus(status:string){this.filters.status=status;this.search();}
  search(){this.page.set(1);void this.load();}
  clear(){this.filters={q:'',status:'',kind:'',channel:'',from:'',to:''};this.search();}
  changePage(delta:number){this.page.update(v=>v+delta);void this.load();}
  async load(){const seq=++this.sequence;this.loading.set(true);this.error.set('');const p=this.query();p.set('page',String(this.page()));try{const [list,summary]=await Promise.all([this.api.request('GET','/api/requests?'+p,CaseListSchema),this.api.request('GET','/api/summary',SummarySchema)]);if(seq!==this.sequence)return;this.items.set(list.items);this.total.set(list.total);this.summary.set(summary);}catch(e){if(seq===this.sequence){this.items.set([]);this.summary.set(null);this.error.set(message(e));}}finally{if(seq===this.sequence)this.loading.set(false);}}
  async exportCsv(){this.exporting.set(true);this.error.set('');try{const result=await this.api.request('GET','/api/export?'+this.query(),z.object({filename:z.string(),csv:z.string(),rows:z.number()}));const saved=await this.api.saveCsv(result.filename,result.csv);this.notice.set(saved?'Exportación preparada: '+result.rows+' expedientes.':'Exportación cancelada.');}catch(e){this.error.set(message(e));}finally{this.exporting.set(false);}}
}
