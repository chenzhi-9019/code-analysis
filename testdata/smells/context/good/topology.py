def process_payment(req, payment):
    return payment.execute(req)


def create_order(workflow, order):
    return workflow.start_with_compensation(order)


def snapshot(core):
    return {"id": core.id, "name": core.name}


def migrate(store):
    store.add_column("replacement")
    store.backfill("legacy", "replacement")


def synchronize(profile, bus):
    bus.emit("profile.updated", {"id": profile.id})


def index_updates(event, index):
    index.upsert(event["id"])


def render(view):
    return view.customer_name


def schedule(registry, value):
    registry.lookup(value).run()


def acquire(request, replica):
    if request.plan in ("free", "paid"):
        return replica.connect(request)
    return None


def drain(queue):
    while queue.depth:
        queue.consume(queue.pop())
