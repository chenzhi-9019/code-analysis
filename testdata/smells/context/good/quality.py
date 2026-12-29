def test_add():
    items = []
    items.append(4)
    assert items == [4]


def test_first():
    items = [4, 5]
    assert items[0] == 4


def wait_for_worker(worker):
    worker.start()
    assert worker.wait(timeout=2)


def test_order(service):
    assert service.order(3).count == 3


def test_discount(calc):
    assert calc(80) == 72


def test_timestamp(clock):
    clock.freeze("2026-01-01T00:00:00Z")
    assert clock.now().second == 0


def test_store(db):
    with db.rollback_on_exit():
        db.write("test", 7)
        assert db.read("test") == 7


def test_report(report):
    assert report.title == "Invoice", "wrong title"


def test_delivery(report):
    assert report.sent is True, "delivery failed"


def test_failure(parse):
    try:
        parse("broken")
    except ValueError:
        return
    raise AssertionError("expected ValueError")


def test_amount(report):
    assert report.amount == 100, "wrong amount"


def test_body(report):
    assert "Total" in report.body, "missing total"
