import { enabled } from "../domain/policy.js";
import { receive } from "./bus.js";
export function poll(port) { return enabled(port) ? receive(port) : -1; }
