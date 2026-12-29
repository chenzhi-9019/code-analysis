def backoff(delay, policy):
    timeout = delay
    timeout = min(timeout, policy.timeout)
    return timeout
