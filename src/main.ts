import { bootstrapApplication } from '@angular/platform-browser';
import { provideRouter } from '@angular/router';
import { LOCALE_ID } from '@angular/core';
import { registerLocaleData } from '@angular/common';
import localeEs from '@angular/common/locales/es';
import { App } from './app/app';
registerLocaleData(localeEs);
bootstrapApplication(App,{providers:[{provide:LOCALE_ID,useValue:'es-PE'},provideRouter([
  {path:'requests',loadComponent:()=>import('./app/requests').then(m=>m.Requests)},
  {path:'requests/new',loadComponent:()=>import('./app/new-request').then(m=>m.NewRequest)},
  {path:'requests/:id',loadComponent:()=>import('./app/detail').then(m=>m.CaseDetail)},
  {path:'reports',loadComponent:()=>import('./app/reports').then(m=>m.Reports)},
  {path:'users',loadComponent:()=>import('./app/admin').then(m=>m.Users)},
  {path:'criteria',loadComponent:()=>import('./app/admin').then(m=>m.Criteria)},
  {path:'server',loadComponent:()=>import('./app/server-settings').then(m=>m.ServerSettings)},
  {path:'audit',loadComponent:()=>import('./app/reports').then(m=>m.AuditLog)},
  {path:'',pathMatch:'full',redirectTo:'requests'},{path:'**',redirectTo:'requests'}
])]}).catch(()=>{document.body.textContent='No se pudo iniciar la aplicación. Vuelva a abrirla.';});
