import { Component, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { KeyValuePipe } from '@angular/common';
import { Router, RouterLink } from '@angular/router';
import { Api } from './api.service';
import { Icon } from './ui';
import { CaseSchema, channels, kinds, localDateTime, message } from './contracts';
@Component({imports:[FormsModule,RouterLink,KeyValuePipe,Icon],template:`
  <a class="back-link" routerLink="/requests"><app-icon name="back" /> Volver a expedientes</a><div class="page-heading"><div><div class="eyebrow">REGISTRO DE RECEPCIÓN</div><h1>Nueva solicitud</h1><p>El sistema asignará un identificador único al guardar el expediente.</p></div></div>
  @if(!api.canEdit()){<div class="notice error">Su rol solo permite consultar los expedientes.</div>}@else{
  <div class="entry-layout"><form ngNativeValidate class="panel form-panel" (ngSubmit)="save()"><div class="section-heading"><span class="step-number">01</span><div><h2>Datos de la solicitud</h2><p>Todos los campos son obligatorios.</p></div></div>
    @if(error()){<div class="notice error" role="alert">{{error()}}</div>}
    <div class="form-grid"><label>Tipo de trámite<select name="kind" [(ngModel)]="form.kind" required>@for(k of kinds|keyvalue;track k.key){<option [value]="k.key">{{k.value}}</option>}</select></label><label>Canal de recepción<select name="channel" [(ngModel)]="form.channel" required>@for(c of channels|keyvalue;track c.key){<option [value]="c.key">{{c.value}}</option>}</select></label><label>Fecha y hora de recepción <small>(hora de este equipo)</small><input name="received_at" type="datetime-local" [(ngModel)]="form.received_at" required></label><label>Área del beneficiario<input name="department" [(ngModel)]="form.department" maxlength="150" required placeholder="Ej. Oficina de Administración"></label><label>Beneficiario<input name="beneficiary" [(ngModel)]="form.beneficiary" maxlength="150" required placeholder="Nombre completo"></label><label>Solicitante<input name="requester" [(ngModel)]="form.requester" maxlength="150" required placeholder="Quien presenta el requerimiento"></label></div>
    <div class="section-heading separated"><span class="step-number">02</span><div><h2>Referencia documental</h2><p>El PDF permanece en el repositorio institucional aprobado.</p></div></div>
    <label>Ubicación o referencia del documento<textarea name="document_ref" [(ngModel)]="form.document_ref" maxlength="1000" required rows="3" placeholder="Referencia del expediente o ruta del repositorio aprobado"></textarea></label><p class="form-hint">Registre únicamente información necesaria para el seguimiento. No ingrese contraseñas ni códigos de acceso VPN.</p>
    <div class="form-actions"><a class="secondary button" routerLink="/requests">Cancelar</a><button class="primary" [disabled]="saving()">{{saving()?'Registrando…':'Registrar solicitud'}} <app-icon name="arrow" /></button></div>
  </form><aside class="entry-note"><div class="eyebrow">ANTES DE REGISTRAR</div><h2>El inicio de la trazabilidad</h2><p>El registro deja constancia de la recepción. La revisión documental se realiza después, dentro del expediente.</p><ol><li><strong>Identifique la solicitud</strong>Beneficiario, solicitante y canal de origen.</li><li><strong>Ubique los documentos</strong>Registre la referencia del repositorio aprobado.</li><li><strong>Continúe con la revisión</strong>Al guardar podrá consultar los criterios del trámite.</li></ol><p class="reference-note">Los documentos permanecen en su repositorio. Aquí se conserva su referencia y el historial de atención.</p></aside></div>}
`})
export class NewRequest {
  api=inject(Api);router=inject(Router);kinds=kinds;channels=channels;saving=signal(false);error=signal('');
  form={kind:'alta',channel:'correo',received_at:localDateTime(),department:'',beneficiary:'',requester:'',document_ref:''};
  async save(){if(this.saving())return;this.saving.set(true);this.error.set('');try{const result=await this.api.request('POST','/api/requests',CaseSchema,{...this.form,received_at:new Date(this.form.received_at).toISOString()});await this.router.navigate(['/requests',result.id]);}catch(e){this.error.set(message(e));}finally{this.saving.set(false);}}
}
