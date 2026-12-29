def backoff(delay, policy):
    timeout = delay
    timeout = policy.timeout
    return timeout
