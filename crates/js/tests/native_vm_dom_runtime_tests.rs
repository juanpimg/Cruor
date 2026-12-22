//! Tests for `Value::Accessor`, `Object.defineProperty`, and the Boa-free `DomRuntime`.
//! Runs completely without `boa_engine` (`--no-default-features`).

use megi_js::vm::DomRuntime;
use megi_js::vm::Vm;

#[test]
fn object_define_property_value_and_getter_setter() {
    let mut vm = Vm::new();
    let res = vm
        .eval(
            r#"
            let obj = { _n: 5 };
            Object.defineProperty(obj, "count", {
                get: function() { return this._n * 2; },
                set: function(v) { this._n = v; }
            });
            Object.defineProperty(obj, "label", { value: "counter" });
            let a = obj.count;
            obj.count = 21;
            let b = obj.count;

            let proto = {};
            Object.defineProperty(proto, "tripled", {
                get: function() { return this._n * 3; }
            });
            let child = Object.create(proto);
            child._n = 7;
            obj.label + ":" + a + ":" + b + ":" + child.tripled;
            "#,
        )
        .expect("defineProperty");
    assert_eq!(res.format(&vm.heap), "counter:10:42:21");
}

#[test]
fn canvas_context_exposes_prototype_methods_in_native_dom_runtime() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    rt.eval(
        "var c = document.createElement('canvas'); \
         document.body.appendChild(c);",
    )
    .expect("canvas element");
    // The canvas context prototype lives only in host state until the first
    // context is created, so collection must keep it alive (HTML §4.12.5).
    rt.vm.collect_garbage();
    let out = rt
        .eval(
            "var ctx = c.getContext('2d'); \
             typeof ctx.resetTransform + '|' + typeof ctx.clearRect + '|' + typeof ctx.scale;",
        )
        .expect("canvas context methods");
    assert_eq!(out, "function|function|function");
}

#[test]
fn window_self_aliases_the_global_object() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval("self === window && self === globalThis && window.self === window ? 'yes' : 'no'")
        .expect("self must alias the global object (HTML §7.1.1)");
    assert_eq!(out, "yes");
}

#[test]
fn performance_user_timing_entries_are_observable_in_native_dom_runtime() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "performance.mark('a');
             performance.mark('b');
             performance.measure('span', 'a', 'b');
             var marks = performance.getEntriesByType('mark');
             var measures = performance.getEntriesByName('span');
             String([marks.length, marks[0].name, marks[0].entryType,
                     measures.length, measures[0].entryType,
                     typeof measures[0].duration,
                     performance.getEntries().length,
                     Array.isArray(performance.getEntriesByType('resource'))].join('|'));",
        )
        .expect("User Timing Level 2 API");
    assert_eq!(out, "2|a|mark|1|measure|number|3|true");
}

#[test]
fn block_scoped_let_does_not_leak_to_the_global_scope() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let only = rt
        .eval("if (true) { let only = 1; } typeof only;")
        .expect("block let must not become a global");
    assert_eq!(only, "undefined");
    let called = rt
        .eval(
            "if (true) { let t = { x: 1 }; } \
             function t() { return 'function'; } \
             t();",
        )
        .expect("block let must not overwrite a top-level function");
    assert_eq!(called, "function");
}

#[test]
fn dom_runtime_reads_and_mutates_real_properties() {
    let doc = megi_html::parse_document(
        "<html><head><title>Old</title></head><body><h1 id='h' class='a'>Hello</h1></body></html>",
        false,
    );
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            r#"
            let h = document.getElementById("h");
            let before = document.title + ":" + h.tagName + ":" + h.className + ":" + h.textContent;
            h.textContent = "Updated!";
            h.className = "b c";
            h.id = "hero";
            document.title = "New Title";
            before + "|" + document.URL + "|" + window.document.getElementById("hero").textContent;
            "#,
        )
        .expect("dom runtime eval");
    assert_eq!(out, "Old:H1:a:Hello|https://example.test/|Updated!");

    let mutated = rt
        .document()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let el = mutated.get_element_by_id("hero").expect("renamed id");
    assert_eq!(mutated.text_content(el), "Updated!");
    assert_eq!(
        mutated
            .node(el)
            .as_element()
            .and_then(|e| e.get_attribute(&mutated, "class")),
        Some("b c".to_owned())
    );
}

#[test]
fn dom_runtime_inner_html_and_tree_manipulation() {
    let doc = megi_html::parse_document("<html><body><div id='box'></div></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            r#"
            let box = document.getElementById("box");
            box.innerHTML = "<span class='tag'>ok</span>";
            let span = document.querySelector(".tag");
            let p = document.createElement("p");
            let txt = document.createTextNode("extra");
            p.appendChild(txt);
            p.setAttribute("data-x", "1");
            let had = p.hasAttribute("data-x");
            p.removeAttribute("data-x");
            box.appendChild(p);
            let childCount = box.children.length;
            let sameParent = span.parentNode.id === "box";
            let nextTag = span.nextSibling.tagName;
            box.removeChild(span);
            box.innerHTML + "|" + had + "|" + p.hasAttribute("data-x") + "|" + childCount + "|" + sameParent + "|" + nextTag;
            "#,
        )
        .expect("innerHTML + tree");
    assert_eq!(out, "<p>extra</p>|true|false|2|true|P");
}

#[test]
fn dom_runtime_events_closures_and_timers() {
    let doc = megi_html::parse_document(
        "<html><body><button id='btn'>Idle</button></body></html>",
        false,
    );
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    rt.eval(
        r#"
        let btn = document.getElementById("btn");
        let clicks = 0;
        btn.addEventListener("click", ev => {
            clicks++;
            btn.textContent = ev.type + ":" + clicks;
        });
        btn.dispatchEvent("click");
        setTimeout(() => {
            btn.textContent = btn.textContent + "+timer";
        }, 0);
        Promise.resolve("+async").then(suffix => {
            btn.textContent = btn.textContent + suffix;
        });
        "#,
    )
    .expect("setup");
    rt.run_timers();
    let final_text = rt
        .eval("document.getElementById('btn').textContent")
        .expect("final text");
    assert_eq!(final_text, "click:1+timer+async");
}

#[test]
fn dom_runtime_document_location_aliases_window_location() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/path?q=1#frag");
    let out = rt
        .eval("document.location.href.toString().split('#')[0] + '|' + (document.location === location)")
        .expect("document.location");
    assert_eq!(out, "https://example.test/path?q=1|true");
}

#[test]
fn element_scroll_into_view_is_a_noop_function() {
    let doc = megi_html::parse_document("<html><body><div id='target'></div></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "let target = document.getElementById('target');\
             target.scrollIntoView({ block: 'center' });\
             typeof target.scrollIntoView",
        )
        .expect("scrollIntoView must be callable");
    assert_eq!(out, "function");
}

#[test]
fn throwing_connected_callback_does_not_poison_the_next_eval() {
    let doc = megi_html::parse_document("<html><body><x-boom></x-boom></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    rt.eval(
        "customElements.define('x-boom', class extends HTMLElement {\
             connectedCallback() { throw new Error('boom'); }\
         });",
    )
    .expect("define must not throw for a throwing connectedCallback");
    rt.run_microtasks();
    assert_eq!(
        rt.eval("1 + 1")
            .expect("callback error must not poison the next eval"),
        "2"
    );
}

#[test]
fn function_prototype_chain_supports_es5_inheritance() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            r#"
            function Base() { this.value = 41; }
            Base.prototype.get = function () { return this.value + 1; };
            function Derived() { Object.getPrototypeOf(Derived).call(this); }
            Object.setPrototypeOf(Derived, Base);
            Derived.prototype = Object.create(Base.prototype);
            let obj = new Derived();
            [
                Object.getPrototypeOf(function () {}) === Function.prototype,
                Object.getPrototypeOf(Derived) === Base,
                Derived.__proto__ === Base,
                obj.get(),
                obj instanceof Derived,
                obj instanceof Base,
            ].join('|')
            "#,
        )
        .expect("ES5 inheritance helper must work");
    assert_eq!(out, "true|true|true|42|true|true");
}

#[test]
fn element_dataset_maps_data_attributes_to_camel_case_properties() {
    let doc = megi_html::parse_document(
        "<html><body><a data-cp=\"0041\" data-glyph-name=\"A\"></a></body></html>",
        false,
    );
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "let el = document.querySelector('a'); \
             let d = el.dataset; \
             let base = d.cp + ':' + d.glyphName + ':' + typeof d.missing; \
             d.cp = '0042'; \
             base + '|' + el.getAttribute('data-cp') + ':' + d.cp + \
                 '|' + (el.dataset.gridCell = 'x', el.getAttribute('data-grid-cell'));",
        )
        .expect("dataset reflects data-* attributes (HTML §3.2.6.6)");
    assert_eq!(out, "0041:A:undefined|0042:0042|x");
}

#[test]
fn document_is_a_node_and_observable_with_mutation_observer() {
    // WHATWG DOM §4.5: the global document is the root Document node, so
    // Node methods, MutationObserver targets, and tree identity all work.
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "window.__records = 0; \
             var obs = new MutationObserver(function (records) { \
                 window.__records += records.length; \
             }); \
             obs.observe(document, { childList: true, subtree: true }); \
             document.body.appendChild(document.createElement('div')); \
             String([document.nodeType, \
                     document.getRootNode() === document, \
                     document.documentElement.parentNode === document].join('|'));",
        )
        .expect("document is a Node target for MutationObserver");
    assert_eq!(out, "9|true|true");
    rt.run_microtasks();
    let count = rt
        .eval("String(window.__records > 0)")
        .expect("observer callback delivery");
    assert_eq!(count, "true");
}

#[test]
fn event_target_interface_and_meta_reflections_exist() {
    let doc = megi_html::parse_document(
        "<html><head><meta name=\"theme\" content=\"dark\"></head><body></body></html>",
        false,
    );
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "let meta = document.querySelector('meta'); \
             let t = new EventTarget(); \
             let fired = 0; \
             t.addEventListener('x', function () { fired += 1; }); \
             t.dispatchEvent(new Event('x')); \
             [typeof EventTarget, typeof t.addEventListener, \
              document instanceof EventTarget, meta.name, meta.content, \
              (meta.name = 'other', meta.getAttribute('name')), fired].join('|');",
        )
        .expect("EventTarget and meta reflection");
    assert_eq!(out, "function|function|true|theme|dark|other|1");
}

#[test]
fn link_href_reflects_its_attribute() {
    let doc = megi_html::parse_document("<html><head></head><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "let link = document.createElement('link'); \
             link.setAttribute('href', '/a.svg'); \
             let first = link.href; \
             link.href = '/b.svg'; \
             [first, link.getAttribute('href'), typeof link.href.indexOf].join('|');",
        )
        .expect("link href reflection");
    assert_eq!(out, "/a.svg|/b.svg|function");
}
