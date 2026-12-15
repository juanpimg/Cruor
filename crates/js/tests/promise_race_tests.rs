//! `Promise.race` for the native VM (ECMA-262 §27.2.4.5).

use megi_js::JsRuntime;

#[test]
fn promise_race_settles_with_the_first_input_to_settle() {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime
        .eval(
            "var out = [];\n\
             var r1, r2;\n\
             var p1 = new Promise(function (resolve) { r1 = resolve; });\n\
             var p2 = new Promise(function (resolve) { r2 = resolve; });\n\
             Promise.race([p1, p2]).then(function (v) { out.push(v); });\n\
             var rejectRace;\n\
             var q = new Promise(function (_, reject) { rejectRace = reject; });\n\
             Promise.race([q]).catch(function (e) { out.push('rejected:' + e); });\n\
             Promise.race([Promise.resolve('ready'), new Promise(function () {})]).then(function (v) { out.push(v); });\n\
             r2('second');\n\
             r1('first');\n\
             rejectRace('nope');",
            "promise-race.js",
        )
        .expect("Promise.race inputs");
    runtime.run_microtasks().expect("microtasks");
    let result = runtime
        .eval("out.join(',')", "promise-race-result.js")
        .expect("Promise.race result");
    assert_eq!(result, "ready,second,rejected:nope");
}
