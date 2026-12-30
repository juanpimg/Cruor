# IndexedDB — nota de diseño (fuera de alcance en Phase 3)

IndexedDB **no se implementa** en esta fase. El hijo aislado no tiene disco ni
red; toda la persistencia pasa por el padre sobre IPC.

Cuando se aborde (M10, almacenamiento estructurado), el diseño previsto es:

- **Autoridad**: el padre posee un store por origen (`origin + name`), con
  cuotas (`// shortcut` a definir con el dueño) y nombre de archivo confinado
  al `data_dir` del perfil; el hijo solo envía descriptors tipados
  (`Open`, `Put`, `Get`, `Delete`, `Cursor`, `TxCommit`/`TxAbort`).
- **Transacciones**: una transacción por conexión IPC con aislamiento
 read-committed; el padre valida `version`, `objectStore`, claves (WHATWG
 IndexedDB §2.7) y límites antes de tocar el disco, y confirma o revierte en
 un solo `fsync` atómico (escritura temporal + `rename`).
- **Valores**: solo tipos clonables por estructura (structured clone), nunca
 `Function`/`Node`; se serializan como JSON acotado + blobs RGBA/base64 con
 techo por registro.
- **Ciclo de vida**: `versionchange` y `close` se resuelven en el padre; al
 navegar, cerrar pestaña o morir el hijo se abortan las transacciones abiertas
 exactamente igual que los sockets RFC 6455 (`iso_ws_close_all`).
