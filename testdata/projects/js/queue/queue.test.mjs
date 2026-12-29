import { test } from "node:test";
import assert from "node:assert/strict";
import { Pending } from "./queue.mjs";

test("concurrent requests share the same operation", async () => {
    const q = new Pending();
    let calls = 0;
    const a = q.submit("upload", () => ++calls);
    const b = q.submit("upload", () => ++calls);
    assert.equal(a, b);
    assert.deepEqual(await Promise.all([a, b]), [1, 1]);
    assert.equal(await q.submit("upload", () => ++calls), 2);
});

test("synchronous failure permits retry", async () => {
    const q = new Pending();
    await assert.rejects(q.submit("save", () => { throw Error("offline"); }), /offline/);
    assert.equal(await q.submit("save", () => 9), 9);
});

test("different keys proceed independently", async () => {
    const q = new Pending();
    const slow = q.submit("a", () => 4);
    const fast = q.submit("b", () => 7);
    assert.deepEqual(await Promise.all([slow, fast]), [4, 7]);
});
