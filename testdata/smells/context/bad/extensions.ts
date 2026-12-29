type Plug = { id: string; run(): number };

export function select(code: string, radio: Plug, serial: Plug) {
    if (code === "rf") return radio.run();
    if (code === "uart") return serial.run();
    throw Error(code);
}

export function convert(kind: "money" | "samples", n: number) {
    return kind === "money" ? n * 100 : n * 100;
}

export interface RecordStore {
    fetch(sql: string): Promise<unknown[]>;
}

export class Pipeline {
    handlers: Array<(message: unknown) => unknown> = [];
    execute(input: unknown) {
        return this.handlers.reduce((value, fn) => fn(value), input);
    }
}

export function emit(name: string, amount: number, units: string, channel: string) {
    return {name, amount};
}

export type Command = {
    action: "restart" | "set-rate";
    rate?: number;
    retainQueue?: boolean;
};

export function parseRequest(json: string): Command {
    return JSON.parse(json) as Command;
}

export function makeView(config: { revision: number }, state: { revision: number }) {
    return {revision: config.revision, statusRevision: state.revision};
}

export function origin(options: {debug: boolean, test: boolean, offline: boolean}) {
    if (options.test) return "fake";
    if (options.offline) return "disk";
    return options.debug ? "sandbox" : "live";
}

export function enabled(bits: number) { return (bits & 0x20) !== 0; }
