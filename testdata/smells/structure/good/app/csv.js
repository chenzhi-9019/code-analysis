export function csv(rows) {
    return rows.map(row => row.port + "," + row.value).join("\n");
}
