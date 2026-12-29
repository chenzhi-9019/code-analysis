export function credit(c) {
    if (c === "X") return -1;
    return c === "F" ? 10 : Number(c);
}

export class Fabric {
    constructor(lanes, reserve) {
        this.balance = Array.from(lanes + reserve, credit);
        this.seen = new Map();
    }

    snapshot() {
        return { balance: this.balance.slice(), seen: new Map(this.seen) };
    }

    admit(ticket, request) {
        if (this.seen.has(ticket)) {
            return this.seen.get(ticket) === request ? "D" : "C";
        }
        const lane = Number(request[0]);
        const units = Number(request[1]) + 1;
        const selected = [lane, 10].find(port => this.balance[port] >= units);
        if (selected === undefined) {
            return this.balance[lane] < 0 && this.balance[10] < 0 ? "U" : "Q";
        }
        if (ticket) {
            this.balance[selected] -= units;
            this.seen.set(ticket, request);
        }
        return selected === lane ? "P" : "B";
    }
}
