import { tick } from "../app/scheduler.js";
import { previous } from "../app/persist.js";

export function click(port) {
    const row = tick(port);
    if (row) console.log(row.value);
    return row || previous();
}
