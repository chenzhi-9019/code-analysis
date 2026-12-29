type Plug = { id: string; run(): number };

export function select(code: string, plugins: ReadonlyMap<string, Plug>) {
    const plugin = plugins.get(code);
    if (!plugin) throw Error(code);
    return plugin.run();
}

export function cents(dollars: number) { return dollars * 100; }
export function samples(seconds: number, rate: number) { return seconds * rate; }

export interface RecordStore {
    byCustomer(id: string): Promise<ReadonlyArray<{id: string; total: number}>>;
}

export class Pipeline {
    constructor(private readonly normalize: (n: number) => number) {}
    execute(input: number) { return this.normalize(input); }
}

export function emit(name: string, amount: number) { return {name, amount}; }

export type Command =
    | { action: "restart"; retainQueue: boolean }
    | { action: "set-rate"; rate: number };

export function parseRequest(json: string): Command {
    const value = JSON.parse(json);
    if (value?.action === "restart" && typeof value.retainQueue === "boolean")
        return {action: "restart", retainQueue: value.retainQueue};
    if (value?.action === "set-rate" && Number.isFinite(value.rate) && value.rate > 0)
        return {action: "set-rate", rate: value.rate};
    throw Error("invalid command");
}

export function makeView(state: {revision: number}) {
    return {revision: state.revision};
}

export type Origin = "fake" | "disk" | "sandbox" | "live";
export function origin(mode: Origin) { return mode; }

const READY = 1 << 5;
export function enabled(bits: number) { return (bits & READY) !== 0; }
