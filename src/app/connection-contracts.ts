import { z } from 'zod';
export const ProfileSchema=z.strictObject({format:z.literal('siges-connection'),version:z.literal(1),url:z.string().max(2048),instance_id:z.string().uuid(),certificate_pem:z.string().max(16384),fingerprint:z.string().regex(/^[a-fA-F0-9]{64}$/)});
export type Profile=z.infer<typeof ProfileSchema>;
export const ConnectionInfoSchema=z.object({url:z.string(),configured:z.boolean(),instance_id:z.string()});
export const ProbeSchema=z.object({url:z.string(),demo:z.boolean(),instance_id:z.string()});
export const ServerSchema=z.object({version:z.number().int(),enabled:z.boolean(),active:z.boolean(),hostname:z.string(),port:z.number().int(),database_path:z.string(),computer_name:z.string(),profile:ProfileSchema.nullable(),certificate_expires_at:z.string(),error:z.string().nullable()});
export type ServerStatus=z.infer<typeof ServerSchema>;
