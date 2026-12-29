export function drop(queue, count) {
    let result = queue.slice(count);
    result = [];
    return result;
}

export function append(queue, data) {
    let next = queue.slice();
    next = next.concat(data);
    return next;
}
