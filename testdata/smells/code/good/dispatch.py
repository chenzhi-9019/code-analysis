def retry(delay, policy):
    timeout = min(delay, policy.timeout)
    policy.note_attempt()
    return timeout


def schedule(start, now, delay):
    due = max(start, now)
    due = due + delay
    return due
