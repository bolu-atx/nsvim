// Runs in the hidden web view. The app posts { id, code, themeVariables } as JSON text.
// The page answers with { id, svg } or { id, error } through window.nsh.postMessage.
(function () {
  var themeKey = null;
  var chain = Promise.resolve();
  function reply(msg) {
    window.nsh.postMessage(JSON.stringify(msg));
  }
  function setup(vars) {
    var key = JSON.stringify(vars);
    if (key === themeKey) return;
    themeKey = key;
    // htmlLabels is off because the app draws the SVG with resvg, which has no foreignObject.
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      htmlLabels: false,
      flowchart: { htmlLabels: false },
      theme: "base",
      themeVariables: vars,
    });
  }
  function run(req) {
    return Promise.resolve()
      .then(function () {
        setup(req.themeVariables);
        return mermaid.render("m" + req.id, req.code);
      })
      .then(
        function (out) {
          reply({ id: req.id, svg: out.svg });
        },
        function (err) {
          reply({ id: req.id, error: String((err && err.message) || err) });
        }
      );
  }
  window.addEventListener("message", function (e) {
    var req;
    try {
      req = JSON.parse(e.data);
    } catch (_) {
      return;
    }
    // Mermaid renders one diagram at a time.
    chain = chain.then(function () {
      return run(req);
    });
  });
  reply({ ready: true });
})();
