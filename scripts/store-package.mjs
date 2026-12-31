// Lays out the Microsoft Store's package (#340, ADR 0010): the app, its relay,
// the icons and the manifest. `makeappx pack` then makes the .msix of it.
//
//   node scripts/store-package.mjs <folder with the built programs> <layout folder> [store]
//   node scripts/store-package.mjs --check
//
// The identity is Partner Center's (Product identity), told by the environment:
// STORE_NAME, STORE_PUBLISHER, STORE_PUBLISHER_NAME and STORE_TITLE, the name
// reserved there. `store` needs the four; without it, a test identity the Store
// refuses.

import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/**
 * The Store refuses a version that starts with 0 and keeps the fourth part for
 * itself: 0.15.0 goes there as 1.15.0.0, and 1.0.0 will as 2.0.0.0. A test
 * version (`0.16.0-1`) never goes.
 */
function storeVersion(version) {
  const parts = /^(\d+)\.(\d+)\.(\d+)$/.exec(version);
  if (!parts) throw new Error(`not a version for the Store: ${version}`);
  return `${Number(parts[1]) + 1}.${parts[2]}.${parts[3]}.0`;
}

const escape = (text) => text.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

function filled(template, values) {
  return template.replace(/\{(\w+)\}/g, (_, key) => {
    if (!values[key]) throw new Error(`the manifest needs ${key}`);
    return escape(values[key]);
  });
}

const [programs, layout, kind] = process.argv.slice(2);
if (programs === "--check") {
  assert.equal(storeVersion("0.15.0"), "1.15.0.0");
  assert.equal(storeVersion("1.0.0"), "2.0.0.0");
  assert.throws(() => storeVersion("0.16.0-1"));
  assert.equal(filled('<a b="{name}"/>', { name: 'A & "B"' }), '<a b="A &amp; &quot;B&quot;"/>');
  assert.throws(() => filled("{name}", {}));
  console.log("store package: ok");
} else {
  if (!programs || !layout) throw new Error("usage: store-package.mjs <programs> <layout>");
  const { STORE_NAME, STORE_PUBLISHER, STORE_PUBLISHER_NAME, STORE_TITLE } = process.env;
  const identity =
    kind === "store"
      ? { name: STORE_NAME, publisher: STORE_PUBLISHER, publisherName: STORE_PUBLISHER_NAME, title: STORE_TITLE }
      : { name: "FerloTest", publisher: "CN=FerloTest", publisherName: "Ferlo test", title: "Ferlo" };
  const tauri = join(root, "src-tauri");
  const { version } = JSON.parse(readFileSync(join(tauri, "tauri.conf.json"), "utf8"));
  const manifest = filled(readFileSync(join(tauri, "windows", "store", "AppxManifest.xml"), "utf8"), {
    ...identity,
    version: storeVersion(version),
  });
  mkdirSync(layout, { recursive: true });
  writeFileSync(join(layout, "AppxManifest.xml"), manifest);
  for (const program of ["cortex-app.exe", "cortex-hook.exe"]) copyFileSync(join(programs, program), join(layout, program));
  for (const icon of ["StoreLogo.png", "Square150x150Logo.png", "Square44x44Logo.png"]) copyFileSync(join(tauri, "icons", icon), join(layout, icon));
  console.log(manifest);
}
