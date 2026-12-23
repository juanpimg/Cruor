//! `Date.prototype.toUTCString` and `getTimezoneOffset` in the native VM
//! (ECMA-262 §21.4.4).

use megi_js::JsRuntime;

#[test]
fn date_to_utc_string_formats_the_epoch_and_invalid_dates() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "new Date(0).toUTCString() + '|' + new Date(0).getTimezoneOffset() + '|' + new Date(NaN).toUTCString()",
            "date-utc-string.js",
        )
        .expect("Date.toUTCString");
    assert_eq!(out, "Thu, 01 Jan 1970 00:00:00 GMT|0|Invalid Date");
}
