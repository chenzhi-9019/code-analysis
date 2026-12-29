export class Pending {
    #jobs = new Map();

    submit(key, operation) {
        const existing = this.#jobs.get(key);
        if (existing) return existing;
        const task = Promise.resolve().then(operation).finally(() => {
            this.#jobs.delete(key);
        });
        this.#jobs.set(key, task);
        return task;
    }
}
