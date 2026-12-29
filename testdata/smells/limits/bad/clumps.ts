export function read(site: string, rack: string, port: number) {
    return [site, rack, port];
}
export function update(rack: string, port: number, site: string) {
    return { site, rack, port };
}
export function clear(port: number, site: string, rack: string) {
    return site + "/" + rack + "/" + port;
}
