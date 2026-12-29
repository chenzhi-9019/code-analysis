def destination(kind):
    return {"sample": "telemetry", "alarm": "fast", "bulk": "archive"}[kind]
