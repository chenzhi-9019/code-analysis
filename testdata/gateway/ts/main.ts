import { parse } from "./protocol";
import { Router } from "./router";

declare function require(id: "node:fs"): {readFileSync(fd: number, encoding: "utf8"): string};
const input = require("node:fs").readFileSync(0, "utf8");

function evaluate(line: string): string {
    const [reserve, lanes, ...events] = line.split(" ");
    const session = new Router(lanes, reserve);
    return events.map(parse).map(action => session.execute(action)).join("");
}

for (const line of input.trim().split(/\r?\n/)) console.log(evaluate(line));
