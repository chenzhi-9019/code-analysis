def process_payment(req, container):
    payment = container.resolve("payment")
    return payment.execute(req)


def create_order(billing, stock, ship, order):
    reservation = stock.reserve(order)
    receipt = billing.charge(order)
    return ship.dispatch(order, reservation, receipt)


def snapshot(core):
    return core.__dict__


def migrate(store):
    store.drop_column("legacy")
    store.add_column("replacement")


def synchronize(profile, bus):
    bus.emit("profile.updated", profile)


def index_updates(event, bus):
    bus.emit("profile.updated", event)


def render(invoice):
    return invoice.repository.session.customer_cache[invoice.customer_id].name


def schedule(runtime, value):
    runtime.eval_class("unknown.vendor." + value).run()


def acquire(request, replica):
    if request.plan == "free":
        return replica.connect(request)
    if request.plan == "paid":
        return replica.connect(request)
    return None


def drain(queue):
    while queue.depth:
        queue.push(queue.pop())
