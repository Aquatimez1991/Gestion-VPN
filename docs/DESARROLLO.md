# Desarrollo de SIGES

El proyecto aplica los perfiles [AI Dev Workspace](https://github.com/Aquatimez1991/herramientas-de-IA/tree/main/agentes/ai-dev-workspace) y [Angular Cybersecurity Frontend Engineer](https://github.com/Aquatimez1991/herramientas-de-IA/tree/main/agentes/angular-cybersecurity-frontend-engineer).

La interfaz Angular se empaqueta con Tauri; Rust/Axum ejecuta las reglas y SQLite conserva los expedientes en el servidor. Las decisiones técnicas y los límites de validación están en ARQUITECTURA.md, RED-LOCAL.md y VERIFICACION.md.

La aplicación es un prototipo: la base de datos no está cifrada y se necesita una evaluación de seguridad y despliegue antes de usar datos reales. No modifica accesos VPN ni integra sistemas institucionales.