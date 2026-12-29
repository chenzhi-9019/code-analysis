import { refresh } from "../domain/control.js";
export function sync(ports) { return ports.map(refresh); }
