// Run by scripts/store-test.ps1: asks the island's page of the Store's copy
// (#340), over WebView2's debugging port, what Settings shows and does.

import assert from "node:assert/strict";

const PORT = 9222;

async function island() {
  for (let tries = 0; tries < 30; tries += 1) {
    const pages = await fetch(`http://127.0.0.1:${PORT}/json`).then((answer) => answer.json(), () => []);
    const page = pages.find(({ type, url }) => type === "page" && !url.includes("splash"));
    if (page) return page.webSocketDebuggerUrl;
    await new Promise((done) => setTimeout(done, 1000));
  }
  throw new Error("the island's page does not answer");
}

const socket = new WebSocket(await island());
await new Promise((done, failed) => {
  socket.addEventListener("open", done, { once: true });
  socket.addEventListener("error", failed, { once: true });
});

let last = 0;
function invoke(command, args = {}) {
  const id = (last += 1);
  const expression = `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`;
  return new Promise((done, failed) => {
    socket.addEventListener("message", function heard({ data }) {
      const message = JSON.parse(data);
      if (message.id !== id) return;
      socket.removeEventListener("message", heard);
      const { result, exceptionDetails } = message.result;
      if (exceptionDetails) failed(new Error(`${command}: ${JSON.stringify(exceptionDetails.exception)}`));
      else done(result.value);
    });
    socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
  });
}

// Off until the user turns it on, though the other copy's settings said on.
assert.deepEqual(await invoke("autostart_status"), { enabled: false, available: true });
assert.deepEqual(await invoke("autostart_set", { enabled: true }), { enabled: true, available: true });
assert.deepEqual(await invoke("autostart_status"), { enabled: true, available: true });
assert.deepEqual(await invoke("autostart_set", { enabled: false }), { enabled: false, available: true });

const updates = await invoke("updates_status");
assert.equal(updates.state, "unsupported");
assert.match(updates.message, /Microsoft Store/);

socket.close();
console.log("ok    the page");
