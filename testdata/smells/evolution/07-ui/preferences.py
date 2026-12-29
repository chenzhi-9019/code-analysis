def display(name):
    return name.strip().upper()


def save(db, name):
    db.insert(name)


def fee(plan):
    return 1
