import re
from copy import deepcopy
from routing import CAP, Fabric


class Session:
    def __init__(self, reserve, channels):
        self.live = Fabric([CAP[c] for c in channels + reserve])
        self.saved = None

    def execute(self, op):
        if op == "[" and self.saved is None:
            self.saved = deepcopy(self.live)
        elif op in ("]", "~") and self.saved is not None:
            if op == "~":
                self.live = self.saved
            self.saved = None
        elif op == "N":
            self.live.accepted.clear()
        elif re.fullmatch(r"=[0-9B][0-9FX]", op):
            index = 10 if op[1] == "B" else int(op[1])
            self.live.available[index] = CAP[op[2]]
        elif re.fullmatch(r"[A-Z]?[0-9]{2}", op):
            return self.live.submit(op[:-2], op[-2:])
        else:
            return "E"
        return "K"
