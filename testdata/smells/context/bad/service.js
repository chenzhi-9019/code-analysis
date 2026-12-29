export async function listUsers(db, team) {
    const ids = await db.members(team);
    return Promise.all(ids.map(id => db.user(id)));
}

export async function loadProfile(api, account) {
    const client = await api.account(account);
    const user = await api.directory(client.userId);
    return api.billing(user.billingId);
}

export async function cancel(db, bus, order) {
    await db.markCancelled(order);
    await bus.publish("cancel", order);
}

export async function changeEmail(storage, id, email) {
    return storage.writeTable("identity.private_users", {id, email});
}

export async function poll(api) {
    for (;;) {
        try { return await api.fetch(); }
        catch (error) { continue; }
    }
}

export async function rebuild(cache, loader) {
    try { cache.put(await loader()); } catch (e) {}
}

export async function writeAll(batch, client) {
    return Promise.all(batch.map(item => client.write(item)));
}

export async function processEvent(db, event) {
    await db.addCredits(event.user, event.amount);
}

export function routeOrder(order) {
    return order.type === "domestic" ? "us" : "eu";
}
export function priceOrder(order) {
    return order.type === "domestic" ? 2 : 5;
}

export function snapshot(cache) {
    return cache.records;
}

export function start(source, onChange) {
    source.on("changed", onChange);
}

export function buildPage(orders, products) {
    return orders.map(order => products.find(item => item.id === order.sku));
}
