# Arquitectura y decisiones

## Componentes

```mermaid
flowchart LR
    A[Angular · interfaz en español] -->|IPC limitado| B[Tauri 2 · adaptador Rust]
    B -->|HTTP local o HTTPS remoto| C[API Rust · Axum]
    C --> D[Reglas y autorización]
    D -->|Transacción y versión| E[(SQLite local al servidor)]
    E --> F[Solicitudes y eventos]
    A -. Referencias como texto .-> G[Repositorio documental institucional]
```

`src/app` contiene pantallas por capacidad y `api.service.ts` valida contratos con Zod. `src-tauri` conserva el token de sesión en memoria Rust, rechaza rutas y métodos no previstos y valida el origen configurado. La API aplica autorización en cada petición, incluso si el cliente omite restricciones visuales. La vista web de desarrollo usa un proxy local y token solo en memoria; es un mecanismo de prueba del mismo frontend.

`server/src/model.rs` define entradas y validación; `db.rs` concentra operaciones transaccionales; `lib.rs` expone la API y ejecuta tareas SQLite/Argon2 fuera del ejecutor asíncrono. `schema.sql` contiene el esquema inicial. Se conserva `user_version=1`; cambios futuros deben añadir migraciones explícitas.

## Stack elegido

| Decisión | Alternativas consideradas | Elección y consecuencia |
| --- | --- | --- |
| Cliente | Web convencional o escritorio | Angular 22.3 + Tauri 2 conforme al informe. Formularios, signals y rutas; sin biblioteca UI adicional ni fuentes externas. |
| Servicio | Persistencia aislada por cliente o API interna | Rust/Axum 0.8.9 con un proceso propietario de SQLite, necesario para compartir estado. |
| Datos | SQLite local al servicio o motor servidor | SQLite/rusqlite 0.38 para el prototipo. Un mutex serializa operaciones y las transacciones evitan escrituras parciales. Evaluar motor servidor con volumen/concurrencia representativos. |
| Autenticación de prototipo | Perfil libre de Figma o cuentas verificadas | Usuarios locales, Argon2id, tokens opacos aleatorios; solo hash del token en SQLite. Integración institucional pendiente. |
| UI y contrato | Respuestas asumidas o validación en el límite | TypeScript estricto, plantillas estrictas y Zod para respuestas. Una incompatibilidad muestra error, no datos parciales. |

Node comprobado: 24.19.0. Rust comprobado: 1.94.0 MSVC. Versiones resueltas exactas en `package-lock.json` y `Cargo.lock`. Se consultaron [compatibilidad Angular](https://angular.dev/reference/versions), [formularios reactivos](https://angular.dev/guide/forms/reactive-forms), [IPC de Tauri](https://v2.tauri.app/develop/calling-rust/) y [Axum](https://docs.rs/axum/0.8.9/axum/). El formulario usa `FormsModule` estable; no requiere APIs experimentales.

## Modelo y flujo

- `users`: identidad local, rol, hash de contraseña y habilitación.
- `sessions`: hash de token, usuario y caducidad.
- `checklists`: criterios versionados por alta, renovación y baja.
- `requests`: identificador, metadatos, referencia vigente, estado, versión, asignación y próxima acción/cierre.
- `events`: instantánea de actor/rol, transición, comentario, referencias y criterios aplicados, fecha UTC del servidor.
- `audit`: acceso exitoso, cambios administrativos, actuaciones y exportaciones; no guarda contraseñas ni tokens.

Flujo: recibido → conforme → derivado → pendiente/reprogramado → cerrado. Una observación lleva a observado; la subsanación vuelve a recibido. Los criterios nuevos invalidan la revisión de solicitudes conformes aún no derivadas. Cada nueva actuación compara `version`; un conflicto devuelve HTTP 409, conserva el formulario y exige recargar antes de reintentar. Los técnicos solo consultan sus casos asignados. Administradores, analistas y supervisores consultan el conjunto central; las facultades de edición/exportación varían por rol.

## API

Las entradas son JSON y rechazan campos no definidos. El cliente envía `Authorization: Bearer` y las respuestas desactivan caché. No hay CORS abierto. Límite de cuerpo: 32 KiB. Mensajes de validación de dominio: 422; sin sesión: 401; sin permiso: 403; caso no visible: 404; versión antigua: 409.

| Ruta | Operación |
| --- | --- |
| `GET /api/health` | Disponibilidad, versión de contrato y modo de demostración; sin datos privados |
| `POST /api/login`, `POST /api/logout`, `GET /api/me` | Sesión y usuario actual |
| `GET/POST /api/requests` | Consulta filtrada/paginada y recepción |
| `GET /api/requests/{id}` | Estado e historial |
| `POST /api/requests/{id}/events` | Revisión, observación, subsanación, derivación, contacto, reprogramación, cierre o nota |
| `GET /api/summary`, `GET /api/export` | Recuentos y CSV con filtros |
| `GET/POST /api/users`, `PUT /api/users/{id}` | Directorio mínimo para asignaciones; gestión completa solo admin |
| `GET /api/checklists`, `PUT /api/checklists/{kind}` | Criterios y actualización versionada solo admin |
| `GET /api/audit` | Bitácora paginada para supervisores y administradores |
| `GET/PUT /api/admin/server` | Configuración versionada de HTTPS exclusiva de admin; devuelve solo el perfil público |

## Seguridad y límites reales

Sesiones de ocho horas y bloqueo temporal tras ocho intentos por usuario en cinco minutos (parámetros del prototipo, no política institucional aprobada). Cambiar rol o deshabilitar usuario revoca sus sesiones. Un administrador no puede retirar su propio acceso. Los identificadores son únicos sin depender de nombres de carpetas. Las exportaciones escapan comillas y neutralizan fórmulas de hoja de cálculo.

El control local escucha en loopback. `server/src/network.rs` permite a admin habilitar HTTPS directo con axum-server/rustls en un puerto configurable. Genera certificado mediante rcgen, conserva configuración e identidad junto a SQLite y restaura el listener al iniciar. La API nunca devuelve la clave privada. La edición compara versión y prepara el puerto/certificado antes de persistir; los intentos y cambios se auditan. Las reglas de firewall y la custodia del host siguen siendo responsabilidad de Windows/TI.

`src-tauri/src/connection.rs` valida el perfil público, certificado (nombre y vigencia incluidos) e identidad de `/api/health`. Exige credenciales admin en el destino para persistir el cambio; elimina la sesión local y revoca la anterior si su servidor está disponible. Las solicitudes y cambios de sesión comparten un bloqueo para impedir que una respuesta tardía cambie el token después de seleccionar otro servidor. HTTP remoto y redirecciones se rechazan; no se omite validación TLS.

Las capacidades Tauri habilitan la API limitada, el guardado CSV, lectura/guardado de perfiles JSON mediante diálogos nativos y comandos de conexión validados. No exponen shell ni rutas arbitrarias de lectura/escritura. Los tokens siguen en memoria Rust; el archivo del cliente conserva solo la conexión pública. El perfil debe distribuirse por un medio fiable. Véase [RED-LOCAL.md](RED-LOCAL.md).

Los triggers rechazan cambios/borrados en eventos y auditoría mediante operaciones normales sobre la base. Esto **no** protege frente a un administrador que controla el archivo, modifica el esquema o sustituye la base; no se afirma inmutabilidad criptográfica. El archivo no está cifrado por la aplicación: la custodia, cifrado del disco, ACL, copias y políticas de acceso son responsabilidades de infraestructura antes de usar datos reales.

El texto libre admite comentarios y referencias y no puede garantizar detectar secretos pegados por error. Los formularios explican su uso; la entidad debe definir revisión y conservación. El esquema de usuarios no incluye recuperación de contraseñas ni conexión a un proveedor de identidad. La búsqueda filtra candidatos en memoria para comparación Unicode; medir y optimizar con el volumen institucional antes de operar. No se han establecido SLA ni medido mejoras científicas.
