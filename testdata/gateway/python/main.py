import sys
from session import Session


def process(line):
    reserve, channels, *events = line.split()
    session = Session(reserve, channels)
    return "".join(session.execute(event) for event in events)


if __name__ == "__main__":
    for row in sys.stdin:
        print(process(row))
