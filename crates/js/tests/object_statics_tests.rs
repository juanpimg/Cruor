use megi_js::JsRuntime;

#[test]
fn object_entries_and_from_entries_are_installed_on_the_native_vm() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            r#"Object.entries({ a: 1, b: 2 }).map(function (entry) { return entry.join(':'); }).join(',') +
                '|' + Object.fromEntries([['x', 1], ['y', 2]])['y']"#,
            "object_statics.js",
        )
        .expect("object statics");
    assert_eq!(value, "a:1,b:2|2");
}

#[test]
fn object_literals_inherit_object_prototype_and_is_prototype_of() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            r#"var proto = { x: 1 };
               var child = Object.create(proto);
               var literal = { y: 2 };
               [
                   Object.getPrototypeOf(literal) === Object.prototype,
                   proto.isPrototypeOf(child),
                   Object.prototype.isPrototypeOf(literal),
                   Object.prototype.isPrototypeOf(proto),
                   child.isPrototypeOf(proto)
               ].join('|')"#,
            "object_prototype.js",
        )
        .expect("object prototype");
    assert_eq!(value, "true|true|true|true|false");
}
