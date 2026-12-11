import { z } from 'zod';
export const roles = { admin: 'Administrador', analyst: 'Analista', technical: 'Técnico', supervisor: 'Supervisor' } as const;
const serverActions:Record<string,string>={configuracion_servidor_solicitada:'Cambio de servidor solicitado',configuracion_servidor_aplicada:'Configuración del servidor actualizada'};
export const statuses = { recibido: 'Recibido', observado: 'Observado', conforme: 'Conforme', derivado: 'Derivado', pendiente: 'Pendiente', reprogramado: 'Reprogramado', cerrado: 'Cerrado' } as const;
export const kinds = { alta: 'Alta', renovacion: 'Renovación', baja: 'Baja' } as const;
export const channels = { correo: 'Correo institucional', mesa_partes: 'Mesa de partes', formulario: 'Formulario', otro: 'Otro' } as const;
export const actions: Record<string,string> = { recepcion:'Recepción registrada', revision_conforme:'Revisión conforme', observacion:'Observación documental', subsanacion:'Subsanación recibida', derivacion:'Derivación técnica', contacto:'Resultado de contacto', reprogramacion:'Atención reprogramada', cierre:'Cierre del expediente', nota:'Nota de seguimiento', usuario_creado:'Usuario creado', permisos_actualizados:'Permisos actualizados', criterios_actualizados:'Criterios actualizados', exportacion:'Exportación de solicitudes', sesion_iniciada:'Inicio de sesión', sesion_cerrada:'Cierre de sesión' };
Object.assign(actions,serverActions);
export const UserSchema = z.object({ id:z.string(), username:z.string(), name:z.string(), role:z.enum(['admin','analyst','technical','supervisor']), active:z.boolean() });
export type User = z.infer<typeof UserSchema>;
export const PersonSchema = z.object({id:z.string(),name:z.string(),role:z.string(),username:z.string().optional(),active:z.boolean().optional()});
export type Person = z.infer<typeof PersonSchema>;
export const CaseSchema = z.object({id:z.string(),code:z.string(),beneficiary:z.string(),requester:z.string(),department:z.string(),kind:z.enum(['alta','renovacion','baja']),channel:z.enum(['correo','mesa_partes','formulario','otro']),received_at:z.string(),document_ref:z.string(),status:z.enum(['recibido','observado','conforme','derivado','pendiente','reprogramado','cerrado']),version:z.number(),assigned_to:z.string().nullable(),assigned_name:z.string().nullable(),ticket_ref:z.string().nullable(),review_version:z.number().nullable(),pending_reason:z.string().nullable(),next_action:z.string().nullable(),next_at:z.string().nullable(),next_owner:z.string().nullable(),final_result:z.string().nullable(),evidence_ref:z.string().nullable(),created_at:z.string(),updated_at:z.string(),last_action:z.string()});
export type Case = z.infer<typeof CaseSchema>;
export const EventSchema = z.object({id:z.string(),actor_name:z.string(),actor_role:z.string(),action:z.string(),previous_status:z.string().nullable(),new_status:z.string(),note:z.string(),details:z.record(z.string(),z.unknown()),created_at:z.string()});
export const DetailSchema = z.object({request:CaseSchema,events:z.array(EventSchema)});
export type Detail = z.infer<typeof DetailSchema>;
export const CaseListSchema = z.object({items:z.array(CaseSchema),total:z.number(),page:z.number(),page_size:z.number()});
export const SummarySchema = z.object({total:z.number(),counts:z.record(z.string(),z.number()),ages:z.array(z.number()),overdue:z.number(),generated_at:z.string()});
export type Summary = z.infer<typeof SummarySchema>;
export const ChecklistSchema=z.object({kind:z.string(),version:z.number(),items:z.array(z.string())});
export type Checklist=z.infer<typeof ChecklistSchema>;
export const AuditSchema=z.object({items:z.array(z.object({sequence:z.number(),actor_name:z.string(),action:z.string(),target:z.string(),details:z.record(z.string(),z.unknown()),created_at:z.string()})),total:z.number(),page:z.number(),page_size:z.number()});
export type Audit=z.infer<typeof AuditSchema>;
export const OkSchema=z.object({ok:z.boolean()});
export function message(error:unknown):string { return error instanceof Error ? error.message : 'No se pudo completar la operación.'; }
export function localDateTime():string {const d=new Date();return new Date(d.getTime()-d.getTimezoneOffset()*60000).toISOString().slice(0,16);}
