type Endpoint = { host: string; port: number; tenant: string };
type Delivery = { priority: number; ttl: number };

export function publish(endpoint: Endpoint, topic: string, message: string, delivery: Delivery) {
    return { ...endpoint, topic, message, ...delivery };
}
