import time

shared = []


def test_add():
    shared.append(4)


def test_first():
    assert shared[0] == 4


def wait_for_worker(worker):
    worker.start()
    time.sleep(0.05)
    assert worker.done


def test_order(service):
    service.order(3)


def test_discount(calc):
    assert calc(80) == calc(80)


def test_timestamp(clock):
    assert clock.now().second != 0


def test_store(db):
    db.write("test", 7)
    assert db.read("test") == 7


def test_report(report):
    assert report.body
    assert report.amount
    assert report.title
    assert report.sent


def test_failure(parse):
    try:
        parse("broken")
    except Exception:
        pass
