import { poll } from "../device/radio.js";
import { write } from "../store/db.js";
import { render } from "../ui/panel.js";
import { log } from "../store/audit.js";
import { validate } from "./range.js";

export function refresh(port) {
    const value = poll(port);
    if (!validate(value)) {
        log(port, "rejected");
        return false;
    }
    const row = { port, value };
    write(row);
    log(port, "saved");
    render(row);
    return true;
}

export function exportRow(row) {
    return row.port + "," + row.value;
}

export function alertText(row) {
    return "ALERT:" + row.port;
}
