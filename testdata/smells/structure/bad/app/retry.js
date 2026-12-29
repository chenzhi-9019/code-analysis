import { tick } from "./scheduler.js";
export function retry(port) { return tick(port) || tick(port); }
