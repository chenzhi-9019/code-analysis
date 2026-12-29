export function caption(record) {
    const label = record.name.trim();
    return record.count > 0 ? label + " (" + record.count + ")" : label;
}
