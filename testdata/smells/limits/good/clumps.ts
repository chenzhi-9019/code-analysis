type Address = {site: string; rack: string; port: number};
export function read(a: Address) { return [a.site, a.rack, a.port]; }
export function update(a: Address) { return {...a}; }
export function clear(a: Address) { return a.site + "/" + a.rack + "/" + a.port; }
