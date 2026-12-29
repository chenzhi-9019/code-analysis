def rows(client, feed):
    for page in client.fetch(feed):
        yield from page.data


def import_feed(client, feed):
    return list(rows(client, feed))


def preview_feed(client, feed):
    return [row.name for row in rows(client, feed)]


def export_region(region, writer):
    writer.write(region)


def request(subject, billing):
    return billing.charge(subject)


def amount_text(invoice, currency, formatter):
    return formatter.money(invoice.total, currency)


def notify(event, connection):
    return connection.send_and_confirm(event)


def read_page(page, origin):
    return origin.read(page)


def create_service(repository, factory):
    return factory(repository)


def invoke(controller, value):
    return controller.send_when_ready(value)


def run_probe(probe):
    return probe(timeout_ms=5000)


def wait_for_results(worker):
    return worker.wait(timeout_seconds=5)
