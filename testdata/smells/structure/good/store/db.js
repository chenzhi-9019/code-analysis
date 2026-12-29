const rows = [];
export function write(row) { rows.push(row); }
export function latest() { return rows.at(-1); }
