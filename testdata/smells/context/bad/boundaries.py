def import_feed(client, feed):
    return [row for page in client.fetch(feed) for row in page.data]


def preview_feed(client, feed):
    return [row.name for page in client.fetch(feed) for row in page.data]


class Site:
    def __init__(self, region, rack, coordinate):
        self.region = region
        self.rack = rack
        self.coordinate = coordinate


def export_region(site, writer):
    writer.write(site)


def request(domain, subject, hub):
    hub.publish("bill", subject)
    return hub.last_response("bill")


def amount_text(invoice, currency, formatter):
    if currency == "CNY":
        return "¥" + str(invoice.total)
    return formatter.money(invoice.total, currency)


def notify(event, connection):
    connection.write(event)
    return True


def read_page(page, origin):
    if origin.supports_cache():
        if page.key in origin.cache:
            return origin.cache[page.key]
        value = origin.read(page)
        origin.cache[page.key] = value
        return value
    return origin.read(page)


def create_service():
    from adapter import SqlRepository
    return SqlRepository("sql://inside-cluster")


def invoke(controller, value):
    if not controller.is_started:
        controller.connect()
        controller.sync()
    return controller.send(value)


def run_probe(probe):
    return probe(5000)


def wait_for_results(worker):
    return worker.wait(5000)
