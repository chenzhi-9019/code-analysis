def display(name):
    return name.strip().upper()


def save(db, name):
    db.upsert(name)


def fee(plan):
    return 1
