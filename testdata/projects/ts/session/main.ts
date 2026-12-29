import { advance, type Session } from "./state";

function check(ok: boolean): void {
    if (!ok) throw new Error("unexpected transition");
}

const idle: Session = { kind: "idle" };
check(advance(idle, { type: "timeout" }) === idle);
const first = advance(idle, { type: "start" });
const second = advance(first, { type: "timeout" });
check(second.kind === "connecting" && second.attempt === 2);
const third = advance(second, { type: "timeout" });
const failed = advance(third, { type: "timeout" });
check(failed.kind === "failed");
const ready = advance(first, { type: "connected", peer: "r2" });
check(ready.kind === "ready" && ready.peer === "r2");
check(advance(ready, { type: "timeout" }) === ready);
check(advance(ready, { type: "close" }).kind === "idle");
