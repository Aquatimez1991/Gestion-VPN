# Verificación del prototipo

Registro actualizado el 25 de noviembre de 2026, zona America/Lima. Las pruebas usan exclusivamente información ficticia. No se modificó el informe original ni se conectaron sistemas institucionales.

## Rediseño de SIGES — 25 de noviembre

Se sustituyó la dirección visual inicial por la identidad SIGES, con el descriptor Gestión de solicitudes VPN, paleta verde/marfil/grafito, iconos SVG propios y estilos compartidos. La bandeja incorpora filtros directos por estado; el detalle, el acceso, el registro y las vistas administrativas siguen la misma composición.

- Angular compiló con plantillas estrictas. Se repitieron las 14 pruebas del servicio y las 2 del adaptador de escritorio: todas aprobadas. Las pruebas no cambiaron reglas ni datos institucionales.
- Se comprobó el filtro Observado: una fila y estado Observado. El filtro Pendiente presentó el resultado vacío; al volver a Todos se recuperó la bandeja.
- El formulario vacío rechazó el envío y enfocó Área del beneficiario. Tab avanzó a Beneficiario con un contorno visible de 3 píxeles. La navegación trasladó el foco al contenido principal.
- Se recorrieron supervisión, usuarios, criterios y auditoría con la cuenta ficticia de administrador. Se inspeccionaron capturas de acceso, bandeja, detalle con nombre largo, registro, supervisión, usuarios y error de conexión.
- Se abortó deliberadamente una consulta en el navegador: apareció el error; al retirar el aborto y actualizar se recuperaron los siete expedientes ficticios. El único error de consola del recorrido correspondió a esa petición abortada.
- El detalle y el formulario se comprobaron a 320 píxeles CSS: ancho del documento de 305 píxeles con la barra de desplazamiento del navegador. La revisión de la bandeja detectó un encabezado accesible fuera del contenedor; se corrigió el posicionamiento de la región de tabla y se repitió la comprobación: documento de 320 píxeles, tabla de 780 dentro de una región desplazable de 286, sin desbordamiento horizontal de la página.
- En el formulario se duplicó temporalmente el tamaño calculado de las fuentes, sin cambiar el código de producto: título de 38 a 76 píxeles, documento de 1440 píxeles en viewport de 1440 y acciones disponibles. Se inspeccionó la captura y se restauraron los estilos. Esta comprobación parcial no sustituye una evaluación completa de ampliación o tecnologías de asistencia.
- Contrastes calculados sobre los colores principales: texto/fondo blanco 13,16:1; texto secundario/fondo marfil 4,50:1; botón principal 9,71:1; borde de control/fondo blanco 3,28:1. No se evaluaron exhaustivamente todas las combinaciones y estados.

Las evidencias de esta revisión están en `output/playwright/siges-*.png`; los recorridos de apoyo son `siges-review.js` y `siges-text-size.js`. La versión de escritorio optimizada se generó en `target/release/gestion-vpn.exe` con la corrección final de la tabla. El nombre técnico del archivo se conserva; el nombre visible del producto y de la ventana es SIGES.

Se abrió ese ejecutable mediante `scripts/desktop-demo.mjs` y se inspeccionó la ventana **SIGES · Gestión de solicitudes VPN**, servida desde `http://tauri.localhost/requests`. La pantalla de acceso mostró la nueva identidad, el icono y la indicación de datos ficticios obtenida del servicio local. Se dejó abierta para revisión. El recorrido autenticado de este rediseño se verificó en navegador; no se atribuye ese recorrido a la sesión nativa recién abierta.

## Resultado observado

Se implementó el flujo de recepción, revisión, observación y subsanación, derivación, seguimiento y cierre, con consulta, permisos, auditoría y reportes. Angular y los ejecutables Tauri de depuración y optimizado compilaron. La ventana nativa de depuración abrió con la interfaz empaquetada en `http://tauri.localhost` y reconoció el servicio de demostración. Posteriormente se observó una sesión de analista y su bandeja de siete expedientes ficticios, incluido el expediente usado en las pruebas de interfaz. El ejecutable optimizado quedó en `target/release/gestion-vpn.exe`; el lanzador lo selecciona en la siguiente apertura. La observación visual descrita corresponde a la ventana de depuración.

La compilación Angular del rediseño produjo aproximadamente 784 kB de carga inicial sin comprimir, dentro del presupuesto configurado de 900 kB de advertencia y 1,2 MB de error. Este tamaño no constituye una medición de rendimiento del sistema.

## Pruebas automáticas

| Comando | Resultado | Alcance |
| --- | --- | --- |
| `npm.cmd run build` | Aprobado | TypeScript y plantillas Angular estrictas, recursos y presupuesto de compilación. También se ejecutó como parte de la construcción Tauri. |
| `cargo test -p vpn-server --offline` | 14 aprobadas, 0 fallidas | Reglas de negocio, persistencia, roles, concurrencia, API y respaldo. |
| `cargo build -p vpn-server --offline` | Aprobado | Ejecutable del servicio Windows. |
| `npm.cmd run desktop:build -- --debug` | Aprobado | Ejecutable Windows con interfaz integrada, capacidades y CSP. |
| `cargo test -p gestion-vpn --features custom-protocol --offline` | 2 aprobadas, 0 fallidas | Restricción de rutas/métodos y sesión del adaptador Rust contra la API real en un puerto local temporal. |
| `cargo build -p gestion-vpn --release --features custom-protocol --offline --locked` | Aprobado | Ejecutable optimizado con la interfaz Angular previamente compilada, incluida la corrección final de rutas del adaptador. |

Las 14 pruebas del servicio están en `server/tests/workflow.rs`:

1. Ciclo completo hasta cierre, preservando observación, subsanación y evidencia final.
2. Derivación solo después de una revisión completa y vigente, incluida la invalidación por cambio de criterios.
3. Subsanación obligatoria antes de dar conformidad a un expediente observado.
4. Pendientes con próxima acción, responsable y fecha futura.
5. Cierre con resultado técnico final y evidencia.
6. Rechazo de una versión antigua sin evento parcial.
7. Autorización del servicio y consulta técnica limitada a los casos asignados.
8. Revocación de sesiones al cambiar permisos y protección del acceso propio del administrador.
9. Rechazo de modificación/eliminación de eventos y auditoría; neutralización de fórmulas en CSV.
10. Identificadores distintos y filtros combinados.
11. Copia de SQLite, comprobación de integridad y recuperación de expediente e historial.
12. API HTTP: autenticación, denegación de escritura a supervisor, resumen y cierre de sesión.
13. Dos peticiones concurrentes con la misma versión: una termina en 200 y la otra en 409.
14. Filtros de recepción según el calendario de Lima, incluso cuando la fecha UTC es el día siguiente.

Las dos pruebas del cliente están en `src-tauri/src/main.rs`: el adaptador rechaza rutas externas, recorridos de directorio, métodos y operaciones no permitidos; la autenticación deja el token en memoria Rust y lo retira de la respuesta enviada a Angular. También se verificó que un 403 no cierra la sesión y que el cierre revoca el token en el servicio. Los parámetros de consulta solo se admiten en GET: una variante como `/api/login?alternate=true` se rechaza antes de llamar al servicio y no puede eludir el tratamiento del token.

## Recorrido de interfaz ejecutado

Con Playwright CLI y la API real de demostración:

- Acceso como analista, listado de solicitudes y registro de un expediente con nombre extenso y referencia ficticia.
- Intento de conformidad con criterios incompletos: respuesta de validación, estado recibido y versión sin modificar.
- Revisión conforme, derivación a técnico con ticket, resultado atendido con próxima acción y cierre con evidencia.
- Consulta del resultado final y de los cinco eventos del expediente de prueba.
- Búsqueda sin coincidencias y presentación del estado vacío.
- Fallo de conexión provocado en el navegador mediante aborto de una petición: mensaje de error y recuperación al actualizar tras retirar el fallo.
- Consulta de supervisión, usuarios, criterios y auditoría como administrador.
- Descarga CSV autorizada; se comprobó el archivo generado con siete registros ficticios y encabezados.
- Capturas de escritorio a 1440 × 1000 y detalle/estado vacío a 320 píxeles CSS. En el detalle estrecho se comprobó que el ancho del documento no superaba el viewport.

Evidencias locales en `output/playwright/`: `bandeja.png`, `expediente-cerrado.png`, `detalle-320.png`, `sin-resultados-320.png`, `error-conexion.png`, `supervision.png`, `usuarios.png`, `criterios.png`, `auditoria.png` y `exportacion.csv`. Esta carpeta está excluida del control de versiones. Los scripts de recorrido son ayudas de verificación de la sesión, no una suite E2E general reutilizable sin preparar el mismo estado inicial.

Se inspeccionaron visualmente bandeja, detalle completo, detalle estrecho, supervisión y usuarios. Las demás capturas corresponden a vistas recorridas y capturadas; no se afirma auditoría visual exhaustiva. La consola no mostró errores inesperados durante el registro inicial. Se observaron errores de red esperados por la validación HTTP 422 y por el aborto de petición del escenario negativo. Se corrigió la solicitud de favicon inexistente.

## Correcciones realizadas durante la verificación

- Validación nativa de campos obligatorios y confirmación de cierre.
- Recuperación de codificación UTF-8 del archivo de bandeja.
- Última actuación visible como tipo de evento y fecha, además del responsable.
- Mensaje de consulta fallida separado del resultado vacío.
- Fecha del nombre de exportación y filtros de recepción coherentes con Lima.
- Cambio de foco al contenido principal después de navegar.
- Guardado CSV en Tauri mediante diálogo nativo y comando limitado, en lugar de depender de una descarga de navegador.
- Rechazo de parámetros de consulta en operaciones de escritura del adaptador para conservar una única ruta de tratamiento de sesiones.

## Límites y comprobaciones pendientes

- El guardado y cancelación del diálogo CSV de Windows todavía requieren un recorrido manual completo. La descarga web y la autorización de exportación sí fueron probadas.
- No se ejecutó una auditoría completa WCAG, prueba con lector de pantalla ni una evaluación formal de usuarios. El reflow observado no acredita conformidad integral.
- No se midieron rendimiento con volumen institucional, capacidad multiusuario entre equipos, latencia de red, recuperación ante caída eléctrica ni tiempos de restauración operativa.
- Falta un instalador firmado y validación de distribución/actualizaciones por TI.
- Identidad institucional/MFA, validación institucional de HTTPS y red, ACL, cifrado de disco, criterios definitivos, políticas de sesión, conservación y respaldo necesitan validación de la entidad.
- La protección del historial se limita a reglas de servicio, transacciones y triggers; no impide que un administrador del host altere o sustituya el archivo SQLite.
- El prototipo no es una medición científica de mejora de trazabilidad o productividad. No se estiman porcentajes, SLA ni resultados institucionales a partir de estas pruebas.

## Continuidad

La aplicación puede demostrarse con `Iniciar-Demo.cmd`; los perfiles, alcance y matriz de requisitos están en `DESARROLLO.md`. La siguiente validación funcional es recorrer el guardado nativo de CSV y recoger observaciones de los usuarios previstos. La siguiente validación técnica institucional es aprobar identidad, alojamiento, comunicación y recuperación antes de usar información real.

## Configuración del servidor y clientes · 2026-11-26

- Angular compiló con plantillas estrictas. Se generaron los ejecutables optimizados del servidor y cliente Tauri.
- `cargo test --workspace --features custom-protocol --offline --locked`: **20 pruebas aprobadas**, 16 del servidor y 4 del adaptador. Incluyen las 14 reglas y pruebas API anteriores.
- Configuración: GET/PUT exclusivos de admin; 401 sin sesión y 403 para analista, técnico y supervisor; conflicto de versión y puerto ocupado sin reemplazar la configuración previa; perfil de respuesta sin clave privada.
- HTTPS: conexión con certificado importado; rechazo con raíz no confiable y nombre de host incorrecto; cambio de nombre emite otro certificado; identidad/configuración persistidas.
- La prueba de red se repitió después de añadir la espera de cierre del listener y comprobar que `start_saved` reactiva HTTPS al reiniciar. **2/2 aprobadas**.
- Dos adaptadores de escritorio independientes, HTTPS real y una base ficticia común: un cliente crea, el otro consulta, las ediciones concurrentes devuelven un éxito y un conflicto. No se sustituyen actuaciones.
- Cambiar la conexión requiere admin del destino; supervisor rechazado. Perfil sin contraseña/token/clave privada; sesión conservada solo en Rust; cambio revoca el token anterior disponible; reapertura conserva conexión y exige iniciar sesión.
- Playwright CLI contra API real de demostración: acceso admin, activación HTTPS, modificación de puerto, persistencia al actualizar y exportación JSON. Capturas `output/playwright/siges-servidor.png` y `siges-servidor-320.png`; ancho del documento 320/viewport 320 en la vista estrecha. Inspección visual de ambas, con ajuste posterior de alineación del checkbox.
- Se comprobó sintaxis PowerShell de los lanzadores. El paquete portable incluye ejecutables, lanzadores separados de servidor/cliente y guía de red.

Estas pruebas de dos clientes se ejecutaron **en una sola PC**. No equivalen a probar dos equipos físicos, distribución institucional o reglas efectivas de firewall. La Wi-Fi observada estaba clasificada como Pública. La guía incluye una regla limitada a Dominio/Privado; el perfil de la red real requiere validación. El proceso central no tiene inicio automático de Windows. La importación/exportación mediante los diálogos nativos necesita el recorrido manual final; los comandos, formatos, permisos, TLS y persistencia sí se probaron con el adaptador Rust.

### Paquete de demostración

Se comprobó localmente la identidad del servicio y una conexión HTTPS con el certificado público. La validación entre equipos físicos y del firewall sigue pendiente.
