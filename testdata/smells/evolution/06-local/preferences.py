def display(name):
    return name.strip()


def save(db, name):
    db.insert(name)


def fee(plan):
    return 1
