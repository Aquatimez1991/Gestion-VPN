# SIGES en una red local

## Validar con esta PC como equipo central

La carpeta portable está en `dist-desktop/SIGES`. No necesita Node.js ni Rust en los equipos de destino; Windows necesita Microsoft Edge WebView2 Runtime. El paquete todavía no es un instalador firmado.

1. En la PC central, abra **Iniciar-Servidor-Demo.cmd**.
2. Entre con **admin / Demo-Vpn-2026!**. Son credenciales exclusivas de demostración; los datos son ficticios.
3. Abra **Configuración → Servidor y conexión**.
4. En **Servidor central**, active las conexiones de otros equipos, indique el nombre resoluble o IPv4 fija de esta PC y el puerto HTTPS, inicialmente **8443**. Guarde.
5. Pulse **Exportar archivo de conexión**. El archivo `SIGES-conexion.json` contiene la dirección, identificador de instancia, certificado público y huella SHA-256; no contiene base de datos, contraseña ni clave privada. Distribúyalo por un medio de confianza junto con el cliente.
6. En cada equipo cliente copie `SIGES.exe`, `Iniciar-Cliente.cmd` y el archivo de conexión. Abra **Iniciar-Cliente.cmd**, pulse **Configurar conexión de este equipo**, importe el archivo y pruebe HTTPS.
7. Para guardar la conexión ingrese una cuenta **Administrador del servidor de destino**. Después, cada persona entra con su propia cuenta y permisos. El administrador crea las cuentas en **Usuarios y roles**.

Los clientes no ejecutan `vpn-server.exe` ni abren SQLite. Todos consultan la base de datos del servidor. Los cambios se ven al actualizar la vista; no hay sincronización en tiempo real ni trabajo desconectado.

## Modificar la configuración

- **Cambiar el nombre/IP o puerto del mismo servidor:** modifique los campos de Servidor central, guarde, exporte el archivo actualizado e impórtelo en cada cliente. Si cambia el puerto, ajuste también la regla de firewall.
- **Elegir otra PC central:** inicie allí el servicio, exporte su perfil e impórtelo en los clientes. Esto cambia el destino; **no migra la base de datos**. Para conservar expedientes se necesita respaldar/restaurar la base en la nueva PC con el servicio detenido, preservando los archivos de identidad del servidor cuando corresponda.
- **Recuperarse de un servidor apagado o una dirección antigua:** el botón Configurar conexión está disponible antes de iniciar sesión. Guardar sigue exigiendo una cuenta Administrador del nuevo destino. No es necesario contactar al servidor anterior.
- Al cambiar de destino se elimina la sesión local y se intenta revocar la sesión anterior en su servidor. Si este está apagado, la sesión remota termina por su expiración normal.

## Funcionamiento del equipo central

El lanzador inicia el servicio en segundo plano; cerrar SIGES no lo detiene. **Detener-Servidor.cmd** detiene únicamente el proceso de esta instalación identificado en su archivo PID. Después de reiniciar Windows, vuelva a ejecutar el lanzador. No se ha instalado un servicio de Windows ni una tarea de inicio automático.

Los datos se guardan fuera de OneDrive:

- Demostración: `%LOCALAPPDATA%\SIGES\Demo\central.sqlite`.
- Uso sin datos ficticios: `%LOCALAPPDATA%\SIGES\Servidor\central.sqlite`.
- Configuración privada del servidor: `central.network.json`, junto a SQLite. Incluye la clave TLS privada; manténgala en la PC central, con el mismo control de acceso y respaldo que la base.
- Configuración del cliente: directorio de datos de SIGES del usuario de Windows, `connection.json`. Solo contiene el perfil público; la sesión vive en memoria Rust.

**Iniciar-Servidor-Real.cmd** crea una base separada y solicita una contraseña propia para el primer `admin`. No trae credenciales predeterminadas ni usuarios de demostración. Demo y Real usan el mismo puerto de control 8787 y no se ejecutan a la vez. El lanzador rechaza un proceso ajeno o un modo distinto que ocupe ese puerto.

## Red y firewall

La administración local usa HTTP solo en `127.0.0.1:8787`. El acceso compartido usa HTTPS directamente en el puerto elegido; no requiere un proxy adicional. El cliente verifica el certificado importado, su nombre, vigencia y la identidad del servidor.

En el equipo central, TI o un administrador de Windows puede ejecutar:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\configure-firewall.ps1 -Port 8443
```

Este script limita la regla al ejecutable del servidor, un puerto TCP y las subredes locales en perfiles **Dominio/Privado**. No desactiva el firewall ni abre el perfil Público. Modificar el puerto desde SIGES no modifica automáticamente Windows.

El perfil de red y la resolución del nombre deben validarse donde se instalará el sistema.

El certificado se genera para el nombre o IP configurados y dura un año. Guardar la configuración dentro de los últimos 30 días de vigencia lo renueva; cambiar de nombre/IP también lo regenera. Exporte e importe el nuevo perfil después de renovar. Distribuir el perfil por un medio fiable es necesario porque su huella viaja en el mismo archivo.

## Prueba desde dos equipos

1. Compruebe que ambos importaron el mismo perfil y muestran el mismo servidor.
2. Registre un expediente ficticio desde un equipo.
3. Actualice Expedientes en el otro y busque ese registro.
4. Añada una actuación desde el segundo; actualice el detalle en el primero y compruebe su historial.
5. Compruebe los permisos con las cuentas previstas.

Las pruebas automáticas hacen este recorrido con dos clientes independientes y HTTPS real en la misma PC, incluida la edición concurrente. Eso no acredita conectividad entre dos computadoras físicas ni una validación institucional. Mantenga datos reales fuera de la demostración.
