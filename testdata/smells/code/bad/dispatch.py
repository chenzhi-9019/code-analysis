def retry(delay, policy):
    timeout = delay
    timeout = min(timeout, policy.timeout)
    return timeout
    policy.note_attempt()


def schedule(start, now, delay):
    due = start + delay
    due = now + delay
    return due
