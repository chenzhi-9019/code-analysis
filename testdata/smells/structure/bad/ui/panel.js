import { refresh } from "../domain/control.js";
import { latest } from "../store/db.js";
export function render(row) { console.log(row.value); }
export function click(port) { refresh(port); return latest(); }
