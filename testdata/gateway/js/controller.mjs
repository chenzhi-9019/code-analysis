import { Fabric, credit } from "./fabric.mjs";

export function createController(primary, standby) {
    const fabric = new Fabric(primary, standby);
    let snapshot;
    return function handle(word) {
        if (word === "[" && !snapshot) {
            snapshot = fabric.snapshot();
        } else if ((word === "]" || word === "~") && snapshot) {
            if (word === "~") Object.assign(fabric, snapshot);
            snapshot = undefined;
        } else if (word === "N") {
            fabric.seen.clear();
        } else if (/^=[0-9B][0-9FX]$/.test(word)) {
            const index = word[1] === "B" ? 10 : Number(word[1]);
            fabric.balance[index] = credit(word[2]);
        } else if (/^[A-Z]?[0-9]{2}$/.test(word)) {
            return fabric.admit(word.slice(0, -2), word.slice(-2));
        } else {
            return "E";
        }
        return "K";
    };
}
