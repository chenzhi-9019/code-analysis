export async function listUsers(db, team) {
    const ids = await db.members(team);
    return db.usersByIds(ids);
}

export async function loadProfile(api, account) {
    return api.billingByAccount(account);
}

export async function cancel(db, bus, order) {
    await db.transaction(async tx => {
        await tx.markCancelled(order);
        await tx.outbox("cancel", order);
    });
}

export async function changeEmail(identity, id, email) {
    return identity.updateContact(id, email);
}

export async function poll(api) {
    for (let attempt = 0; attempt < 3; attempt++) {
        try { return await api.fetch(); }
        catch (error) {
            if (attempt === 2 || !error.transient) throw error;
            await api.delay(200 * (2 ** attempt));
        }
    }
}

export async function rebuild(cache, loader) {
    cache.put(await loader());
}

export async function writeAll(batch, client) {
    for (let i = 0; i < batch.length; i += 8) {
        await Promise.all(batch.slice(i, i + 8).map(item => client.write(item)));
    }
}

export async function processEvent(db, event) {
    await db.creditOnce(event.id, event.user, event.amount);
}

const tariffs = { domestic: ["us", 2], international: ["eu", 5] };
export function routeOrder(order) { return tariffs[order.type][0]; }
export function priceOrder(order) { return tariffs[order.type][1]; }

export function snapshot(cache) {
    return structuredClone(cache.records);
}

export function start(source, onChange) {
    source.on("changed", onChange);
    return () => source.off("changed", onChange);
}

export function buildPage(orders, products) {
    const byId = new Map(products.map(item => [item.id, item]));
    return orders.map(order => byId.get(order.sku));
}
