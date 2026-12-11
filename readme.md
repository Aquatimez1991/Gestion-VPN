# SIGES · Gestión de solicitudes VPN

Prototipo funcional de escritorio para la trazabilidad de solicitudes VPN, desarrollado a partir de `Informe de Practicas PPP1.docx` con **Angular, Tauri, Rust y SQLite**. Se aplicaron los perfiles AI Dev Workspace y Angular Cybersecurity Frontend Engineer solicitados; la trazabilidad está en [docs/DESARROLLO.md](docs/DESARROLLO.md).

Incluye recepción, revisión documental configurable, observaciones y subsanación, derivación técnica, contactos y reprogramaciones, próxima acción, cierre con evidencia, búsqueda, historial, roles, auditoría, supervisión y exportación CSV. No crea ni modifica accesos VPN.

## Probar el escritorio en Windows

Después de compilar los ejecutables en Windows, abra **`Iniciar-Demo.cmd`**. Inicia el servicio local si hace falta y abre el cliente Tauri; al cerrar el cliente detiene el servidor que haya iniciado. Los datos ficticios se guardan en `.runtime/demo.sqlite` y permanecen entre ejecuciones.

| Usuario ficticio | Rol |
| --- | --- |
| `analista` | Registro, revisión, derivación y cierre |
| `tecnico` | Casos asignados y resultados de atención |
| `supervisor` | Consulta, supervisión, auditoría y exportación |
| `admin` | Administración y todas las operaciones |

**Contraseña de demostración para los cuatro usuarios:** `Demo-Vpn-2026!`. Solo pertenece a datos ficticios del modo `--demo`.

## Usar esta PC como servidor central

Genere el paquete portable con `scripts/package-desktop.ps1` y abra `dist-desktop/SIGES/Iniciar-Servidor-Demo.cmd` para validar con `admin / Demo-Vpn-2026!`. El servidor permanece activo al cerrar la interfaz. Los clientes usan `Iniciar-Cliente.cmd` e importan el perfil exportado por el administrador. Consulte [los pasos de red local](docs/RED-LOCAL.md). Esta modalidad usa datos ficticios separados del lanzador local original.

## Compilar desde el código

Requisitos: Windows con Node.js compatible con Angular 22 (se comprobó Node 24.19.0), Rust MSVC (se comprobó 1.94.0), herramientas de C++ de Visual Studio y Microsoft Edge WebView2 Runtime. No se instalaron herramientas globales ni se alteró su configuración.

Desde la raíz del proyecto:

```powershell
npm.cmd ci
cargo fetch --locked
npm.cmd run build
cargo test -p vpn-server --locked
npm.cmd run test:desktop
cargo build -p vpn-server --locked
npm.cmd run desktop:build -- --debug
```

El cliente de depuración se genera en `target/debug/gestion-vpn.exe`; el servicio en `target/debug/vpn-server.exe`. El cliente empaqueta Angular y sigue necesitando el servicio central. Para compilación optimizada: `npm.cmd run desktop:build` y `cargo build -p vpn-server --release --locked`. Si existe `target/release/gestion-vpn.exe`, el lanzador de demostración lo prefiere. Estas compilaciones no son instaladores firmados.

## Desarrollo y vista en navegador

```powershell
npm.cmd run dev
```

Abra `http://127.0.0.1:4200`. Este comando inicia Angular y la API de demostración en `127.0.0.1:8787`. Para detenerlos use Ctrl+C. En sesiones separadas también puede ejecutar `npm.cmd run server` y `npm.cmd start`. Para desarrollo del escritorio, inicie la API y luego `npm.cmd run desktop`.

## Servicio sin datos de demostración

Las credenciales iniciales no tienen valor predeterminado. En una base nueva, proporcione una contraseña propia mediante una variable de entorno. Este ejemplo funciona en Windows PowerShell 5.1 y PowerShell 7:

```powershell
$initialPassword = Read-Host 'Contraseña inicial de SIGES' -AsSecureString
try {
    $env:VPN_ADMIN_PASSWORD = [System.Net.NetworkCredential]::new('', $initialPassword).Password
    cargo run -p vpn-server
} finally {
    Remove-Item Env:VPN_ADMIN_PASSWORD -ErrorAction SilentlyContinue
    $initialPassword.Dispose()
}
```

La cuenta inicial se llama `admin`; las demás se crean en Usuarios y roles. El servicio usa `.runtime/vpn.sqlite`, separado de la demostración. Una base existente no reinicializa usuarios. El ejemplo solicita la contraseña sin mostrarla y elimina la variable al terminar el servicio.

Configuración del servicio: `VPN_DB` (SQLite local al host) y `VPN_PORT` (8787 por defecto, solo loopback). Un administrador activa HTTPS y modifica nombre/IP y puerto desde **Servidor y conexión**. Los clientes importan el perfil público y verifican credenciales Administrador antes de guardar su conexión. La guía [Red local](docs/RED-LOCAL.md) detalla paquete portable, lanzadores, firewall y configuración editable. No coloque SQLite en carpetas compartidas ni sincronice su archivo activo con OneDrive; el lanzador central usa `%LOCALAPPDATA%/SIGES`.

## Respaldo y restauración

Ejemplo para la base de demostración:

```powershell
$env:VPN_DB = Join-Path $PWD '.runtime/demo.sqlite'
cargo run -p vpn-server -- --backup .runtime/respaldo-demo.sqlite
Remove-Item Env:VPN_DB
```

El destino debe ser nuevo. El comando usa el mecanismo de copia online de SQLite y verifica `integrity_check`. Para probar restauración, detenga el servicio, conserve el archivo original y configure `VPN_DB` apuntando al respaldo. Compruebe usuarios, número de casos e historial antes de adoptarlo. No copie un archivo activo omitiendo WAL/SHM como procedimiento de respaldo. El calendario, cifrado y retención de copias requieren definición institucional.

## Documentación y estado

- [Alcance, perfiles utilizados y matriz de requisitos](docs/DESARROLLO.md)
- [Arquitectura, API y decisiones](docs/ARQUITECTURA.md)
- [Pruebas ejecutadas y límites de validación](docs/VERIFICACION.md)

La autenticación institucional, aprobación de criterios, validación de red y certificados por TI, instalador firmado, política de respaldo y evaluación con usuarios son pasos pendientes antes de operar con datos reales. No se atribuyen porcentajes de mejora, resultados científicos ni aprobación de TI a las pruebas del prototipo.
