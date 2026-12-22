// Worker-side DOM proxy installed in every dedicated-worker realm.
//
// The worker has no direct DOM (HTML 10.2). Each DOM read/write becomes a
// JSON request posted on the existing deterministic message channel; the
// owning page answers it, and replies (or forwarded DOM events) arrive
// through __megi_dom_dispatch, called by the Rust pump.
(function () {
  var pending = {};
  var nextId = 0;
  var eventHandlers = {};

  function request(op, args) {
    var id = nextId + 1;
    nextId = id;
    return new Promise(function (resolve, reject) {
      pending[id] = { resolve: resolve, reject: reject };
      // The worker postMessage already JSON-serializes; send the object.
      postMessage({ __megi_dom: { id: id, op: op, args: args } });
    });
  }

  function nodeProxy(token) {
    var proxy = { __megi_node_id: token };
    Object.defineProperty(proxy, 'textContent', {
      get: function () { return request('text', [token]); },
      configurable: true
    });
    proxy.setTextContent = function (value) { return request('setText', [token, String(value)]); };
    proxy.setAttribute = function (name, value) {
      return request('setAttr', [token, String(name), String(value)]);
    };
    proxy.getAttribute = function (name) { return request('getAttr', [token, String(name)]); };
    proxy.getComputedStyle = function (property) {
      return request('computed', [token, String(property)]);
    };
    proxy.classList = {
      contains: function (tokenName) { return request('classContains', [token, String(tokenName)]); },
      add: function (tokenName) { return request('classAdd', [token, String(tokenName)]); },
      remove: function (tokenName) { return request('classRemove', [token, String(tokenName)]); }
    };
    proxy.addEventListener = function (type, callback) {
      var sub = nextId + 1;
      nextId = sub;
      eventHandlers[sub] = callback;
      request('listen', [token, String(type), sub]);
    };
    return proxy;
  }

  globalThis.document = {
    getElementById: function (id) {
      return request('getById', [String(id)]).then(function (token) {
        return token === null ? null : nodeProxy(token);
      });
    },
    getElementsByTagName: function (tag) {
      return request('getByTag', [String(tag)]).then(function (tokens) {
        var list = [];
        for (var i = 0; i < tokens.length; i += 1) {
          list.push(nodeProxy(tokens[i]));
        }
        return list;
      });
    }
  };

  globalThis.__megi_dom_dispatch = function (payload) {
    if (payload.__megi_dom_reply) {
      var reply = payload.__megi_dom_reply;
      var entry = pending[reply.id];
      if (entry) {
        delete pending[reply.id];
        if (reply.ok) {
          entry.resolve(reply.value);
        } else {
          entry.reject(new Error(reply.error));
        }
      }
    } else if (payload.__megi_dom_event) {
      var forwarded = payload.__megi_dom_event;
      var handler = eventHandlers[forwarded.sub];
      if (handler) {
        handler({ type: forwarded.type });
      }
    }
  };
})();
