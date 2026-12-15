use megi_js::JsRuntime;

#[test]
fn date_parse_matches_the_date_constructor_for_iso_strings() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            "const iso = '2026-12-15T07:00:00Z';\n\
             const a = Date.parse(iso);\n\
             const b = new Date(iso).getTime();\n\
             const invalid = Date.parse('not a date');\n\
             String(a === b) + '|' + String(invalid !== invalid) + '|' + String(Date.parse(undefined) !== Date.parse(undefined));",
            "date_parse.js",
        )
        .expect("Date.parse eval");
    assert_eq!(value, "true|true|true");
}
