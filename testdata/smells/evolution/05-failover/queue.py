def destination(kind):
    return {"sample": "telemetry", "alarm": "fast", "bulk": "archive",
            "probe": "health", "handoff": "recovery"}[kind]
