  }
  function __megiMakeLazy(name) {
    return {
      get: function () { __megiInstallLateGap(); var __d = Object.getOwnPropertyDescriptor(window, name); return __d && 'value' in __d ? __d.value : undefined; },
      set: function (v) { __megiInstallLateGap(); Object.defineProperty(window, name, { value: v, writable: true, configurable: true, enumerable: true }); }
    };
  }
  for (var __lazyIdx = 0; __lazyIdx < __megiLateNames.length; __lazyIdx++) {
    var __lazyName = __megiLateNames[__lazyIdx];
    var __lazyDesc = __megiMakeLazy(__lazyName);
    Object.defineProperty(window, __lazyName, { get: __lazyDesc.get, set: __lazyDesc.set, configurable: true, enumerable: true });
  }
})();

// ECMA-262 Annex B.1.3 String.prototype.substr (legacy, used by WHATWG site scripts).
// Boa 0.22 does not expose Annex B methods by default; #1923.
if (typeof String.prototype.substr !== 'function') {
  Object.defineProperty(String.prototype, 'substr', {
    configurable: true,
    writable: true,
    value: function substr(start, length) {
      var s = String(this);
      var size = s.length;
      var intStart = Math.trunc(Number(start));
      if (!isFinite(intStart)) intStart = 0;
      var from = intStart < 0 ? Math.max(size + intStart, 0) : Math.min(intStart, size);
      if (length === undefined) return s.slice(from);
      var intLen = Math.trunc(Number(length));
      if (!isFinite(intLen) || intLen < 0) return '';
      return s.slice(from, from + intLen);
    }
  });
}

// Element.prototype navigation/mutation helpers (#1915/#1876). The low-level
// wrappers expose children/querySelector/insertAdjacentHTML; derive the rest.
if (typeof globalThis.Window !== 'function') {
  var Window = function Window() { throw new TypeError('Illegal constructor'); };
  if (typeof EventTarget === 'function' && EventTarget.prototype) {
    Window.prototype = Object.create(EventTarget.prototype);
    Window.prototype.constructor = Window;
  }
  try { Object.setPrototypeOf(globalThis, Window.prototype); } catch (_e) {}
  globalThis.Window = Window;
}
if (typeof Element !== 'undefined' && Element.prototype) {
  if (typeof Element.prototype.matches !== 'function') {
    Element.prototype.matches = function (selector) {
      var all = (this.ownerDocument || document).querySelectorAll(selector);
      for (var i = 0; i < all.length; i++) if (all[i] === this) return true;
      return false;
    };
  }
  if (typeof Element.prototype.closest !== 'function') {
    Element.prototype.closest = function (selector) {
      var node = this;
      while (node && node.nodeType === 1) {
        if (node.matches && node.matches(selector)) return node;
        node = node.parentElement;
      }
      return null;
    };
  }
  if (typeof Element.prototype.append !== 'function') {
    Element.prototype.append = function () {
      for (var i = 0; i < arguments.length; i++) {
        var v = arguments[i];
        this.insertAdjacentHTML('beforeend', typeof v === 'string' ? v : (v.outerHTML || ''));
      }
    };
  }
  if (typeof Element.prototype.prepend !== 'function') {
    Element.prototype.prepend = function () {
      for (var i = arguments.length - 1; i >= 0; i--) {
        var v = arguments[i];
        this.insertAdjacentHTML('afterbegin', typeof v === 'string' ? v : (v.outerHTML || ''));
      }
    };
  }
  // DOM §4.2.6: `before()`/`after()`/`replaceWith()` are the mixin siblings of
  // `remove()`. mdBook's table-of-contents bundle calls `activeItemSpan.after(node)`
  // and every doc.rs page died with "not a callable function" while they were
  // missing, so the whole navigation script never ran.
  function toChildNodes(args) {
    var nodes = [];
    for (var i = 0; i < args.length; i++) {
      var v = args[i];
      nodes.push(typeof v === 'string' ? document.createTextNode(v) : v);
    }
    return nodes;
  }
  // Each body is self-contained: a captured helper was resolving as
  // undefined when the closure was invoked from a later task.
  if (typeof Element.prototype.before !== 'function') {
    Element.prototype.before = function () {
      var parent = this.parentNode;
      if (!parent) return;
      for (var i = 0; i < arguments.length; i++) {
        var v = arguments[i];
        parent.insertBefore(typeof v === 'string' ? document.createTextNode(v) : v, this);
      }
    };
  }
  if (typeof Element.prototype.after !== 'function') {
    Element.prototype.after = function () {
      var parent = this.parentNode;
      if (!parent) return;
      var ref = this.nextSibling;
      for (var i = 0; i < arguments.length; i++) {
        var v = arguments[i];
        parent.insertBefore(typeof v === 'string' ? document.createTextNode(v) : v, ref);
      }
    };
  }
  if (typeof Element.prototype.replaceWith !== 'function') {
    Element.prototype.replaceWith = function () {
      var parent = this.parentNode;
      if (!parent) return;
      for (var i = 0; i < arguments.length; i++) {
        var v = arguments[i];
        parent.insertBefore(typeof v === 'string' ? document.createTextNode(v) : v, this);
      }
      parent.removeChild(this);
    };
  }
  // #1940: ChildNode.remove() is the modern parentNode.removeChild(this).
  if (typeof Element.prototype.remove !== 'function') {
    Element.prototype.remove = function () {
      var parent = this.parentNode;
      if (parent && parent.removeChild) parent.removeChild(this);
    };
  }
  // #1940: Element.replaceChildren(...nodes) empties the node then appends the
  // arguments; strings become text nodes. No arguments means "empty it".
  if (typeof Element.prototype.replaceChildren !== 'function') {
    Element.prototype.replaceChildren = function () {
      while (this.firstChild) this.removeChild(this.firstChild);
      for (var i = 0; i < arguments.length; i++) {
        var v = arguments[i];
        this.appendChild(typeof v === 'string' ? document.createTextNode(v) : v);
      }
    };
  }
}

// ResizeObserver stub (#1921). IntersectionObserver is implemented in Rust
// (`runtime::observers::intersection`) and installed as a real global, so only the
// resize notifications are still missing; feature-detection and the API surface must
// still work so analytics/lazy-load scripts run.
if (typeof PerformanceObserver !== 'function') {
  globalThis.PerformanceObserver = class PerformanceObserver {
    constructor(callback) { this.callback = callback; this._entries = []; }
    observe() {}
    disconnect() {}
    takeRecords() { return this._entries.splice(0); }
    static supportedEntryTypes = ['measure','mark','navigation','resource','paint','longtask'];
  };
}
if (typeof window !== 'undefined' && !window.visualViewport) {
  window.visualViewport = {
    width: (window.innerWidth || 0),
    height: (window.innerHeight || 0),
    scale: 1,
    offsetLeft: 0,
    offsetTop: 0,
    pageLeft: 0,
    pageTop: 0,
    onresize: null,
    onscroll: null,
    addEventListener: function () {},
    removeEventListener: function () {},
    dispatchEvent: function () { return true; },
  };
}
if (typeof Element !== 'undefined' && Element.prototype && typeof Element.prototype.animate !== 'function') {
  Element.prototype.animate = function () {
    var anim = {
      play: function () {}, pause: function () {}, cancel: function () {}, finish: function () {},
      reverse: function () {}, commitStyles: function () {},
      onfinish: null, oncancel: null, finished: Promise.resolve(), ready: Promise.resolve(),
      playState: 'finished', currentTime: 0, startTime: 0, id: '', effect: null, timeline: null,
      playbackRate: 1, replaceState: 'active', pending: false,
      addEventListener: function () {}, removeEventListener: function () {},
      dispatchEvent: function () { return true; },
    };
    return anim;
  };
}
// Graceful degradation: React/Next hydration calls `props.hasOwnProperty('value')`
// on possibly-null prop bags (observed on bbc.com/clarin.com). The spec throws
// TypeError here, but throwing aborts the whole client bundle; returning false
// lets hydration skip the attribute instead of crashing the page.
(function () {
  var orig = Object.prototype.hasOwnProperty;
  Object.prototype.hasOwnProperty = function (prop) {
    if (this === null || this === undefined) return false;
    return orig.call(this, prop);
  };
  if (typeof Object.hasOwn === 'function') {
    var origHasOwn = Object.hasOwn;
    Object.hasOwn = function (obj, prop) {
      if (obj === null || obj === undefined) return false;
      return origHasOwn.call(this, obj, prop);
    };
  }
})();
if (typeof ResizeObserver !== 'function') {
  globalThis.ResizeObserver = class ResizeObserver {
    constructor(callback) { this._callback = callback; }
    observe(target) {
      var self = this;
      setTimeout(function () {
        if (typeof self._callback === 'function' && target) {
          var rect = (typeof target.getBoundingClientRect === 'function') ? target.getBoundingClientRect() : { width: 0, height: 0 };
          self._callback([{ target: target, contentRect: rect, borderBoxSize: [{ inlineSize: rect.width, blockSize: rect.height }], contentBoxSize: [{ inlineSize: rect.width, blockSize: rect.height }] }], self);
        }
      }, 0);
    }
    unobserve() {}
    disconnect() {}
    takeRecords() { return []; }
  };
}
if (typeof globalThis.Window !== 'function') {
  var Window = function Window() { throw new TypeError('Illegal constructor'); };
  if (typeof EventTarget === 'function' && EventTarget.prototype) {
    Window.prototype = Object.create(EventTarget.prototype);
    Window.prototype.constructor = Window;
  }
  try { Object.setPrototypeOf(globalThis, Window.prototype); } catch (_e) {}
  globalThis.Window = Window;
}
if (typeof Element !== 'undefined' && Element.prototype) {
  Element.prototype.requestFullscreen = function () {
    if (typeof document !== 'undefined') {
      document._megiFullscreenElement = this;
      try { document.dispatchEvent(new Event('fullscreenchange')); } catch (_e) {}
    }
    return Promise.resolve();
  };
  Element.prototype.requestPointerLock = function () {};
}
if (typeof document !== 'undefined') {
  document.exitFullscreen = function () {
    document._megiFullscreenElement = null;
    try { document.dispatchEvent(new Event('fullscreenchange')); } catch (_e) {}
    return Promise.resolve();
  };
  Object.defineProperty(document, 'fullscreenElement', {
    get: function () { return document._megiFullscreenElement || null; },
    configurable: true,
  });
  Object.defineProperty(document, 'fullscreenEnabled', {
    get: function () { return true; },
    configurable: true,
  });
}

// Standard browser globals used for feature-detection (#1924/#1926/#1925/#1941/
// #1946/#1950/#1951/#1954-#1957/#1960/#1966/#1979). Deterministic no-op stubs
// keep real-site scripts running until the full APIs are implemented in Rust.
(function () {
  function define(name, value) {
    try { Object.defineProperty(globalThis, name, { value: value, writable: true, configurable: true }); } catch (e) {}
  }
  function StubCtor(name, parent) {
    function C() {}
    Object.defineProperty(C, 'name', { value: name });
    if (parent && parent.prototype) C.prototype = Object.create(parent.prototype);
    C.prototype.constructor = C;
    return C;
  }
  // WHATWG HTML §3.2.3: concrete HTML element constructors run the HTMLConstructor
  // steps through HTMLElement, carrying `new.target` so the registry can validate it.
  function HtmlElementCtor(name, parent) {
    function C() {
      if (typeof HTMLElement === 'function' && typeof Reflect !== 'undefined') {
        return Reflect.construct(HTMLElement, [], new.target);
      }
    }
    Object.defineProperty(C, 'name', { value: name });
    if (parent && parent.prototype) C.prototype = Object.create(parent.prototype);
    C.prototype.constructor = C;
    return C;
  }
  if (typeof Blob !== 'function') {
    // Function expressions, not declarations: the VM does not bind
    // block-level declarations (the block arm of the compiler must not
    // hoist them — doing so leaks bindings that break WPT fixtures).
    var utf8Encode = function (str) {
      var bytes = [];
      for (var i = 0; i < str.length; i++) {
        var c = str.charCodeAt(i);
        if (c < 0x80) { bytes.push(c); }
        else if (c < 0x800) { bytes.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f)); }
        else if (c >= 0xd800 && c <= 0xdbff && i + 1 < str.length) {
          var c2 = str.charCodeAt(++i);
          var cp = 0x10000 + (((c & 0x3ff) << 10) | (c2 & 0x3ff));
          bytes.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
        } else {
          bytes.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f));
        }
      }
      return bytes;
    };
    var utf8Decode = function (bytes) {
      var out = '';
      for (var i = 0; i < bytes.length; ) {
        var b0 = bytes[i++];
        if (b0 < 0x80) { out += String.fromCharCode(b0); }
        else if ((b0 & 0xe0) === 0xc0 && i < bytes.length) {
          var b1 = bytes[i++];
          out += String.fromCharCode(((b0 & 0x1f) << 6) | (b1 & 0x3f));
        } else if ((b0 & 0xf0) === 0xe0 && i + 1 < bytes.length) {
          var b1 = bytes[i++], b2 = bytes[i++];
          out += String.fromCharCode(((b0 & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f));
        } else if ((b0 & 0xf8) === 0xf0 && i + 2 < bytes.length) {
          var b1 = bytes[i++], b2 = bytes[i++], b3 = bytes[i++];
          var cp = (((b0 & 0x07) << 18) | ((b1 & 0x3f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f)) - 0x10000;
          out += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));
        } else {
          out += '\ufffd';
        }
      }
      return out;
    };
    var BlobCtor = function BlobCtor(parts, options) {
      var raw = [];
      var list = parts ? (Array.isArray(parts) ? parts : Array.from(parts)) : [];
      for (var i = 0; i < list.length; i++) {
        var part = list[i];
        if (part && part._bytes instanceof Uint8Array) {
          for (var j = 0; j < part._bytes.length; j++) raw.push(part._bytes[j]);
        } else if (typeof ArrayBuffer !== 'undefined' && part instanceof ArrayBuffer) {
          var v = new Uint8Array(part);
          for (var j = 0; j < v.length; j++) raw.push(v[j]);
        } else if (typeof ArrayBuffer !== 'undefined' && ArrayBuffer.isView && ArrayBuffer.isView(part)) {
          var v2 = new Uint8Array(part.buffer, part.byteOffset, part.byteLength);
          for (var j = 0; j < v2.length; j++) raw.push(v2[j]);
        } else {
          var enc = utf8Encode(String(part));
          for (var j = 0; j < enc.length; j++) raw.push(enc[j]);
        }
      }
      this._bytes = new Uint8Array(raw);
      this.size = this._bytes.length;
      this.type = options && options.type ? String(options.type).toLowerCase() : '';
    };
    BlobCtor.prototype.arrayBuffer = function () { return Promise.resolve(this._bytes.slice().buffer); };
    BlobCtor.prototype.bytes = function () { return Promise.resolve(this._bytes.slice()); };
    BlobCtor.prototype.text = function () { return Promise.resolve(utf8Decode(this._bytes)); };
    BlobCtor.prototype.slice = function (start, end, contentType) {
      var len = this._bytes.length;
      var s = start === undefined ? 0 : (start < 0 ? Math.max(len + start, 0) : Math.min(start, len));
      var e = end === undefined ? len : (end < 0 ? Math.max(len + end, 0) : Math.min(end, len));
      return new BlobCtor([this._bytes.slice(s, Math.max(s, e))], { type: contentType || '' });
    };
    BlobCtor.prototype.stream = function () {
      var bytes = this._bytes.slice();
      return typeof ReadableStream === 'function' ? new ReadableStream(bytes.length ? [bytes] : []) : null;
    };
    define('Blob', BlobCtor);
  }
  if (typeof File !== 'function') define('File', function File() { return new Blob(arguments[0] || [], {}); });
  if (typeof FileReader !== 'function') {
    define('FileReader', function FileReader() {
      this.result = null; this.error = null; this.readyState = 0;
      this.onload = null; this.onerror = null;
      this.readAsText = function () { this.readyState = 2; this.result = ''; if (this.onload) this.onload({ target: this }); };
      this.readAsArrayBuffer = function () { this.readyState = 2; this.result = new ArrayBuffer(0); if (this.onload) this.onload({ target: this }); };
      this.abort = function () {};
    });
  }
  if (typeof URL.createObjectURL !== 'function') {
    URL.createObjectURL = function () { return 'blob:megi/' + Math.random().toString(36).slice(2); };
    URL.revokeObjectURL = function () {};
  }
  if (typeof CSS !== 'function') define('CSS', function CSS() {});
  if (typeof CSS === 'function' && typeof CSS.supports !== 'function') {
    CSS.supports = function (prop, value) { return typeof value === 'undefined' ? !!prop : !!prop && !!value; };
  }
  // CSSOM §3.1 "serialize an identifier": NULL becomes U+FFFD, control characters and a
  // leading digit / lone "-" / dash-digit pair become hex escapes, characters outside
  // [0-9A-Za-z_-] and U+0080+ are backslash-escaped. Sites build selectors with it before
  // touching the DOM (github.com: `react-app[app-name="${CSS.escape(e)}"]`), so a missing
  // method aborts the caller instead of degrading.
  if (typeof CSS === 'function' && typeof CSS.escape !== 'function') {
    CSS.escape = function escape(value) {
      if (arguments.length === 0) throw new TypeError('CSS.escape requires 1 argument');
      const text = String(value);
      let out = '';
      for (let i = 0; i < text.length; i++) {
        const code = text.charCodeAt(i);
        if (code === 0) { out += '\uFFFD'; continue; }
        if ((code >= 0x1 && code <= 0x1f) || code === 0x7f) { out += '\\' + code.toString(16) + ' '; continue; }
        if (i === 0 && code >= 0x30 && code <= 0x39) { out += '\\' + code.toString(16) + ' '; continue; }
        if (i === 1 && code >= 0x30 && code <= 0x39 && text.charCodeAt(0) === 0x2d) { out += '\\' + code.toString(16) + ' '; continue; }
        if (i === 0 && code === 0x2d && text.length === 1) { out += '\\-'; continue; }
        const plain = code >= 0x80 || code === 0x2d /* - */ || code === 0x5f /* _ */ ||
          (code >= 0x30 && code <= 0x39) || (code >= 0x41 && code <= 0x5a) || (code >= 0x61 && code <= 0x7a);
        out += plain ? text.charAt(i) : '\\' + text.charAt(i);
      }
      return out;
    };
  }
  if (typeof screen === 'undefined') {
    define('screen', { width: 1280, height: 720, availWidth: 1280, availHeight: 720, colorDepth: 24, pixelDepth: 24 });
  }
  if (typeof NodeFilter === 'undefined') {
    define('NodeFilter', {
      FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3,
      SHOW_ALL: 0xFFFFFFFF, SHOW_ELEMENT: 0x1, SHOW_ATTRIBUTE: 0x2,
      SHOW_TEXT: 0x4, SHOW_CDATA_SECTION: 0x8, SHOW_ENTITY_REFERENCE: 0x10,
      SHOW_ENTITY: 0x20, SHOW_PROCESSING_INSTRUCTION: 0x40, SHOW_COMMENT: 0x80,
      SHOW_DOCUMENT: 0x100, SHOW_DOCUMENT_TYPE: 0x200,
      SHOW_DOCUMENT_FRAGMENT: 0x400, SHOW_NOTATION: 0x800
    });
  }
  if (typeof NodeList !== 'function') define('NodeList', StubCtor('NodeList'));

  // Missing constructors that many bundles feature-detect or instantiate.
  // Stubs are no-throw and minimal so bundles keep running instead of aborting.
  if (typeof Performance === 'undefined') {
    globalThis.Performance = function Performance() {};
    Performance.prototype = { now: function () { return (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now(); }, toJSON: function () { return {}; } };
    Performance.prototype.constructor = Performance;
  }
  // W3C User Timing Level 2 §3: performance.mark/measure and the
  // getEntries* accessors. Site bundles call mark() during bootstrap even when
  // they do not inspect the entries, so missing functions abort the script.
  if (typeof performance !== 'undefined' && typeof performance.now === 'function' &&
      typeof performance.mark !== 'function') {
    var userTimingEntries = [];
    var userTimingEntry = function (name, entryType, startTime, duration, detail) {
      var entry = {
        name: String(name),
        entryType: entryType,
        startTime: startTime,
        duration: duration
      };
      if (detail !== undefined) entry.detail = detail;
      entry.toJSON = function () {
        return { name: entry.name, entryType: entry.entryType, startTime: entry.startTime, duration: entry.duration };
      };
      return entry;
    };
    var userTimingFindMark = function (name) {
      for (var i = userTimingEntries.length - 1; i >= 0; i -= 1) {
        if (userTimingEntries[i].entryType === 'mark' && userTimingEntries[i].name === String(name)) {
          return userTimingEntries[i];
        }
      }
      return null;
    };
    var userTimingTime = function (value, fallback) {
      if (typeof value === 'number') return value;
      if (typeof value === 'string') {
        var mark = userTimingFindMark(value);
        if (mark) return mark.startTime;
      }
      return fallback;
    };
    performance.mark = function (name, options) {
      var startTime = performance.now();
      if (options && typeof options.startTime === 'number') startTime = options.startTime;
      var entry = userTimingEntry(name, 'mark', startTime, 0, options && options.detail);
      userTimingEntries.push(entry);
      return entry;
    };
    performance.measure = function (name, startOrOptions, endMark) {
      var options = startOrOptions && typeof startOrOptions === 'object' ? startOrOptions : null;
      var now = performance.now();
      var start = options ? userTimingTime(options.start, undefined) : userTimingTime(startOrOptions, 0);
      var end = options ? userTimingTime(options.end, undefined) : userTimingTime(endMark, now);
      if (start === undefined) start = 0;
      if (end === undefined) end = start + (typeof (options && options.duration) === 'number' ? options.duration : 0);
      if (!options && typeof startOrOptions === 'undefined' && typeof endMark === 'undefined') {
        start = 0;
        end = now;
      }
      var entry = userTimingEntry(name, 'measure', start, Math.max(0, end - start), options && options.detail);
      userTimingEntries.push(entry);
      return entry;
    };
    performance.clearMarks = function (name) {
      userTimingEntries = userTimingEntries.filter(function (entry) {
        return entry.entryType !== 'mark' || (typeof name !== 'undefined' && entry.name !== String(name));
      });
    };
    performance.clearMeasures = function (name) {
      userTimingEntries = userTimingEntries.filter(function (entry) {
        return entry.entryType !== 'measure' || (typeof name !== 'undefined' && entry.name !== String(name));
      });
    };
    performance.getEntries = function () { return userTimingEntries.slice(); };
    performance.getEntriesByType = function (type) {
      return userTimingEntries.filter(function (entry) { return entry.entryType === type; });
    };
    performance.getEntriesByName = function (name, type) {
      return userTimingEntries.filter(function (entry) {
        return entry.name === String(name) && (typeof type === 'undefined' || entry.entryType === type);
      });
    };
  }
  if (typeof WritableStream === 'undefined') {
    globalThis.WritableStream = class WritableStream {
      constructor() { this.locked = false; }
      getWriter() { return { write: function () { return Promise.resolve(); }, close: function () { return Promise.resolve(); }, abort: function () { return Promise.resolve(); }, releaseLock: function () {} }; }
      close() { return Promise.resolve(); }
      abort() { return Promise.resolve(); }
    };
  }
  if (typeof TransformStream === 'undefined') {
    globalThis.TransformStream = class TransformStream {
      constructor() { this.readable = {}; this.writable = {}; }
    };
  }
  if (typeof BroadcastChannel === 'undefined') {
    globalThis.BroadcastChannel = class BroadcastChannel {
      constructor(name) { this.name = name; this._listeners = {}; }
      addEventListener(type, fn) { (this._listeners[type] = this._listeners[type] || []).push(fn); }
      removeEventListener(type, fn) { if (this._listeners[type]) this._listeners[type] = this._listeners[type].filter(function (f) { return f !== fn; }); }
      dispatchEvent(e) { var fns = this._listeners[e && e.type] || []; for (var i = 0; i < fns.length; i++) try { fns[i](e); } catch (err) {} return true; }
      postMessage() {}
      close() {}
      onmessage = null;
      onmessageerror = null;
    };
  }
  if (typeof MessageChannel === 'undefined') {
    globalThis.MessageChannel = class MessageChannel {
      constructor() { this.port1 = { postMessage: function () {}, onmessage: null, start: function () {}, close: function () {} }; this.port2 = { postMessage: function () {}, onmessage: null, start: function () {}, close: function () {} }; }
    };
  }
  // Intl sub-constructors that are missing (PluralRules, ListFormat, etc.)
  if (typeof Intl !== 'undefined') {
    if (typeof Intl.PluralRules === 'undefined') Intl.PluralRules = function () { return { select: function () { return 'other'; }, selectRange: function () { return 'other'; }, resolvedOptions: function () { return {}; } }; };
    if (typeof Intl.ListFormat === 'undefined') Intl.ListFormat = function () { return { format: function (a) { return (a || []).join(', '); }, formatToParts: function () { return []; }, resolvedOptions: function () { return {}; } }; };
    if (typeof Intl.RelativeTimeFormat === 'undefined') Intl.RelativeTimeFormat = function () { return { format: function (v, u) { return v + ' ' + u; }, formatToParts: function () { return []; }, resolvedOptions: function () { return {}; } }; };
    if (typeof Intl.DisplayNames === 'undefined') Intl.DisplayNames = function () { return { of: function (v) { return String(v); }, resolvedOptions: function () { return {}; } }; };
    if (typeof Intl.Locale === 'undefined') Intl.Locale = function (tag) { this.baseName = tag || 'en-US'; };
  }


  // Tolerate null/undefined in Array.from and Object.fromEntries: many bundles
  // call them on values that are null only because a host API is missing
  // (bbc.com/clarin.com Next.js hydration). Spec says throw, but being lenient
  // prevents client-side exceptions that take down the whole page.
  (function () {
    var _from = Array.from;
    Array.from = function (o) {
      if (o == null) return [];
      return _from.apply(Array, arguments);
    };
    if (typeof Object.fromEntries === 'function') {
      var _fe = Object.fromEntries;
      Object.fromEntries = function (o) {
        if (o == null) return {};
        return _fe(o);
      };
    }
  })();


  


  // WHATWG DOM §4.7 Range: a minimal, non-throwing implementation so sites that
  // feature-detect or instantiate `Range`/`document.createRange` keep running
  // instead of aborting with `ReferenceError: Range is not defined` (#audit).
  if (typeof Range === 'undefined') {
    // Function expression, not a block declaration: this VM does not bind
    // block-level declarations outside their block (the Blob block above
    // documents the same pitfall), so `Range` used below (prototype setup,
    // globalThis.Range, cloneRange's `new Range()`) threw ReferenceError
    // and aborted the rest of this IIFE.
    var Range = function Range() {
      this.startContainer = null; this.startOffset = 0;
      this.endContainer = null; this.endOffset = 0;
      this.collapsed = true; this.commonAncestorContainer = null;
    };
    Range.prototype = {
      setStart: function (node, offset) { this.startContainer = node; this.startOffset = offset || 0; this.collapsed = false; return this; },
      setEnd: function (node, offset) { this.endContainer = node; this.endOffset = offset || 0; this.collapsed = false; return this; },
      setStartBefore: function (node) { this.startContainer = node && node.parentNode; this.startOffset = node ? Array.prototype.indexOf.call(node.parentNode && node.parentNode.childNodes || [], node) : 0; return this; },
      setStartAfter: function (node) { this.setStartBefore(node); this.startOffset = (this.startOffset || 0) + 1; return this; },
      setEndBefore: function (node) { this.setStartBefore(node); this.endContainer = this.startContainer; this.endOffset = this.startOffset; return this; },
      setEndAfter: function (node) { this.setStartAfter(node); this.endContainer = this.startContainer; this.endOffset = this.startOffset; return this; },
      selectNode: function (node) { this.setStartBefore(node); this.setEndAfter(node); return this; },
      selectNodeContents: function (node) { this.startContainer = node; this.startOffset = 0; this.endContainer = node; this.endOffset = node && node.childNodes ? node.childNodes.length : 0; this.collapsed = false; return this; },
      cloneRange: function () { var r = new Range(); r.startContainer = this.startContainer; r.startOffset = this.startOffset; r.endContainer = this.endContainer; r.endOffset = this.endOffset; r.collapsed = this.collapsed; return r; },
      deleteContents: function () {},
      extractContents: function () { return document.createDocumentFragment(); },
      cloneContents: function () { return document.createDocumentFragment(); },
      insertNode: function (node) {},
      surroundContents: function (node) {},
      collapse: function (toStart) { if (toStart) { this.endContainer = this.startContainer; this.endOffset = this.startOffset; } else { this.startContainer = this.endContainer; this.startOffset = this.endOffset; } this.collapsed = true; },
      compareBoundaryPoints: function () { return 0; },
      comparePoint: function () { return 0; },
      intersectsNode: function () { return false; },
      isPointInRange: function () { return false; },
      getBoundingClientRect: function () { return { top:0, left:0, bottom:0, right:0, width:0, height:0, x:0, y:0 }; },
      getClientRects: function () { return []; },
      toString: function () { return ''; },
      detach: function () {},
    };
    Range.prototype.constructor = Range;
    Object.defineProperty(Range.prototype, 'collapsed', { get: function () { return this.startContainer === this.endContainer && this.startOffset === this.endOffset; }, set: function (v) { } });
    globalThis.Range = Range;
    if (typeof document !== 'undefined' && typeof document.createRange !== 'function') {
      document.createRange = function () { return new Range(); };
    }
  }
  if (typeof StaticRange === 'undefined') { globalThis.StaticRange = Range; }

  // CSS Custom Highlight API: a no-op `Highlight`/`HighlightRegistry` so bundles
  // that feature-detect or instantiate them keep running instead of throwing
  // `ReferenceError: Highlight is not defined` (#audit).
  if (typeof Highlight === 'undefined') {
    // Function expression for the same block-binding reason as Range above.
    var Highlight = function Highlight() { this.size = 0; };
    Highlight.prototype = { add: function () {}, delete: function () { return false; }, clear: function () {}, has: function () { return false; }, entries: function () { return [][Symbol.iterator](); }, keys: function () { return [][Symbol.iterator](); }, values: function () { return [][Symbol.iterator](); }, forEach: function () {} };
    Highlight.prototype.constructor = Highlight;
    globalThis.Highlight = Highlight;
  }
  if (typeof CSS === 'undefined') { globalThis.CSS = {}; }
  // Belt-and-braces: never let this fill abort the rest of the IIFE.
  try {
    if (!CSS.highlights) {
    var __highlights = new Map();
    CSS.highlights = {
      set: function (name, h) { __highlights.set(name, h); return this; },
      get: function (name) { return __highlights.get(name); },
      has: function (name) { return __highlights.has(name); },
      delete: function (name) { return __highlights.delete(name); },
      clear: function () { __highlights.clear(); },
      keys: function () { return __highlights.keys(); },
      values: function () { return __highlights.values(); },
      entries: function () { return __highlights.entries(); },
      forEach: function (cb) { __highlights.forEach(cb); },
      get size() { return __highlights.size; },
    };
    }
  } catch (_e) {}
  if (typeof HTMLCollection !== 'function') define('HTMLCollection', StubCtor('HTMLCollection'));
  if (typeof DOMTokenList !== 'function') define('DOMTokenList', StubCtor('DOMTokenList'));
  if (typeof NamedNodeMap !== 'function') define('NamedNodeMap', StubCtor('NamedNodeMap'));
  // WHATWG DOM §4.4: node type constants are exposed on both the interface and prototype.
  var nodeConstants = {
    ELEMENT_NODE: 1, ATTRIBUTE_NODE: 2, TEXT_NODE: 3, CDATA_SECTION_NODE: 4,
    ENTITY_REFERENCE_NODE: 5, ENTITY_NODE: 6, PROCESSING_INSTRUCTION_NODE: 7,
    COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_TYPE_NODE: 10,
    DOCUMENT_FRAGMENT_NODE: 11, NOTATION_NODE: 12
  };
  var legacyNode = typeof Node !== 'undefined' ? Node : null;
  if (typeof Node !== 'function') {
    var NodeCtor = function Node() {
      throw new DOMException('Illegal constructor', 'TypeError');
    };
    NodeCtor.prototype = {};
    if (legacyNode) {
      Object.getOwnPropertyNames(legacyNode).forEach(function (key) {
        NodeCtor[key] = legacyNode[key];
      });
    }
    define('Node', NodeCtor);
  }
  for (var nodeType in nodeConstants) {
    if (typeof Node[nodeType] !== 'number') Node[nodeType] = nodeConstants[nodeType];
    if (typeof Node.prototype[nodeType] !== 'number') Node.prototype[nodeType] = nodeConstants[nodeType];
  }
  if (typeof EventTarget === 'function' && EventTarget.prototype && Object.getPrototypeOf(Node.prototype) !== EventTarget.prototype) {
    try { Object.setPrototypeOf(Node.prototype, EventTarget.prototype); } catch (_e) {}
  }
  if (typeof Node === 'function' && Node.prototype && typeof document !== 'undefined' && typeof document.createDocumentFragment === 'function') {
    try {
      var __sampleNode = document.createDocumentFragment();
      ['insertBefore', 'appendChild', 'removeChild', 'replaceChild', 'cloneNode', 'contains', 'compareDocumentPosition', 'getRootNode'].forEach(function (m) {
        if (typeof Node.prototype[m] !== 'function' && typeof __sampleNode[m] === 'function') {
          Node.prototype[m] = __sampleNode[m];
        }
      });
    } catch (_e) {}
  }
  if (typeof Node === 'function' && Node.prototype && typeof Object.getOwnPropertyDescriptor(Node.prototype, 'baseURI') === 'undefined') {
    Object.defineProperty(Node.prototype, 'baseURI', {
      get: function () {
        if (typeof document !== 'undefined' && document.baseURI) return document.baseURI;
        return typeof location !== 'undefined' ? location.href : '';
      },
      configurable: true
    });
  }
  if (typeof Element === 'function' && Element.prototype && typeof Node === 'function' && Node.prototype && Node.prototype.isPrototypeOf && !Node.prototype.isPrototypeOf(Element.prototype)) {
    try { Object.setPrototypeOf(Element.prototype, Node.prototype); } catch (_e) {}
  }
  if (typeof Element === 'function' && Element.prototype && typeof document !== 'undefined' && typeof document.createElement === 'function') {
    try {
      var __sampleEl = document.createElement('div');
      ['setAttribute', 'getAttribute', 'hasAttribute', 'removeAttribute', 'toggleAttribute', 'querySelector', 'querySelectorAll', 'getElementsByTagName', 'getElementsByClassName', 'getBoundingClientRect', 'getClientRects', 'focus', 'blur'].forEach(function (m) {
        if (typeof Element.prototype[m] !== 'function' && typeof __sampleEl[m] === 'function') {
          Element.prototype[m] = __sampleEl[m];
        }
      });
    } catch (_e) {}
  }
  if (typeof EventTarget === 'function' && EventTarget.prototype && typeof document !== 'undefined' && typeof document.createDocumentFragment === 'function') {
    try {
      var __sampleTarget = document.createDocumentFragment();
      ['addEventListener', 'removeEventListener', 'dispatchEvent'].forEach(function (m) {
        if (typeof EventTarget.prototype[m] !== 'function' && typeof __sampleTarget[m] === 'function') {
          EventTarget.prototype[m] = __sampleTarget[m];
        }
      });
    } catch (_e) {}
  }
  if (typeof DOMParser !== 'function') {
    function DOMParser() {}
    DOMParser.prototype.parseFromString = function () { return {}; };
    define('DOMParser', DOMParser);
  }
  if (typeof CharacterData !== 'function') define('CharacterData', StubCtor('CharacterData', typeof Node !== 'undefined' ? Node : null));
  if (typeof CDATASection !== 'function') define('CDATASection', StubCtor('CDATASection', typeof CharacterData !== 'undefined' ? CharacterData : (typeof Text !== 'undefined' ? Text : null)));
  if (typeof CustomEvent === 'function' && CustomEvent.prototype && typeof CustomEvent.prototype.initCustomEvent !== 'function') {
    CustomEvent.prototype.initCustomEvent = function (type, bubbles, cancelable, detail) {
      if (typeof this.initEvent === 'function') this.initEvent(type, bubbles, cancelable);
      try {
        Object.defineProperty(this, 'detail', { value: detail === undefined ? null : detail, configurable: true, writable: true });
      } catch (_e) {
        this.detail = detail === undefined ? null : detail;
      }
    };
  }
  // WHATWG HTML §4.11.2: `<slot>` is exposed as HTMLSlotElement and `name` reflects the attribute.
  if (typeof HTMLSlotElement !== 'function') {
    function HTMLSlotElement() { throw new DOMException('Illegal constructor', 'TypeError'); }
    HTMLSlotElement.prototype = Object.create(typeof HTMLElement === 'function' ? HTMLElement.prototype : Element.prototype);
    Object.defineProperty(HTMLSlotElement.prototype, 'constructor', { value: HTMLSlotElement, configurable: true });
    Object.defineProperty(HTMLSlotElement.prototype, 'name', {
      get: function () { return this.getAttribute ? (this.getAttribute('name') || '') : ''; },
      set: function (value) { this.setAttribute('name', String(value)); },
      configurable: true
    });
    define('HTMLSlotElement', HTMLSlotElement);
  }
  if (typeof HTMLSlotElement === 'function' && typeof globalThis.__megi_slot_assigned_nodes_native === 'function') {
    var nativeAssignedNodes = globalThis.__megi_slot_assigned_nodes_native;
    HTMLSlotElement.prototype.assignedNodes = function (options) {
      return nativeAssignedNodes.call(this, options || {});
    };
    HTMLSlotElement.prototype.assignedElements = function (options) {
      var nodes = nativeAssignedNodes.call(this, options || {});
      return Array.prototype.filter.call(nodes, function (node) { return node.nodeType === 1; });
    };
  }
  if (typeof DocumentFragment !== 'function') define('DocumentFragment', StubCtor('DocumentFragment', typeof Node !== 'undefined' ? Node : null));
  // WHATWG DOM §4.2: importNode is cloneNode into the current document. The offline
  // runner's document is already the owner, so delegation preserves node identity.
  if (typeof document !== 'undefined' && typeof document.importNode !== 'function') {
    document.importNode = function (node, deep) { return node.cloneNode(deep !== false); };
  }
  // WHATWG DOM §4.9: `ShadowRoot` inherits from DocumentFragment and has no public constructor.
  if (typeof ShadowRoot !== 'function') {
    function ShadowRoot() { throw new DOMException('Illegal constructor', 'TypeError'); }
    ShadowRoot.prototype = Object.create(typeof DocumentFragment === 'function' ? DocumentFragment.prototype : null);
    Object.defineProperty(ShadowRoot.prototype, 'constructor', { value: ShadowRoot, configurable: true });
    define('ShadowRoot', ShadowRoot);
  }
  // WHATWG DOM §4.9: an open shadow tree without a focused descendant has no
  // activeElement, and an unstyled tree has an empty StyleSheetList.
  if (typeof ShadowRoot === 'function') {
    Object.defineProperty(ShadowRoot.prototype, 'activeElement', { get: function () { return null; }, configurable: true });
    Object.defineProperty(ShadowRoot.prototype, 'styleSheets', { get: function () { return []; }, configurable: true });
  }
  // WHATWG DOM §4.9: attachShadow validates `mode`, rejects a second attach and
  // disallows non-safelisted elements. The native entry point only creates the root.
  if (typeof Element !== 'undefined' && Element.prototype && typeof globalThis.__megi_attach_shadow_native === 'function') {
    var nativeAttachShadow = globalThis.__megi_attach_shadow_native;
    Element.prototype.attachShadow = function (init) {
      if (!init || typeof init !== 'object' || (init.mode !== 'open' && init.mode !== 'closed')) {
        throw new TypeError('attachShadow: mode must be "open" or "closed"');
      }
      if (Object.prototype.hasOwnProperty.call(this, '__megi_shadow_attached__')) {
        throw new DOMException('Element already hosts a shadow tree', 'InvalidStateError');
      }
      var disallowed = globalThis.ATTACHSHADOW_DISALLOWED_ELEMENTS || [];
      if (typeof this.localName === 'string' && disallowed.indexOf(this.localName.toLowerCase()) >= 0) {
        throw new DOMException('attachShadow is not allowed on this element', 'NotSupportedError');
      }
      Object.defineProperty(this, '__megi_shadow_attached__', { value: true, configurable: false });
      var root = nativeAttachShadow.call(this, init);
      // WHATWG DOM §4.9: `ShadowRoot.host` is the element that owns the tree.
      Object.defineProperty(root, '__megi_shadow_host__', { value: this, configurable: false });
      return root;
    };
  }
  if (typeof ShadowRoot === 'function' && ShadowRoot.prototype) {
    Object.defineProperty(ShadowRoot.prototype, 'host', {
      get: function () { return this.__megi_shadow_host__ || null; },
      configurable: true
    });
  }
  if (typeof Element !== 'undefined' && Element.prototype && typeof globalThis.__megi_shadow_root_native === 'function') {
    var nativeShadowRoot = globalThis.__megi_shadow_root_native;
    Object.defineProperty(Element.prototype, 'shadowRoot', {
      get: function () { return nativeShadowRoot.call(this); },
      configurable: true
    });
  }
  if (typeof Text !== 'function') define('Text', StubCtor('Text'));
  // WHATWG DOM §4.9.2: Slotable.assignedSlot is shared by Element and Text wrappers;
  // the native returns null for closed trees and for nodes without a shadow parent.
  if (typeof globalThis.__megi_assigned_slot_native === 'function') {
    var nativeAssignedSlot = globalThis.__megi_assigned_slot_native;
    var slotableGetter = function () { return nativeAssignedSlot.call(this); };
    Object.defineProperty(Element.prototype, 'assignedSlot', {
      get: slotableGetter, configurable: true
    });
    Object.defineProperty(Text.prototype, 'assignedSlot', {
      get: slotableGetter, configurable: true
    });
  }
  if (typeof Comment !== 'function') define('Comment', StubCtor('Comment'));
  if (typeof Attr !== 'function') define('Attr', StubCtor('Attr'));
  if (typeof DocumentType !== 'function') define('DocumentType', StubCtor('DocumentType', typeof Node !== 'undefined' ? Node : null));
  if (typeof ProcessingInstruction !== 'function') define('ProcessingInstruction', StubCtor('ProcessingInstruction', typeof Node !== 'undefined' ? Node : null));
  if (typeof Document !== 'function') define('Document', StubCtor('Document'));
  // WHATWG DOM §4.4: the `document` object is a Document, so its [[Prototype]] is
  // `Document.prototype` and `document instanceof Document` holds. The native host
  // object is built before this prelude defines the interface, so link it here; without
  // the link libraries take the wrong branch (Primer's popover polyfill calls
  // `document.prepend(node)` and the bundle dies with "not a callable function").
  if (typeof Document === 'function' && Document.prototype && typeof document !== 'undefined') {
    try {
      if (Object.getPrototypeOf(document) !== Document.prototype) {
        Object.setPrototypeOf(document, Document.prototype);
      }
    } catch (e) {}
  }
  if (typeof Document === 'function' && Document.prototype) {
    if (typeof Document.prototype.createEvent !== 'function') {
      Document.prototype.createEvent = function (type) {
        var name = String(type || '').toLowerCase();
        if (name === 'customevent' && typeof CustomEvent === 'function') {
          return new CustomEvent('');
        }
        if ((name === 'mouseevent' || name === 'mouseevents') && typeof MouseEvent === 'function') {
          return new MouseEvent('');
        }
        if ((name === 'keyboardevent' || name === 'keyevents') && typeof KeyboardEvent === 'function') {
          return new KeyboardEvent('');
        }
        if ((name === 'uievent' || name === 'uievents') && typeof UIEvent === 'function') {
          return new UIEvent('');
        }
        return new Event('');
      };
    }
  }
  if (typeof Element === 'function' && Element.prototype) {
    function splitNsName(qname) {
      var s = String(qname || '');
      var idx = s.indexOf(':');
      return idx >= 0 ? s.slice(idx + 1) : s;
    }
    if (typeof Element.prototype.setAttributeNS !== 'function') {
      Element.prototype.setAttributeNS = function (ns, qname, value) {
        var local = splitNsName(qname);
        if (!this.__megi_ns_attrs) { this.__megi_ns_attrs = Object.create(null); }
        var key = String(ns || '') + '\0' + local;
        this.__megi_ns_attrs[key] = { qname: String(qname), value: String(value) };
        this.setAttribute(local, String(value));
      };
    }
    if (typeof Element.prototype.getAttributeNS !== 'function') {
      Element.prototype.getAttributeNS = function (ns, localName) {
        var key = String(ns || '') + '\0' + String(localName);
        if (this.__megi_ns_attrs && key in this.__megi_ns_attrs) {
          return this.__megi_ns_attrs[key].value;
        }
        return this.getAttribute(localName);
      };
    }
    if (typeof Element.prototype.hasAttributeNS !== 'function') {
      Element.prototype.hasAttributeNS = function (ns, localName) {
        var key = String(ns || '') + '\0' + String(localName);
        if (this.__megi_ns_attrs && key in this.__megi_ns_attrs) {
          return true;
        }
        return this.hasAttribute(localName);
      };
    }
    if (typeof Element.prototype.removeAttributeNS !== 'function') {
      Element.prototype.removeAttributeNS = function (ns, localName) {
        var key = String(ns || '') + '\0' + String(localName);
        if (this.__megi_ns_attrs && key in this.__megi_ns_attrs) {
          delete this.__megi_ns_attrs[key];
        }
        this.removeAttribute(localName);
      };
    }
  }
  if (typeof SVGElement !== 'function') define('SVGElement', StubCtor('SVGElement', typeof Element !== 'undefined' ? Element : null));
  // WHATWG HTML §3.2.6: every element has an interface object. Sites run direct
  // `instanceof` checks against them (`e instanceof HTMLMetaElement`), so a missing global
  // is a `ReferenceError` inside a callback, not a harmless false.
  var htmlNames = ['HTMLDivElement','HTMLAnchorElement','HTMLInputElement','HTMLButtonElement',
    'HTMLFormElement','HTMLTableElement','HTMLCanvasElement','HTMLVideoElement','HTMLAudioElement',
    'HTMLScriptElement','HTMLLinkElement','HTMLSpanElement','HTMLImageElement','HTMLUListElement',
    'HTMLOListElement','HTMLLIElement','HTMLSelectElement','HTMLTextAreaElement','HTMLParagraphElement',
    'HTMLAddressElement','HTMLQuoteElement','HTMLUnknownElement','HTMLHtmlElement','HTMLHeadElement',
    'HTMLBodyElement','HTMLMetaElement','HTMLTitleElement','HTMLBaseElement','HTMLStyleElement',
    'HTMLTemplateElement','HTMLTableRowElement','HTMLTableCellElement','HTMLTableSectionElement',
    'HTMLTableCaptionElement','HTMLTableColElement','HTMLHeadingElement','HTMLPreElement',
    'HTMLLabelElement','HTMLFieldSetElement','HTMLLegendElement','HTMLOptionElement',
    'HTMLOptGroupElement','HTMLDataListElement','HTMLOutputElement','HTMLProgressElement',
    'HTMLMeterElement','HTMLDetailsElement','HTMLDialogElement','HTMLIFrameElement',
    'HTMLMediaElement','HTMLSourceElement','HTMLTrackElement','HTMLPictureElement',
    'HTMLObjectElement','HTMLMapElement','HTMLAreaElement','HTMLModElement','HTMLTimeElement',
    'HTMLDataElement','HTMLDListElement','HTMLMenuElement','HTMLEmbedElement','HTMLBRElement',
    'HTMLHRElement','HTMLMainElement','HTMLNavElement'];
  htmlNames.forEach(function (n) {
    if (typeof globalThis[n] !== 'function') define(n, HtmlElementCtor(n, typeof HTMLElement !== 'undefined' ? HTMLElement : Element));
  });
  if (typeof escape !== 'function') {
    define('escape', function (s) { return encodeURI(String(s)).replace(/!/g, '%21').replace(/'/g, '%27').replace(/\(/g, '%28').replace(/\)/g, '%29'); });
  }
  if (typeof unescape !== 'function') define('unescape', function (s) { return decodeURI(String(s).replace(/%([0-9A-Fa-f]{2})/g, '%$1')); });
  if (typeof close !== 'function') define('close', function () {});
  if (typeof scroll !== 'function') define('scroll', typeof scrollTo === 'function' ? scrollTo : function () {});
  if (typeof getSelection !== 'function') define('getSelection', function () { return { toString: function () { return ''; }, rangeCount: 0 }; });
  if (typeof frames === 'undefined') define('frames', globalThis);
  if (typeof name === 'undefined') define('name', '');
  if (typeof opener === 'undefined') define('opener', null);
  if (typeof length === 'undefined') define('length', 0);
  if (typeof console !== 'undefined') {
    if (typeof console.trace !== 'function') console.trace = function () {};
    if (typeof console.group !== 'function') console.group = function () {};
    if (typeof console.groupEnd !== 'function') console.groupEnd = function () {};
  }
  if (typeof document !== 'undefined') {
    if (typeof document.open !== 'function') document.open = function () { return document; };
    if (typeof document.baseURI === 'undefined') Object.defineProperty(document, 'baseURI', { get: function () { return document.URL || location.href; }, configurable: true });
    if (typeof document.referrer === 'undefined') Object.defineProperty(document, 'referrer', { value: '', configurable: true });
  }
  if (typeof history !== 'undefined' && typeof history.scrollRestoration === 'undefined') {
    Object.defineProperty(history, 'scrollRestoration', { value: 'auto', writable: true, configurable: true });
  }
  if (typeof navigator !== 'undefined' && typeof navigator.cookieEnabled === 'undefined') {
    Object.defineProperty(navigator, 'cookieEnabled', { value: true, configurable: true });
  }
  if (typeof Element !== 'undefined' && typeof Element.prototype.getAnimations !== 'function') {
    Element.prototype.getAnimations = function () { return []; };
  }
})();

// Geometry, document collections, cookie access, Intl, fetch members and event
// cancellation from real-site probes (#1944/#1945/#1947/#1952/#1965/#1970/#1971).
(function () {
  if (typeof globalThis.Window !== 'function') {
  var Window = function Window() { throw new TypeError('Illegal constructor'); };
  if (typeof EventTarget === 'function' && EventTarget.prototype) {
    Window.prototype = Object.create(EventTarget.prototype);
    Window.prototype.constructor = Window;
  }
  try { Object.setPrototypeOf(globalThis, Window.prototype); } catch (_e) {}
  globalThis.Window = Window;
}
// DOM 7.1: DOMTokenList value-iterator members (iterable<DOMString>).
if (typeof __MegiClassListProto !== 'undefined') {
  var __tokenProto = __MegiClassListProto;
  if (typeof __tokenProto.forEach !== 'function') {
    __tokenProto.forEach = function (callback, thisArg) {
      for (var i = 0, n = this.length; i < n; i += 1) {
        callback.call(thisArg, this.item(i), i, this);
      }
    };
  }
  if (typeof __tokenProto.entries !== 'function') {
    __tokenProto.entries = function () {
      var self = this, i = 0;
      var it = { next: function () {
        return i < self.length
          ? { value: [i, self.item(i++)], done: false }
          : { value: undefined, done: true };
      } };
      it[Symbol.iterator] = function () { return this; };
      return it;
    };
  }
  if (typeof __tokenProto.keys !== 'function') {
    __tokenProto.keys = function () {
      var self = this, i = 0;
      return { next: function () { return i < self.length ? { value: i++, done: false } : { value: undefined, done: true }; } };
    };
  }
  if (typeof __tokenProto.values !== 'function') {
    __tokenProto.values = function () { return this[Symbol.iterator](); };
  }
}
// HTML 4.8.1: createElement validates its tag name (InvalidCharacterError).
if (typeof document !== 'undefined' && typeof document.createElement === 'function' && !document.createElement.__megiValidated) {
  (function () {
    var original = document.createElement;
    var validated = function (name) {
      var tag = String(name);
      var valid = tag.length > 0 && /[A-Za-z]/.test(tag.charAt(0));
      for (var i = 0; valid && i < tag.length; i += 1) {
        if (!/[A-Za-z0-9._:-]/.test(tag.charAt(i))) { valid = false; }
      }
      if (!valid) {
        var error = new Error('InvalidCharacterError: "' + tag + '" is not a valid tag name');
        error.name = 'InvalidCharacterError';
        throw error;
      }
      return original.call(document, tag);
    };
    validated.__megiValidated = true;
    document.createElement = validated;
  })();
}
// WebIDL boolean reflection: input.checked coerces to boolean and keeps a
// shadow (__checked) so the content attribute stays the default.
if (typeof HTMLInputElement === 'function' && HTMLInputElement.prototype &&
    typeof Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'checked') === 'undefined') {
  Object.defineProperty(HTMLInputElement.prototype, 'checked', {
    configurable: true,
    get: function () {
      return Object.prototype.hasOwnProperty.call(this, '__checked')
        ? !!this.__checked
        : this.hasAttribute('checked');
    },
    set: function (value) { this.__checked = !!value; }
  });
}
// Storage key(index): the map has no order, so insertion order is mirrored
// here by wrapping the mutators (HTML 12.2).
['localStorage', 'sessionStorage'].forEach(function (name) {
  var storage = typeof globalThis[name] !== 'undefined' ? globalThis[name] : null;
  if (!storage || typeof storage.key === 'function') { return; }
  var order = [];
  var set = storage.setItem;
  var remove = storage.removeItem;
  var clear = storage.clear;
  storage.setItem = function (key, value) {
    var k = String(key);
    if (order.indexOf(k) < 0) { order.push(k); }
    return set.call(storage, k, value);
  };
  storage.removeItem = function (key) {
    var k = String(key);
    var at = order.indexOf(k);
    if (at >= 0) { order.splice(at, 1); }
    return remove.call(storage, k);
  };
  storage.clear = function () {
    order.length = 0;
    return clear.call(storage);
  };
  storage.key = function (index) {
    var i = Number(index) | 0;
    return i >= 0 && i < order.length ? order[i] : null;
  };
});
// HTML 7.8.1: pushState/replaceState validate before touching the entry:
// the URL must be same-origin and the state is capped like storage.
(function () {
  if (typeof history === 'undefined' || typeof history.pushState !== 'function' ||
      history.pushState.__megiChecked) { return; }
  var push = history.pushState;
  var replace = history.replaceState;
  var MAX_STATE = 1024 * 1024;
  function checked(original, args) {
    var url = args.length > 2 && args[2] != null ? String(args[2]) : '';
    if (url !== '' && typeof location !== 'undefined') {
      var resolved = url;
      try { resolved = new URL(url, String(location.href)).href; } catch (e) { resolved = url; }
      var origin = String(location.origin);
      if (origin !== 'null' && resolved.indexOf(origin + '/') !== 0 && resolved !== origin) {
        var security = new Error('SecurityError: the history URL is not same-origin');
        security.name = 'SecurityError';
        throw security;
      }
    }
    var state = args.length > 0 ? args[0] : null;
    var json = '';
    try { json = JSON.stringify(state); } catch (e) { json = ''; }
    if (json && json.length > MAX_STATE) {
      var quota = new Error('QuotaExceededError: the history state is too large');
      quota.name = 'QuotaExceededError';
      throw quota;
    }
    return original.apply(history, args);
  }
  var pushChecked = function () { return checked(push, arguments); };
  pushChecked.__megiChecked = true;
  var replaceChecked = function () { return checked(replace, arguments); };
  replaceChecked.__megiChecked = true;
  history.pushState = pushChecked;
  history.replaceState = replaceChecked;
})();
// CSS Font Loading 4: document.fonts is a FontFaceSet, which is an
// EventTarget (its ready/loading events need addEventListener).
if (typeof document !== 'undefined' && document.fonts && typeof EventTarget === 'function') {
  if (typeof globalThis.FontFaceSet !== 'function') {
    var __FontFaceSet = function () { throw new TypeError('Illegal constructor'); };
    __FontFaceSet.prototype = Object.create(EventTarget.prototype);
    __FontFaceSet.prototype.constructor = __FontFaceSet;
    globalThis.FontFaceSet = __FontFaceSet;
  }
  if (!(document.fonts instanceof FontFaceSet)) {
    try { Object.setPrototypeOf(document.fonts, FontFaceSet.prototype); } catch (_e) {}
  }
}
// CSS Font Loading 2-4: FontFace and the FontFaceSet collection surface.
(function () {
  if (typeof document === 'undefined' || !document.fonts) { return; }
  var fonts = document.fonts;
  var userFaces = [];

  if (typeof globalThis.FontFace !== 'function' || !globalThis.FontFace.prototype.__isFace) {
    var FontFace = function (family, source, descriptors) {
      if (!(this instanceof FontFace)) {
        throw new TypeError("Constructor FontFace requires 'new'");
      }
      this.family = String(family);
      this.source = String(source);
      this.style = descriptors && descriptors.style ? String(descriptors.style) : 'normal';
      this.weight = descriptors && descriptors.weight ? String(descriptors.weight) : 'normal';
      this.status = 'unloaded';
      this.__descriptors = descriptors || {};
      this.loaded = Promise.resolve(this);
    };
    FontFace.prototype.load = function () {
      var face = this;
      var localFamily = null;
      if (this.source.slice(0, 6) === 'local(' && this.source.charAt(this.source.length - 1) === ')') {
        localFamily = this.source.slice(6, -1).trim();
        if (localFamily.length > 1 &&
            (localFamily.charAt(0) === '"' || localFamily.charAt(0) === "'")) {
          localFamily = localFamily.slice(1, -1);
        }
      }
      var available = localFamily !== null &&
        typeof __megiFontAvailable === 'function' &&
        __megiFontAvailable(localFamily);
      if (available) {
        this.status = 'loaded';
        this.loaded = Promise.resolve(this);
      } else {
        this.status = 'error';
        var error = new Error('NetworkError: the font source could not be loaded');
        error.name = 'NetworkError';
        this.loaded = Promise.reject(error);
      }
      return this.loaded.then(function (value) { return value; }, function (reason) {
        var rejected = new Error(String(reason && reason.message || reason));
        rejected.name = 'NetworkError';
        throw rejected;
      });
    };
    FontFace.prototype.__isFace = true;
    globalThis.FontFace = FontFace;
  }

  function cssFaces() {
    if (typeof __megiDeclaredFonts !== 'function') { return []; }
    var out = [];
    var declared = __megiDeclaredFonts();
    for (var i = 0; i < declared.length; i += 1) {
      var d = declared[i];
      var face = new FontFace(d.family, d.source);
      face.status = 'unloaded';
      face.__cssConnected = true;
      face.__unicodeRanges = d.unicode_ranges || [];
      out.push(face);
    }
    return out;
  }
  function allFaces() { return cssFaces().concat(userFaces); }
  function findFace(face) {
    for (var i = 0; i < userFaces.length; i += 1) {
      if (userFaces[i] === face) { return i; }
    }
    return -1;
  }

  Object.defineProperty(fonts, 'size', {
    configurable: true,
    get: function () { return allFaces().length; }
  });
  fonts.add = function (face) {
    if (face && face.__cssConnected) {
      var error = new Error('InvalidModificationError: CSS-connected faces cannot be modified');
      error.name = 'InvalidModificationError';
      throw error;
    }
    if (!face || !face.__isFace) { throw new TypeError('add() expects a FontFace'); }
    if (findFace(face) < 0) { userFaces.push(face); }
    return fonts;
  };
  fonts.delete = function (face) {
    if (face && face.__cssConnected) { return false; }
    var at = findFace(face);
    if (at < 0) { return false; }
    // No Array.prototype.splice in this VM: rebuild in place.
    var kept = [];
    for (var i = 0; i < userFaces.length; i += 1) {
      if (i !== at) { kept.push(userFaces[i]); }
    }
    while (userFaces.length > 0) { userFaces.pop(); }
    for (i = 0; i < kept.length; i += 1) { userFaces.push(kept[i]); }
    return true;
  };
  fonts.clear = function () { while (userFaces.length > 0) { userFaces.pop(); } };
  fonts.has = function (face) {
    return findFace(face) >= 0 || (face && face.__cssConnected === true);
  };
  fonts.forEach = function (callback, thisArg) {
    var faces = allFaces();
    for (var i = 0; i < faces.length; i += 1) {
      callback.call(thisArg, faces[i], faces[i], fonts);
    }
  };
  fonts.values = function () { return allFaces()[Symbol.iterator](); };
  fonts.keys = function () { return allFaces()[Symbol.iterator](); };
  fonts.entries = function () { return allFaces().map(function (f) { return [f, f]; })[Symbol.iterator](); };
  fonts[Symbol.iterator] = function () { return allFaces()[Symbol.iterator](); };

  function dispatch(type, faces) {
    var event = { type: type, fontfaces: faces, target: fonts };
    fonts.dispatchEvent(event);
    var handler = fonts['on' + type];
    if (typeof handler === 'function') { handler.call(fonts, event); }
  }
  fonts.onloading = null;
  fonts.onloadingdone = null;
  fonts.onloadingerror = null;
  var nativeLoad = fonts.load;
  fonts.load = function (font) {
    var matching = allFaces();
    var failed = [];
    for (var i = 0; i < matching.length; i += 1) {
      var face = matching[i];
      if (face.status === 'unloaded' && typeof face.load === 'function') {
        face.load().then(function () {}, function () {});
      }
      if (face.status === 'error') { failed.push(face); }
    }
    if (typeof nativeLoad === 'function') { nativeLoad.call(fonts, font); }
    dispatch('loadingdone', []);
    if (failed.length) { dispatch('loadingerror', failed); }
    return Promise.resolve(matching.filter(function (face) {
      return face.status === 'loaded';
    }));
  };

  var nativeCheck = fonts.check;
  fonts.check = function (font, text) {
    var shorthand = String(font == null ? '' : font).trim();
    // A font shorthand needs a size token; 'not a font' has none (CSS Fonts 3 2).
    if (!/(^|[\s])(italic|oblique|small-caps|bold|bolder|lighter|[1-9]00)([\s]|$)/.test(shorthand) &&
        !/(^|[\s])[0-9.]+([a-z%]*)([\s/]|$)/.test(shorthand)) {
      var error = new Error('SyntaxError: could not parse font shorthand');
      error.name = 'SyntaxError';
      throw error;
    }
    return typeof nativeCheck === 'function' ? nativeCheck.call(fonts, font, text) : true;
  };
})();
// HTML 4.5.1 HTMLHyperlinkElementUtils: anchor/area expose the URL
// components of their href (absolute when the attribute is relative).
if (typeof HTMLAnchorElement === 'function' && HTMLAnchorElement.prototype) {
  (function () {
    var names = ['origin', 'protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'];
    var protos = [HTMLAnchorElement.prototype];
    if (typeof HTMLAreaElement === 'function' && HTMLAreaElement.prototype) {
      protos.push(HTMLAreaElement.prototype);
    }
    protos.forEach(function (proto) {
      Object.defineProperty(proto, 'href', {
        configurable: true,
        get: function () {
          if (!this.hasAttribute || !this.hasAttribute('href')) { return ''; }
          var base = typeof location !== 'undefined' ? String(location.href) : 'about:blank';
          return new URL(String(this.getAttribute('href')), base).href;
        },
        set: function (value) { this.setAttribute('href', String(value)); }
      });
      names.forEach(function (name) {
        if (Object.getOwnPropertyDescriptor(proto, name)) { return; }
        Object.defineProperty(proto, name, {
          configurable: true,
          get: function () {
            if (!this.hasAttribute || !this.hasAttribute('href')) { return ''; }
            var base = typeof location !== 'undefined' ? String(location.href) : 'about:blank';
            return new URL(String(this.getAttribute('href')), base)[name];
          },
          set: function (value) {
            var base = typeof location !== 'undefined' ? String(location.href) : 'about:blank';
            if (!this.hasAttribute || !this.hasAttribute('href')) { return; }
            var parts = new URL(String(this.getAttribute('href')), base);
            var text = String(value);
            var out = parts.href;
            if (name === 'hash' || name === 'search') {
              var marker = name === 'hash' ? '#' : '?';
              var hash_at = out.indexOf('#');
              var search_at = out.indexOf('?');
              var cut = name === 'hash'
                ? (hash_at < 0 ? out.length : hash_at)
                : (search_at < 0 ? (hash_at < 0 ? out.length : hash_at) : search_at);
              var head = out.substring(0, cut);
              var tail = name === 'hash' ? parts.search : '';
              if (name === 'hash' && search_at >= 0 && hash_at >= 0) { tail = parts.search; }
              if (text === '') { out = head + (name === 'search' ? parts.hash : ''); }
              else {
                if (text.charAt(0) !== marker) { text = marker + text; }
                out = name === 'hash'
                  ? head + tail + text
                  : head + text + parts.hash;
              }
            } else if (name === 'username' || name === 'password') {
              var uName = name === 'username' ? text : parts.username;
              var uPass = name === 'password' ? text : parts.password;
              var uCreds = uName ? uName + (uPass ? ':' + uPass : '') + '@' : '';
              out = parts.protocol + '//' + uCreds + parts.hostname +
                (parts.port ? ':' + parts.port : '') + parts.pathname + parts.search + parts.hash;
            } else if (name === 'pathname') {
              var pre = parts.origin === 'null' ? parts.protocol : parts.origin;
              out = pre + (text.charAt(0) === '/' ? text : '/' + text) + parts.search + parts.hash;
            } else {
              var protocol = name === 'protocol' ? text : parts.protocol;
              if (protocol.charAt(protocol.length - 1) !== ':') { protocol += ':'; }
              var hostname = parts.hostname;
              var port = parts.port;
              if (name === 'hostname') { hostname = text.toLowerCase(); }
              if (name === 'host') {
                var bits = text.toLowerCase().split(':');
                hostname = bits[0];
                port = bits.length > 1 ? bits[1] : '';
              }
              if (name === 'port') { port = text; }
              if ((protocol === 'http:' && port === '80') ||
                  (protocol === 'https:' && port === '443')) { port = ''; }
              // Keep the original userinfo verbatim: the parser may not
              // expose it in href or username/password for every input.
              var credentials = '';
              if (parts.username) {
                credentials = parts.username + (parts.password ? ':' + parts.password : '') + '@';
              } else {
                var source = String(this.getAttribute('href'));
                var scheme_at = source.indexOf('//');
                var at_sign = source.indexOf('@');
                if (scheme_at >= 0 && at_sign > scheme_at) {
                  credentials = source.substring(scheme_at + 2, at_sign + 1);
                }
              }
              out = protocol + '//' + credentials + hostname + (port ? ':' + port : '') +
                parts.pathname + parts.search + parts.hash;
            }
            this.setAttribute('href', out);
          }
        });
      });
    });
  })();
}
// WHATWG DOM 6.1: NodeFilter constants and document.createTreeWalker.
if (typeof globalThis.NodeFilter !== 'function') {
  var NodeFilter = function NodeFilter() {};
  NodeFilter.FILTER_ACCEPT = 1;
  NodeFilter.FILTER_REJECT = 2;
  NodeFilter.FILTER_SKIP = 3;
  NodeFilter.SHOW_ALL = 0xFFFFFFFF;
  NodeFilter.SHOW_ELEMENT = 0x1;
  NodeFilter.SHOW_ATTRIBUTE = 0x2;
  NodeFilter.SHOW_TEXT = 0x4;
  NodeFilter.SHOW_CDATA_SECTION = 0x8;
  NodeFilter.SHOW_PROCESSING_INSTRUCTION = 0x40;
  NodeFilter.SHOW_COMMENT = 0x80;
  NodeFilter.SHOW_DOCUMENT = 0x100;
  NodeFilter.SHOW_DOCUMENT_TYPE = 0x200;
  NodeFilter.SHOW_DOCUMENT_FRAGMENT = 0x400;
  globalThis.NodeFilter = NodeFilter;
}
if (typeof document !== 'undefined' && typeof document.createTreeWalker !== 'function') {
  (function () {
    function show(node, mask) {
      return (mask & (1 << (node.nodeType - 1))) !== 0;
    }
    function accept(walker, node) {
      if (!show(node, walker.whatToShow)) { return 3; }
      var filter = walker.filter;
      if (filter === null || filter === undefined) { return 1; }
      var result = typeof filter === 'function' ? filter(node) : filter.acceptNode(node);
      if (result === true) { return 1; }
      if (result === false) { return 3; }
      result = Number(result);
      return result === 1 || result === 2 ? result : 3;
    }
    function nextNode(node, root) {
      if (node.firstChild) { return node.firstChild; }
      while (node && node !== root) {
        if (node.nextSibling) { return node.nextSibling; }
        node = node.parentNode;
      }
      return null;
    }
    function previousNode(node, root) {
      if (node === root) { return null; }
      if (node.previousSibling) {
        node = node.previousSibling;
        while (node.lastChild) { node = node.lastChild; }
        return node;
      }
      return node.parentNode;
    }
    document.createTreeWalker = function (root, whatToShow, filter) {
      if (!root || typeof root !== 'object') {
        throw new TypeError("Failed to execute 'createTreeWalker': parameter 1 is not of type 'Node'.");
      }
      var walker = {
        root: root,
        whatToShow: whatToShow === undefined ? 0xFFFFFFFF : whatToShow >>> 0,
        filter: filter === undefined ? null : filter,
        currentNode: root,
        nextNode: function () {
          var node = this.currentNode;
          while (true) {
            node = nextNode(node, this.root);
            if (!node) { return false; }
            var verdict = accept(this, node);
            if (verdict === 1) { this.currentNode = node; return true; }
            if (verdict === 2) { node = skipChildren(node, this.root); if (!node) { return false; } }
          }
        },
        previousNode: function () {
          var node = this.currentNode;
          while (true) {
            node = previousNode(node, this.root);
            if (!node) { return false; }
            if (accept(this, node) === 1) { this.currentNode = node; return true; }
          }
        },
        parentNode: function () {
          var node = this.currentNode;
          while (node && node !== this.root) {
            node = node.parentNode;
            if (node && accept(this, node) === 1) { this.currentNode = node; return true; }
          }
          return false;
        },
        firstChild: function () {
          var node = this.currentNode;
          while ((node = node.firstChild)) {
            if (accept(this, node) === 1) { this.currentNode = node; return true; }
            if (accept(this, node) === 2) { continue; }
          }
          return false;
        },
        lastChild: function () {
          var node = this.currentNode;
          while ((node = node.lastChild)) {
            if (accept(this, node) === 1) { this.currentNode = node; return true; }
          }
          return false;
        }
      };
      function skipChildren(node, root) {
        while (node && node !== root) {
          if (node.nextSibling) { return node.nextSibling; }
          node = node.parentNode;
        }
        return null;
      }
      return walker;
    };
  })();
}
// HTML 4.9.14: dialog.open reflects the boolean open attribute.
if (typeof Element !== 'undefined' && Element.prototype &&
    !Object.getOwnPropertyDescriptor(Element.prototype, 'open')) {
  Object.defineProperty(Element.prototype, 'open', {
    configurable: true,
    get: function () { return this.hasAttribute('open'); },
    set: function (value) {
      if (value) { this.setAttribute('open', ''); }
      else { this.removeAttribute('open'); }
    }
  });
}
// HTML 4.4.2 innerText: rendered-text approximation over textContent.
if (typeof Element !== 'undefined' && Element.prototype &&
    !Object.getOwnPropertyDescriptor(Element.prototype, 'innerText')) {
  Object.defineProperty(Element.prototype, 'innerText', {
    configurable: true,
    get: function () { return this.textContent; },
    set: function (value) { this.textContent = String(value); }
  });
}
globalThis.__elementAtPrelude = typeof Element;
// DOM 4.4 Node.normalize(): merge adjacent Text nodes, drop empty ones.
if (typeof Node !== 'undefined' && Node.prototype && typeof Node.prototype.normalize !== 'function') {
  Node.prototype.normalize = function () {
    var kids = [];
    var child = this.firstChild;
    while (child) { kids.push(child); child = child.nextSibling; }
    var lastText = null;
    for (var i = 0; i < kids.length; i += 1) {
      var k = kids[i];
      if (k.nodeType === 3) {
        if (k.data === '') {
          this.removeChild(k);
        } else if (lastText) {
          lastText.data = lastText.data + k.data;
          this.removeChild(k);
        } else {
          lastText = k;
        }
      } else {
        lastText = null;
        if (typeof k.normalize === 'function') { k.normalize(); }
      }
    }
  };
}
// DOM 4.2.6 ParentNode.replaceWith(...nodes): insert before this, then drop it.
if (typeof Element !== 'undefined' && Element.prototype &&
    typeof Element.prototype.replaceWith !== 'function') {
  Element.prototype.replaceWith = function () {
    var parent = this.parentNode;
    if (!parent) { return; }
    var doc = this.ownerDocument || document;
    for (var i = 0; i < arguments.length; i += 1) {
      var arg = arguments[i];
      var node = arg && arg.nodeType ? arg : doc.createTextNode(String(arg));
      parent.insertBefore(node, this);
    }
    parent.removeChild(this);
  };
}
// Document-level ParentNode/Node members the plain document object lacks:
// children already exists, so the rest derives from it.
if (typeof document !== 'undefined' && typeof document.children !== 'undefined') {
  if (typeof document.childElementCount === 'undefined') {
    Object.defineProperty(document, 'childElementCount', {
      configurable: true,
      get: function () { return this.children.length; }
    });
  }
  if (typeof document.lastElementChild === 'undefined') {
    Object.defineProperty(document, 'lastElementChild', {
      configurable: true,
      get: function () {
        var kids = this.children;
        return kids.length ? kids[kids.length - 1] : null;
      }
    });
  }
  // Document does not implement NonDocumentTypeChildNode: the element
  // sibling accessors must not resolve on it at all.
  Object.defineProperty(document, 'nextElementSibling', { value: undefined, configurable: true });
  Object.defineProperty(document, 'previousElementSibling', { value: undefined, configurable: true });
  document.getRootNode = function () { return document; };
  document.isSameNode = function (other) { return other === document; };
}
// HTML 4.10.7/4.10.9: option.selected is a stateful boolean (attribute as
// default) and select.selectedIndex derives from the options.
if (typeof Element !== 'undefined' && Element.prototype &&
    !Object.getOwnPropertyDescriptor(Element.prototype, 'selected')) {
  Object.defineProperty(Element.prototype, 'selected', {
    configurable: true,
    get: function () {
      if (Object.prototype.hasOwnProperty.call(this, '__selected')) { return !!this.__selected; }
      return this.hasAttribute('selected');
    },
    set: function (value) { this.__selected = !!value; }
  });
}
if (typeof HTMLSelectElement === 'function' && HTMLSelectElement.prototype &&
    !Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'options')) {
  // HTML 4.10.9: options is the list of descendant option elements
  // (optgroups included).
  Object.defineProperty(HTMLSelectElement.prototype, 'options', {
    configurable: true,
    get: function () {
      var out = [];
      var walk = function (node) {
        for (var c = node.firstElementChild; c; c = c.nextElementSibling) {
          if (String(c.tagName).toUpperCase() === 'OPTION') { out.push(c); }
          else { walk(c); }
        }
      };
      walk(this);
      return out;
    }
  });
}
if (typeof HTMLSelectElement === 'function' && HTMLSelectElement.prototype &&
    !Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'selectedIndex')) {
  Object.defineProperty(HTMLSelectElement.prototype, 'selectedIndex', {
    configurable: true,
    get: function () {
      var opts = this.options || [];
      for (var i = 0; i < opts.length; i += 1) { if (opts[i].selected) { return i; } }
      return -1;
    },
    set: function (index) {
      var opts = this.options || [];
      for (var i = 0; i < opts.length; i += 1) { opts[i].selected = i === index; }
    }
  });
}
// F7-A11Y (partial): deterministic accessibility snapshot for embedders.
// Roles and accessible names for the common HTML semantics; the browser
// crate's AccessKit backend consumes its own richer tree.
if (typeof globalThis.__megiAccessibilityTree !== 'function') {
  globalThis.__megiAccessibilityTree = function (root) {
    var start = root || (typeof document !== 'undefined' ? document.body : null);
    var out = [];
    if (!start) { return out; }
    var roles = {
      h1: 'heading', h2: 'heading', h3: 'heading', h4: 'heading', h5: 'heading', h6: 'heading',
      img: 'img', button: 'button', a: 'link', input: 'textbox', select: 'combobox',
      textarea: 'textbox', p: 'paragraph', nav: 'navigation', main: 'main',
      ul: 'list', ol: 'list', li: 'listitem', form: 'form', table: 'table'
    };
    function roleOf(el) {
      var explicit = el.getAttribute && el.getAttribute('role');
      if (explicit) { return explicit; }
      return roles[(el.tagName || '').toLowerCase()] || '';
    }
    function nameOf(el, role) {
      var label = el.getAttribute && (el.getAttribute('aria-label') || el.getAttribute('alt') || el.getAttribute('title'));
      if (label) { return label; }
      if (role === 'img') { return ''; }
      var text = (el.textContent || '').replace(/\s+/g, ' ').trim();
      return role === 'paragraph' ? text.slice(0, 80) : text;
    }
    function walk(el) {
      if (!el || el.nodeType !== 1) { return; }
      var role = roleOf(el);
      if (role) { out.push({ role: role, name: nameOf(el, role), element: el }); }
      var kids = el.children || [];
      for (var i = 0; i < kids.length; i += 1) { walk(kids[i]); }
    }
    walk(start);
    return out;
  };
}
if (typeof Element !== 'undefined' && Element.prototype) {
    ['offsetTop','offsetLeft','scrollTop','scrollLeft'].forEach(function (p) {
      if (typeof Object.getOwnPropertyDescriptor(Element.prototype, p) === 'undefined') {
        Object.defineProperty(Element.prototype, p, { get: function () { return 0; }, set: function () {}, configurable: true });
      }
    });
    ['offsetWidth','offsetHeight','scrollWidth','scrollHeight','clientWidth','clientHeight'].forEach(function (p) {
      if (typeof Object.getOwnPropertyDescriptor(Element.prototype, p) === 'undefined') {
        Object.defineProperty(Element.prototype, p, {
          get: function () {
            var native = p === 'clientWidth' ? this.__clientWidth : (p === 'clientHeight' ? this.__clientHeight : undefined);
            if (typeof native === 'number') { return native; }
            var r = this.getBoundingClientRect ? this.getBoundingClientRect() : { width: 0, height: 0 };
            return p.indexOf('Width') >= 0 ? r.width : r.height;
          },
          configurable: true
        });
      }
    });
    if (typeof Element.prototype.getAnimations !== 'function') Element.prototype.getAnimations = function () { return []; };
  }
  if (typeof document !== 'undefined') {
    var collectionSelectors = { forms: 'form', links: 'a[href]', images: 'img', scripts: 'script', anchors: 'a[name]' };
    ['forms','links','images','scripts','anchors'].forEach(function (p) {
      if (typeof Object.getOwnPropertyDescriptor(document, p) === 'undefined') {
        Object.defineProperty(document, p, { get: function () { return this.querySelectorAll(collectionSelectors[p]); }, configurable: true });
      }
    });
    if (typeof document.documentURI === 'undefined') Object.defineProperty(document, 'documentURI', { get: function () { return this.URL || location.href; }, configurable: true });
    if (typeof document.compatMode === 'undefined') Object.defineProperty(document, 'compatMode', { value: 'CSS1Compat', configurable: true });
    if (typeof document.characterSet === 'undefined') Object.defineProperty(document, 'characterSet', { value: 'utf-8', configurable: true });
    // CSSOM View §4.2: the scrolling element is the root element in no-quirks mode and the
    // body element in quirks mode. mdBook (`doc.rust-lang.org/book`, M9 corpus) reads
    // `document.scrollingElement.scrollTop` at load time, so the alias must exist; without
    // it the whole bundle aborts and the page keeps no sidebar/theme/toolbar behaviour.
    if (typeof document !== 'undefined' && typeof Object.getOwnPropertyDescriptor(document, 'scrollingElement') === 'undefined') {
      Object.defineProperty(document, 'scrollingElement', {
        get: function () { return this.compatMode === 'BackCompat' ? this.body : this.documentElement; },
        configurable: true
      });
    }
    // CSSOM View §7.3/§7.4: `Element.scroll`/`scrollTo`/`scrollBy` take the same
    // `(x, y)` / `(options)` forms as the viewport methods. The engine tracks viewport
    // offsets (`window.scrollTo`, WHATWG HTML §8.1.3.7), so a box that stands for the
    // viewport forwards to them and every other box is a silent no-op — which is what
    // the spec asks of a box with nothing to scroll — instead of a TypeError.
    if (typeof globalThis.Window !== 'function') {
  var Window = function Window() { throw new TypeError('Illegal constructor'); };
  if (typeof EventTarget === 'function' && EventTarget.prototype) {
    Window.prototype = Object.create(EventTarget.prototype);
    Window.prototype.constructor = Window;
  }
  try { Object.setPrototypeOf(globalThis, Window.prototype); } catch (_e) {}
  globalThis.Window = Window;
}
if (typeof Element !== 'undefined' && Element.prototype) {
      var forwardViewportScroll = function (self, args, name) {
        if (typeof window === 'undefined' || typeof window[name] !== 'function') return;
        var doc = self && self.ownerDocument;
        if (doc && self !== doc.scrollingElement && self !== doc.documentElement && self !== doc.body) return;
        window[name].apply(window, args);
      };
      ['scroll', 'scrollTo', 'scrollBy'].forEach(function (name) {
        if (typeof Element.prototype[name] === 'function') return;
        Element.prototype[name] = function () {
          forwardViewportScroll(this, Array.prototype.slice.call(arguments), name === 'scroll' ? 'scrollTo' : name);
        };
      });
      // CSSOM View §7.1: scrollIntoView scrolls ancestor boxes to reveal the
      // element. Without a layout viewport there is nothing to scroll, and a
      // missing method aborts mdBook's sidebar scrollbox callback at load time.
      if (typeof Element.prototype.scrollIntoView !== 'function') {
        Element.prototype.scrollIntoView = function () {};
      }
    }
    if (typeof Object.getOwnPropertyDescriptor(document, 'cookie') === 'undefined') {
      var cookieJar = {};
      Object.defineProperty(document, 'cookie', {
        get: function () { return Object.keys(cookieJar).map(function (k) { return k + '=' + cookieJar[k]; }).join('; '); },
        set: function (v) { var pair = String(v).split(';')[0].split('='); cookieJar[pair[0]] = pair[1]; },
        configurable: true
      });
    }
  }
  if (typeof Intl !== 'undefined') {
    if (typeof Intl.Collator !== 'function') {
      Intl.Collator = function () { return { compare: function (a, b) { return String(a).localeCompare(String(b)); } }; };
    }
    try {
      if (typeof Intl.DateTimeFormat.prototype.formatToParts !== 'function') {
        Intl.DateTimeFormat.prototype.formatToParts = function (d) { return [{ type: 'literal', value: this.format(d) }]; };
      }
    } catch (e) {}
  }
  if (typeof URL !== 'undefined' && typeof URL.canParse !== 'function') {
    URL.canParse = function (u, base) { try { new URL(u, base); return true; } catch (e) { return false; } };
  }
  if (typeof URLSearchParams !== 'undefined' && URLSearchParams.prototype && typeof URLSearchParams.prototype[Symbol.iterator] !== 'function') {
    URLSearchParams.prototype[Symbol.iterator] = function () {
      var self = this; var entries = [];
      self.forEach(function (v, k) { entries.push([k, v]); });
      return entries[Symbol.iterator]();
    };
  }
})();

// SVG geometry and HTML table/semantic element APIs (#1973/#1974/#1975).
(function () {
  function define(name, value) {
    try { Object.defineProperty(globalThis, name, { value: value, writable: true, configurable: true }); } catch (e) {}
  }
  if (typeof SVGElement === 'function') {
    if (typeof SVGElement.prototype.getBBox !== 'function') {
      SVGElement.prototype.getBBox = function () {
        var r = this.getBoundingClientRect ? this.getBoundingClientRect() : { x: 0, y: 0, width: 0, height: 0 };
        return { x: r.x, y: r.y, width: r.width, height: r.height };
      };
    }
    if (typeof SVGElement.prototype.getCTM !== 'function') {
      SVGElement.prototype.getCTM = function () { return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }; };
    }
    if (typeof SVGElement.prototype.getScreenCTM !== 'function') {
      SVGElement.prototype.getScreenCTM = function () { return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }; };
    }
  }
  if (typeof SVGSVGElement !== 'function') define('SVGSVGElement', function SVGSVGElement() {});
  if (typeof HTMLTableElement !== 'function') define('HTMLTableElement', function HTMLTableElement() {});
  if (typeof HTMLTableRowElement !== 'function') define('HTMLTableRowElement', function HTMLTableRowElement() {});
  if (typeof HTMLTableCellElement !== 'function') define('HTMLTableCellElement', function HTMLTableCellElement() {});
  if (typeof HTMLTemplateElement !== 'function') define('HTMLTemplateElement', function HTMLTemplateElement() {});
  var tableProto = HTMLTableElement.prototype;
  if (typeof tableProto.rows === 'undefined') {
    Object.defineProperty(tableProto, 'rows', { get: function () { return this.querySelectorAll('tr'); }, configurable: true });
  }
  ['tHead', 'tFoot'].forEach(function (n) {
    if (typeof Object.getOwnPropertyDescriptor(tableProto, n) === 'undefined') {
      Object.defineProperty(tableProto, n, { get: function () { return this.querySelector(n.toLowerCase()); }, configurable: true });
    }
  });
  if (typeof tableProto.tBodies === 'undefined') {
    Object.defineProperty(tableProto, 'tBodies', { get: function () { return this.querySelectorAll('tbody'); }, configurable: true });
  }
  if (typeof tableProto.insertRow !== 'function') {
    tableProto.insertRow = function (index) {
      var row = document.createElement('tr');
      var body = this.querySelector('tbody') || this;
      var rows = body.querySelectorAll('tr');
      var at = typeof index === 'number' && index >= 0 ? index : rows.length;
      if (at < rows.length) body.insertBefore(row, rows[at]); else body.appendChild(row);
      return row;
    };
  }
  if (typeof tableProto.deleteRow !== 'function') {
    tableProto.deleteRow = function (index) {
      var rows = this.querySelectorAll('tr');
      var row = rows[index < 0 ? rows.length + index : index];
      if (row && row.parentNode) row.parentNode.removeChild(row);
    };
  }
  var rowProto = HTMLTableRowElement.prototype;
  if (typeof Object.getOwnPropertyDescriptor(rowProto, 'cells') === 'undefined') {
    Object.defineProperty(rowProto, 'cells', { get: function () { return this.querySelectorAll('td,th'); }, configurable: true });
  }
  if (typeof rowProto.insertCell !== 'function') {
    rowProto.insertCell = function (index) {
      var cell = document.createElement('td');
      var cells = this.querySelectorAll('td,th');
      var at = typeof index === 'number' && index >= 0 ? index : cells.length;
      if (at < cells.length) this.insertBefore(cell, cells[at]); else this.appendChild(cell);
      return cell;
    };
  }
  if (typeof Object.getOwnPropertyDescriptor(HTMLTemplateElement.prototype, 'content') === 'undefined') {
    Object.defineProperty(HTMLTemplateElement.prototype, 'content', {
      get: function () { return this; }, configurable: true
    });
  }
  if (typeof HTMLElement !== 'undefined') {
    if (typeof Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'hidden') === 'undefined') {
      Object.defineProperty(HTMLElement.prototype, 'hidden', {
        get: function () { return this.hasAttribute('hidden'); },
        set: function (v) { if (v) this.setAttribute('hidden', ''); else this.removeAttribute('hidden'); },
        configurable: true
      });
    }
  }
  if (typeof HTMLOListElement !== 'function') define('HTMLOListElement', function HTMLOListElement() {});
  if (typeof Object.getOwnPropertyDescriptor(HTMLOListElement.prototype, 'start') === 'undefined') {
    Object.defineProperty(HTMLOListElement.prototype, 'start', {
      get: function () { return parseInt(this.getAttribute('start') || '1', 10); }, configurable: true
    });
    Object.defineProperty(HTMLOListElement.prototype, 'reversed', {
      get: function () { return this.hasAttribute('reversed'); }, configurable: true
    });
  }
})();

// TextEncoderStream / TextDecoderStream (#1902). Minimal deterministic
// pass-through objects exposing the standard properties and stream accessors.
if (typeof TextEncoderStream !== 'function') {
  globalThis.TextEncoderStream = class TextEncoderStream {
    constructor() {
      this.encoding = 'utf-8';
      var reader = { read: function () { return Promise.resolve({ done: true, value: undefined }); }, releaseLock: function () {} };
      var writer = { write: function () { return Promise.resolve(); }, close: function () { return Promise.resolve(); }, releaseLock: function () {} };
      this.readable = { getReader: function () { return reader; }, pipeTo: function () { return Promise.resolve(); } };
      this.writable = { getWriter: function () { return writer; } };
    }
  };
}
if (typeof TextDecoderStream !== 'function') {
  globalThis.TextDecoderStream = class TextDecoderStream {
    constructor(label, options) {
      this.encoding = String(label || 'utf-8').toLowerCase();
      this.fatal = options ? !!options.fatal : false;
      this.ignoreBOM = options ? !!options.ignoreBOM : false;
      var reader = { read: function () { return Promise.resolve({ done: true, value: '' }); }, releaseLock: function () {} };
      var writer = { write: function () { return Promise.resolve(); }, close: function () { return Promise.resolve(); }, releaseLock: function () {} };
      this.readable = { getReader: function () { return reader; }, pipeTo: function () { return Promise.resolve(); } };
      this.writable = { getWriter: function () { return writer; } };
    }
  };
}
