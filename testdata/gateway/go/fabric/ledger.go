package fabric

const Standby = 10

type Ledger struct {
	Balance [11]int
	Tickets [26]int
}

func Capacity(c byte) int {
	switch c {
	case 'F':
		return 10
	case 'X':
		return -1
	default:
		if c >= '0' && c <= '9' {
			return int(c - '0')
		}
		return -2
	}
}

func (l *Ledger) Request(key int, lane int, cost int) byte {
	token := lane*10 + cost
	if key >= 0 && l.Tickets[key] > 0 {
		if l.Tickets[key] == token {
			return 'D'
		}
		return 'C'
	}
	for _, port := range []int{lane, Standby} {
		if l.Balance[port] < cost {
			continue
		}
		if key >= 0 {
			l.Balance[port] -= cost
			l.Tickets[key] = token
		}
		if port == Standby {
			return 'B'
		}
		return 'P'
	}
	if l.Balance[lane] < 0 && l.Balance[Standby] < 0 {
		return 'U'
	}
	return 'Q'
}
