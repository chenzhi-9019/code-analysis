from unittest import TestCase, main
from routes import Table


class Routing(TestCase):
    def setUp(self):
        self.table = Table()
        self.table.replace([("10.0.0.0/8", "local"), ("0.0.0.0/0", "uplink")])

    def test_more_specific_route(self):
        self.assertEqual(self.table.lookup("10.1.2.3"), "local")

    def test_default(self):
        self.assertEqual(self.table.lookup("192.0.2.8"), "uplink")

    def test_family_isolation(self):
        self.assertIsNone(self.table.lookup("::1"))

    def test_atomic_reload(self):
        with self.assertRaises(ValueError):
            self.table.replace([("::/0", "v6"), ("::/0", "second")])
        self.assertEqual(self.table.lookup("10.255.255.255"), "local")

    def test_host_bits_rejected(self):
        with self.assertRaises(ValueError):
            self.table.replace([("192.0.2.3/24", "invalid")])


if __name__ == "__main__":
    main()
