# HTTP/2 y riesgo de `pkg/tls` (evaluación, sin implementar)

## Estado actual

- `pkg/http` ofrece un cliente HTTP/2 (`h2`, HPACK, ALPN `h2`, streaming
  opcional) y un `http.Client.Reactor` HTTP/1.1 con pool keep-alive por origen,
  `max_conns_per_host`, timeouts por fase y `execute_all` paralelo.
- `pkg/tls` implementa TLS 1.3 en Blood, pero su propio README lo declara
  **pre-alpha y no auditado**. No hay certificación externa ni fuzzing continuo
  del parser TLS/X.509.
- Cruor valida siempre certificado y nombre de host (SNI + cadena + fechas);
  no existe opción para saltarse la validación. Un fallo TLS debe mostrarse
  como página de error, nunca continuar en claro.

## Opciones

1. **HTTP/1.1 + `Client.Reactor` (recomendada a corto plazo)**: pool por origen
   (máx. 6 conexiones activas por host), keep-alive, descarga paralela de
   subrecursos y menor superficie de ataque. Mantiene la validación TLS actual
   y los límites de cuerpo/descompresión.
2. **Activar HTTP/2 en el cliente**: multiplexación y menos conexiones, pero
   exige integrar `h2` en el mismo flujo de políticas (CSP, SRI, cookies,
   redirecciones, IP fijada) y añade HPACK/framing al parser no auditado.
3. **Sustituir `pkg/tls` por una pila auditada del sistema**: reduciría riesgo
   criptográfico, pero requiere FFI nueva (hoy prohibida salvo excepción de
   arquitectura) y cambia el modelo de sandbox/embebido.

## Recomendación

Mantener HTTP/1.1 con `Client.Reactor` y pool limitado a 6 por host. No
habilitar HTTP/2 ni relajar la verificación de certificados hasta que
`pkg/tls` tenga auditoría externa, fuzzing sostenido y pruebas de
interoperabilidad con certificados reales; cualquier activación futura debe
reutilizar exactamente las mismas políticas de red ya aplicadas al modo normal
y al aislado.

## Falta TLS 1.2

`pkg/tls` solo negocia TLS 1.3. Un servidor que solo ofrezca TLS 1.2 (observado:
vimeo) falla en el handshake y Cruor muestra ese error tal cual. Se eliminó el
salto apex↔`www`: cambiaba de origen (cookies, CSP, almacenamiento), no lo
define ninguna norma y ocultaba la causa.

Formas seguras de tener TLS 1.2, sin criptografía propia:

1. **Que lo implemente `pkg/tls`** (RFC 5246 con solo ECDHE + AEAD según RFC 9325,
   `extended_master_secret` de RFC 7627, sin renegociación ni compresión, y
   protección de degradado de RFC 8446 §4.1.3). Es la vía recomendada: la misma
   validación X.509 y la misma API, pero depende del proyecto aguas arriba y
   amplía un parser aún sin auditar.
2. **Enlazar una biblioteca auditada del sistema** (OpenSSL, rustls-ffi) para el
   transporte, con mínimo TLS 1.2 y el almacén de raíces del sistema. Es madura,
   pero exige FFI nueva en el proceso padre y aprobación de arquitectura
   (AGENTS.md §7).

Descartado: un proxy local que termine TLS (mueve la confianza fuera del
navegador) y relajar la verificación de certificados.
