def active_listener(event):
    normalized = event.strip()
    return normalized.lower()


def main():
    return list(map(active_listener, ["UP", " DOWN"]))
