import { exportRow } from "../domain/control.js";
export function csv(rows) { return rows.map(exportRow).join("\n"); }
