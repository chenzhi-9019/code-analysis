export function publish(host: string, port: number, tenant: string, topic: string,
                        message: string, priority: number, ttl: number) {
    return { host, port, tenant, topic, message, priority, ttl };
}
