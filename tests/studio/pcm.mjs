import fs from "node:fs/promises";
const [wasm, cart, frameArg, out] = process.argv.slice(2);
const frames = Number(frameArg);
if (!out || !Number.isInteger(frames) || frames < 1 || frames > 2000)
  throw Error("node pcm.mjs KERNEL CART FRAMES OUTPUT_I16LE");
const { instance } = await WebAssembly.instantiate(await fs.readFile(wasm), {});
const machine = instance.exports,
  bytes = await fs.readFile(cart);
const address = machine.pr_reserve(bytes.length);
new Uint8Array(machine.memory.buffer, address, bytes.length).set(bytes);
if (machine.pr_load()) throw Error("Cannot load test cartridge");
const stream = await fs.open(out, "w");
try {
  for (let frame = 0; frame < frames; frame++) {
    if (machine.pr_step(0)) throw Error("Machine stopped at frame " + frame);
    const count = machine.pr_stat(1),
      samples = new Int16Array(
        machine.memory.buffer,
        machine.pr_audio(),
        count * 2,
      );
    const data = Buffer.alloc(count * 4);
    for (let i = 0; i < samples.length; i++)
      data.writeInt16LE(samples[i], i * 2);
    await stream.write(data);
  }
} finally {
  await stream.close();
}
