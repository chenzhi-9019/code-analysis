import { createInterface } from "node:readline";
import { createController } from "./controller.mjs";

async function main() {
    const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
    for await (const line of lines) {
        const [reserve, primary, ...commands] = line.split(" ");
        const handle = createController(primary, reserve);
        console.log(commands.map(handle).join(""));
    }
}

await main();
