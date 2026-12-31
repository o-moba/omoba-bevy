// Ekza Space embeds a pinned copy of this practice client on its own origin.
// Standalone practice and the editor never open an avatar channel.
(() => {
  if (
    parent === window ||
    location.search !== "?portal=ekza" ||
    location.origin === "null"
  ) return;

  let port, wasm, avatar;
  let loaded = false, failed = false, started = false, announced = false;
  function report(type, extra = {}) {
    port?.postMessage({ type, ...extra });
  }

  function start() {
    if (!port || started) return;
    if (failed) return report("error");
    if (!wasm) return;
    started = true;
    let applied = false;
    if (avatar instanceof ArrayBuffer && avatar.byteLength <= 8 * 1024 * 1024) {
      const ptr = wasm.omoba_space_reserve(avatar.byteLength);
      if (ptr) {
        new Uint8Array(wasm.memory.buffer, ptr, avatar.byteLength).set(new Uint8Array(avatar));
        applied = wasm.omoba_space_commit() === 1;
      }
    }
    avatar = undefined;
    function ready() {
      if (failed || announced) return;
      const status = applied ? wasm.omoba_space_status() : 0;
      if (!loaded || status === 1) return requestAnimationFrame(ready);
      announced = true;
      document.getElementById("game").focus();
      report("ready", { avatar: status === 2 });
    }
    ready();
  }

  function accept(event) {
    if (
      event.source !== parent || event.origin !== location.origin ||
      event.data?.type !== "ekza.game.start" || event.data.version !== 1 ||
      event.data.game !== "omoba" || event.ports.length !== 1
    ) return;
    window.removeEventListener("message", accept);
    port = event.ports[0];
    avatar = event.data.avatar;
    const exit = document.querySelector('#sheet a[href="/"]');
    exit.addEventListener("click", event => {
      event.preventDefault();
      report("exit");
    });
    start();
  }
  window.addEventListener("message", accept);
  window.addEventListener("TrunkApplicationStarted", event => {
    wasm = event.detail.wasm;
    start();
  }, { once: true });
  window.addEventListener("omoba-practice-ready", () => { loaded = true; });
  window.addEventListener("omoba-practice-error", () => {
    failed = true;
    report("error");
  });
})();
