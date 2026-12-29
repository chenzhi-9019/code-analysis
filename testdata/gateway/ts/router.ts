import { type Action, capacity } from "./protocol";

type Snapshot = { credits: number[]; tickets: Map<string, number> };
type Result = "K" | "P" | "B" | "Q" | "C" | "D" | "E" | "U";

export class Router {
    private state: Snapshot;
    private saved?: Snapshot;

    constructor(lanes: string, reserve: string) {
        this.state = {credits: Array.from(lanes + reserve, capacity), tickets: new Map()};
    }

    private route(port: number, units: number, key: string): Result {
        const { credits, tickets } = this.state;
        const previous = tickets.get(key);
        const identity = port * 10 + units;
        if (previous !== undefined) return previous === identity ? "D" : "C";
        if (credits[port] < 0 && credits[10] < 0) return "U";
        const dest = credits[port] >= units ? port : 10;
        if (credits[dest] < units) return "Q";
        if (key !== "") {
            tickets.set(key, identity);
            credits[dest] -= units;
        }
        return dest === port ? "P" : "B";
    }

    execute(action: Action): Result {
        switch (action.kind) {
            case "send": return this.route(action.port, action.units, action.key);
            case "set": this.state.credits[action.port] = action.value; break;
            case "N": this.state.tickets.clear(); break;
            case "[":
                if (this.saved) return "E";
                this.saved = {credits: this.state.credits.slice(), tickets: new Map(this.state.tickets)};
                break;
            case "~":
            case "]":
                if (!this.saved) return "E";
                if (action.kind === "~") this.state = this.saved;
                this.saved = undefined;
                break;
            case "error": return "E";
        }
        return "K";
    }
}
