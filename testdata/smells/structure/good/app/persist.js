import { write, latest } from "../store/db.js";
import { log } from "../store/audit.js";

export function record(port, row) {
    if (row) write(row);
    log(port, row ? "saved" : "rejected");
    return row;
}
export function previous() { return latest(); }
