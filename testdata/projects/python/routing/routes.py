from ipaddress import ip_address, ip_network


class Table:
    def __init__(self):
        self.routes = {}

    def replace(self, entries):
        pending = {}
        for prefix, target in entries:
            network = ip_network(prefix)
            if network in pending:
                raise ValueError(prefix)
            pending[network] = target
        self.routes = pending

    def lookup(self, address):
        ip = ip_address(address)
        matches = [net for net in self.routes if ip in net]
        if not matches:
            return None
        best = max(matches, key=lambda net: net.prefixlen)
        return self.routes[best]
