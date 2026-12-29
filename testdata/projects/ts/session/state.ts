export type Session =
    | { kind: "idle" }
    | { kind: "connecting"; attempt: number }
    | { kind: "ready"; peer: string }
    | { kind: "failed" };

export type Event =
    | { type: "start" }
    | { type: "connected"; peer: string }
    | { type: "timeout" }
    | { type: "close" };

export function advance(state: Session, event: Event): Session {
    if (event.type === "close") return { kind: "idle" };
    switch (state.kind) {
        case "idle":
        case "failed":
            if (event.type === "start") return { kind: "connecting", attempt: 1 };
            break;
        case "connecting":
            if (event.type === "connected") return { kind: "ready", peer: event.peer };
            if (event.type === "timeout") {
                if (state.attempt >= 3) return { kind: "failed" };
                return { kind: "connecting", attempt: state.attempt + 1 };
            }
            break;
        case "ready":
            return state;
    }
    return state;
}
