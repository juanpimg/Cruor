# Guía de Contribución al Motor Cruor (`CONTRIBUTING.md`)

¡Gracias por tu interés en contribuir a **Cruor**! 🌐

Cruor es un proyecto ambicioso cuyo objetivo es construir un **motor de navegación web moderno, open source, independiente y de alto rendimiento**, desarrollado en **Blood**, guiado estrictamente por las especificaciones formales de la web (**WHATWG** y **W3C**) y auto-verificado continuamente mediante pruebas oficiales de conformidad.

Este documento explica el **enfoque y la filosofía del proyecto**, la arquitectura técnica que debes respetar, y el flujo de trabajo para colaborar eficazmente.

---

## 1. El Enfoque y Filosofía de Cruor

Para construir un motor web robusto sin perderse en la complejidad de la web moderna, Cruor se apoya en **cinco principios inquebrantables**:

### 1.1 Desarrollo Guiado por Especificaciones (Spec-Driven Development)
- **Queda terminantemente prohibido inferir o inventar algoritmos por intuición**: Todo el comportamiento de Cruor debe seguir al pie de la letra el estándar formal vivo (*Living Standard*) de WHATWG o la recomendación W3C correspondiente.
- **Trazabilidad directa en el código**: Cada función, enumerador o rama condicional debe documentar la sección, ancla (`#id`) y paso exacto de la especificación que implementa (por ejemplo: `// WHATWG HTML §13.2.6.4.7 The "in body" insertion mode, step 12`).

### 1.2 Independencia Absoluta (Zero Engine Forks)
- Cruor **no es una bifurcación (*fork*)** ni un envoltorio de Blink (Chromium), WebKit (Safari), Gecko (Firefox), ni de los motores de layout de Servo o Blitz.
- Los paquetes de parsing/layout fundamentales (`blood/src/core*`, `html*`, `css*`, `layout*`) se desarrollan exclusivamente con la **biblioteca estándar de Blood (`std`)**, sin librerías externas de parsing. Las dependencias permitidas son de bajo nivel: `pkg/http` (transporte HTTP y TLS), `pkg/ui` (ventana nativa) y `wgpu-native` (backend gráfico), todas documentadas en `docs/ARCHITECTURE.md`.

### 1.3 Auto-Testeo Continuo en Bucle Cerrado (Closed-Loop Testing)
- Ninguna funcionalidad se considera completada sin una prueba de conformidad que la valide.
- Trabajamos con las suites de prueba de referencia de la industria:
  - **`html5lib-tests`** y **Web Platform Tests (WPT)**: suites de referencia; los ports históricos viven en `blood/lanes/harness-port`. Las cifras de la etapa Rust no describen hoy el motor Blood: la paridad medida frente a Chrome está en [`docs/blood-port/H5-PARITY.md`](docs/blood-port/H5-PARITY.md) (93.57 en fixtures, 83.32 en sitios reales; H5 cerrado con re-escopo ≥ 93 / ≥ 83, H6 cerrado).
- El motor Blood se verifica con:

  ```bash
  cd blood
  tools/blood1 check     # typecheck + ownership
  tools/blood1 test      # 2519 bloques `test` en blood/src/*.blood tras W18-W20 batch G (ver gate vigente)
  tools/blood1 build     # binario `cruor`
  tools/check_sizes.sh ../blood/src
  ```

### 1.4 Modelo de Memoria en Arena (Sin recolección de basura)
- Cruor evita grafos de punteros con conteo de referencias: usa una **arena contigua indexada** (`blood/src/core_arena.blood`).
  - Todos los nodos residen en un vector plano `Document::nodes: Vec<Node>`.
  - Los nodos se referencian mediante handles compactos `NodeId` (índice + generación).
  - Los 5 punteros del árbol (`parent`, `first_child`, `last_child`, `prev_sibling`, `next_sibling`) son intrusivos, lo que da mutaciones y reparentados O(1) con máxima localidad de caché.

### 1.5 Cero Advertencias y Calidad Estricta (Zero-Warning Policy)
- El proyecto mantiene una política estricta de **cero advertencias**:
  - `tools/blood1 check` sin diagnósticos.
  - `tools/check_sizes.sh ../blood/src`: objetivo 400 líneas por fichero, tope duro 500.
  - Cero `unsafe`; cero `Rc`/`RefCell` en código nuevo.

## 2. Arquitectura

El motor es un **DAG acíclico de paquetes**: `core → html, css, net, js, image, fonts`, `css+fonts → layout → paint → raster → render`, `render → webview`, `webview → browser`, `browser → sandbox/ui`.

El código vive en `blood/src` (módulos del motor) y los ports completos por capa histórica en `blood/lanes/*-port`. Los contratos entre capas son tipos owned, `Copy` cuando es posible, sin `Rc`/`RefCell`/préstamos con lifetime. Las reglas detalladas están en `AGENTS.md` §3 y `docs/architecture-deps.toml`.

## 3. Flujo de Trabajo

1. **Rama**: crea una rama desde `main` con un nombre descriptivo (`feat/...`, `fix/...`).
2. **TDD**: escribe primero el test mínimo que compruebe el comportamiento observable; confirma que falla; implementa el arreglo más pequeño; refactoriza solo en verde.
3. **Cambios visuales**: los goldens PNG deben ser byte-idénticos salvo decisión explícita, con el md5 antiguo y el nuevo en el commit.
4. **Commits**: atómicos, en inglés, [Conventional Commits](https://www.conventionalcommits.org/), firmados con DCO (`git commit -s`).
5. **Verificación antes de abrir el PR**:

   ```bash
   cd blood
   tools/blood1 check
   tools/blood1 test
   tools/blood1 build
   tools/check_sizes.sh ../blood/src
   ```

6. **PR**: describe qué cambió y por qué, pega la salida de los comandos con sus códigos de salida, y enumera las limitaciones conocidas por nombre.

## 4. Estilo de Código

- **Ficheros**: objetivo 400 líneas, tope duro 500. Divide antes de crecer.
- **Sin `unsafe`**: los paquetes no declaran FFI salvo la ventana nativa, que está vendorizada y aislada.
- **Sin estado global mutable**: el estado fluye por parámetros (`mut`/`move` según el contrato de cada función).
- **Errores tipados**: cada función declara sus fallos en `fails { ... }`; nunca se silencian con valores centinela.
- **Documentación**: cada módulo explica el algoritmo y cita la especificación.

## 5. Reportar Seguridad

No abras issues públicos para vulnerabilidades: sigue [`SECURITY.md`](SECURITY.md).

## 6. Licencia

Al contribuir aceptas que tu trabajo se distribuya bajo los términos de [`LICENSE-MIT`](LICENSE-MIT) y [`LICENSE-APACHE`](LICENSE-APACHE). Todos los commits requieren `Signed-off-by` (DCO).
