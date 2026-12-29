from dataclasses import dataclass, field

CAP = {**{str(i): i for i in range(10)}, "F": 10, "X": -1}


@dataclass
class Fabric:
    available: list[int]
    accepted: dict[str, str] = field(default_factory=dict)

    def submit(self, ticket, code):
        if ticket in self.accepted:
            return "D" if self.accepted[ticket] == code else "C"
        primary, cost = int(code[0]), int(code[1]) + 1
        for index, result in ((primary, "P"), (10, "B")):
            if self.available[index] >= cost:
                if ticket:
                    self.available[index] -= cost
                    self.accepted[ticket] = code
                return result
        return "U" if self.available[primary] == self.available[10] == -1 else "Q"
