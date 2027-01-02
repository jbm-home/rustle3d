// Run a WebAssembly program that needs nothing of its page (web-check.sh).
import { readFile } from "node:fs/promises";

const module = await WebAssembly.compile(await readFile(process.argv[2]));
// What its libraries could ask of a page (random numbers): refused.
const page = {};
for (const { module: from, name } of WebAssembly.Module.imports(module)) {
  page[from] ??= {};
  page[from][name] = () => {
    throw new Error(`it asked its page for ${name}`);
  };
}
const { exports } = await WebAssembly.instantiate(module, page);
const stage = exports.main(0, 0);
if (stage !== 0) {
  console.error(`stage ${stage} failed (crates/r3d-web-check/src/main.rs)`);
  process.exit(1);
}
