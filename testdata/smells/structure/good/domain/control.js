import { validate } from "./range.js";
export function sample(port, value) { return validate(value) ? {port, value} : null; }
