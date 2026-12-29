export type Action =
    | { kind: "send"; key: string; port: number; units: number }
    | { kind: "set"; port: number; value: number }
    | { kind: "[" | "]" | "~" | "N" | "error" };

export function capacity(text: string): number {
    if (text === "X") return -1;
    if (text === "F") return 10;
    return Number(text);
}

export function parse(word: string): Action {
    if (word === "[" || word === "]" || word === "~" || word === "N") {
        return {kind: word};
    }
    const update = /^=([0-9B])([0-9FX])$/.exec(word);
    if (update) {
        return {kind: "set", port: update[1] === "B" ? 10 : Number(update[1]), value: capacity(update[2])};
    }
    const send = /^([A-Z]?)([0-9])([0-9])$/.exec(word);
    if (!send) return {kind: "error"};
    return {kind: "send", key: send[1], port: Number(send[2]), units: Number(send[3]) + 1};
}
