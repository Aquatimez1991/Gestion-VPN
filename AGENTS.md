# Gestión VPN

Aplicación de escritorio propuesta en `Informe de Practicas PPP1.docx`. El informe original es fuente de requisitos: no modificarlo ni publicar su contenido o datos personales.

## Stack y límites

- Angular 22, Tauri 2, servicio interno Rust/Axum y SQLite local al servidor.
- Angular usa `src/app/api.service.ts`; Tauri limita las rutas y guarda la sesión en memoria Rust.
- Las reglas, roles, transacciones y versiones se comprueban en `server`, nunca solo en el cliente.
- Los expedientes guardan referencias documentales, no PDF ni secretos VPN. No integrar correo, directorio, ticketera o VPN sin un encargo específico.
- Mantener los datos de demostración separados, identificados y ficticios.
- Estado actual e historial son conceptos distintos. Los eventos se anexan; no se reemplazan.

## Guías aplicadas

El usuario invocó AI Dev Workspace y Angular Cybersecurity Frontend Engineer de `Aquatimez1991/herramientas-de-IA`. Las fuentes, revisiones y decisiones aplicadas están en `docs/DESARROLLO.md`.

## Verificación

- Windows: usar `npm.cmd`. `npm.cmd run build` compila Angular con plantillas estrictas.
- `cargo test -p vpn-server` verifica reglas y API con datos ficticios.
- `npm.cmd run test:desktop` verifica rutas y sesiones del adaptador Rust con la API real en un puerto local temporal.
- `npm.cmd run desktop:build -- --debug` produce un ejecutable Tauri con interfaz empaquetada.
- La compilación no acredita usabilidad, accesibilidad completa ni despliegue institucional. Registrar límites en `docs/VERIFICACION.md`.
- Conservar `package-lock.json` y `Cargo.lock`.
