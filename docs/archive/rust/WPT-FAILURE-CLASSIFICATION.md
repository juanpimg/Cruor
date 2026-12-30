# Clasificación de fallos WPT

Plantilla de triaje al estilo de Servo para los fallos del componente WPT del
harness de Cruor. **No cambia el veredicto del gate**: con `allowlist = 0`, todo
resultado distinto de `PASS` es un fallo de gate; este documento sólo decide
cómo se registra, se reproduce y se cierra.

## Contexto

- El subconjunto adoptado es el declarado en `tests/wpt/MANIFEST.json`
  (18 fixtures, 6 directorios, 596 subtests en la última medición; las cifras
  vigentes están en `docs/status/wpt.md`, generado por `tools/wpt_report.py`).
- El gate imprime cada subtest y falla si alguno no es `PASS`
  (`crates/test_harness/src/wpt/summary.rs`). Un suite que no puede ejecutarse
  también es fallo, nunca `SKIP` (#2388).
- La ejecución por fixture pasa por `TestSession`/`TestOutcome`
  (`crates/test_harness/src/wpt/session.rs`): el executor resetea el estado
  entre tests, aplica prefs y clasifica el resultado. Un backend WebDriver BiDi
  sustituirá al `InProcessSession` actual, siguiendo el patrón `servodriver` de
  Servo: <https://book.servo.org/design-documentation/servodriver.html>.

## Política `allowlist = 0`

1. No existe fichero de fallos esperados. Un subtest `FAIL`, `TIMEOUT`,
   `NOTRUN` o `harness_error` rompe el gate; no se «acepta» ni se marca
   `xfail`.
2. Retirar una fixture del `MANIFEST.json` es una decisión de alcance, no una
   allowlist: exige issue que la justifique, actualización del denominador
   publicado y revisión en el PR. Nunca se hace para poner el gate en verde.
3. Un suite declarado que no arranca es un fallo del gate, no un `SKIP`
   (#2388).
4. La clasificación de este documento (estable vs flaco) es sólo de triaje:
   ambos son fallos rojos hasta que se arreglan.

## Dos familias (secciones separadas, como en Servo)

### Fallo estable

Mismo commit, misma plataforma, mismo comando → el mismo subtest falla
**todas** las veces. Es la familia normal: se arregla el motor o se retira la
fixture con issue.

| Fixture | Subtest | Estado | Primera vez | Issue | Dueño |
|---|---|---|---|---|---|
| | | | | | |

### Fallo flaco (flaky)

Mismo commit, misma plataforma, mismo comando → el subtest alterna `PASS` y
fallo entre ejecuciones. Un flaco **sigue siendo rojo**: se reproduce, se
acota la causa y se arregla (o se retira la fixture con issue). No se
allowlistea y no se re-ejecuta «hasta que pase».

| Fixture | Subtest | Estados vistos | Frecuencia | Evidencia | Issue | Dueño |
|---|---|---|---|---|---|---|
| | | | | | | |

## Evidencia requerida

Cada entrada de las tablas exige, sin excepciones:

1. **Revisión exacta** (`git rev-parse HEAD`, SHA de 40 hex) y rama.
2. **Comando reproducido** y código de salida. Para el suite completo:
   `cargo run --release -p cruor-test-harness -- --summary`; para un fixture,
   el filtro equivalente o el test de integración `wpt_runner`.
3. **Salida literal** del subtest (nombre, estado y mensaje), sin recortar el
   mensaje de aserción.
4. **SHA-256 del fixture** tal como figura en `tests/wpt/MANIFEST.json`: prueba
   de que se ejecutó el fichero vendado correcto.
5. **Entorno**: `rustc --version`, SO y arquitectura, y si el build es
   `--no-default-features`.
6. **Repeticiones** para flacos: mínimo 5 ejecuciones del mismo commit con al
   menos un `PASS` y un fallo registrados (frecuencia = fallos / ejecuciones).
7. **Issue de seguimiento** y dueño; una entrada sin issue es deuda no
   registrada.

## Procedimiento de triaje

1. Reproduce el fallo con el comando exacto y guarda la salida completa.
2. Repite 5 veces sobre el mismo commit sin tocar el worktree.
3. Si todas fallan → estable: abre issue, arregla o retira la fixture.
4. Si alterna → flaco: anota frecuencia y evidencia, abre issue y busca la
   causa (orden de tests, estado global, tiempo, red deshabilitada, shim).
5. Rellena la tabla correspondiente (estable o flaco) en el PR que toque el
   tema y enlaza el issue.
6. Cuando se arregle: borra la entrada y deja el issue cerrado; el subtest
   vuelve a contar en el denominador.

## Plantilla de informe (copiar en el issue)

```text
WPT failure
- fixture: <ruta relativa a tests/wpt/>
- subtest: <nombre> (repetición #N si aplica)
- estado: FAIL | TIMEOUT | NOTRUN | harness_error
- familia: estable | flaco (frecuencia n/m)
- revisión: <sha de 40 hex>
- comando: <comando exacto>
- salida: <pegar literal>
- fixture sha256: <valor de MANIFEST.json>
- entorno: rustc <versión>, <SO/arch>, features: <default|no-default>
- issue: <enlace>
```

## Referencias

- Servo Book, `servodriver` (executor WPT sobre WebDriver):
  <https://book.servo.org/design-documentation/servodriver.html>
- `docs/status/wpt.md`: métricas generadas; no editar a mano.
- `tests/wpt/MANIFEST.json`: alcance adoptado y hashes de los fixtures.
- `crates/test_harness/src/wpt/summary.rs`: gate sin allowlist.
