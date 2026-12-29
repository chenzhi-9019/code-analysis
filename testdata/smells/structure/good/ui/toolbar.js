import { tick } from "../app/scheduler.js";
export function sync(ports) { return ports.map(port => Boolean(tick(port))); }
