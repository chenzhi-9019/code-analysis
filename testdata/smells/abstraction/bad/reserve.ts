function prepareFutureReplica(id: string) {
    const shard = id.slice(0, 2);
    return { id, shard, mode: "reserved" };
}

export function send(id: string, transport: (key: string) => void) {
    transport(id);
}
