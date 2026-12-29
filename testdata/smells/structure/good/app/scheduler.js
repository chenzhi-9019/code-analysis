import { poll } from "../device/radio.js";
import { sample } from "../domain/control.js";
import { record } from "./persist.js";

export function tick(port) {
    return record(port, sample(port, poll(port)));
}
