export function send(id: string, transport: (key: string) => void) {
    transport(id);
}
