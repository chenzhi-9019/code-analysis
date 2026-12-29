package protocol

import "gateway/fabric"

type Session struct {
	state fabric.Ledger
	saved *fabric.Ledger
}

func New(ports string, backup byte) *Session {
	s := new(Session)
	for i := 0; i < 10; i++ {
		s.state.Balance[i] = fabric.Capacity(ports[i])
	}
	s.state.Balance[fabric.Standby] = fabric.Capacity(backup)
	return s
}

func (s *Session) Execute(cmd string) byte {
	switch cmd {
	case "N":
		s.state.Tickets = [26]int{}
	case "[":
		if s.saved != nil {
			return 'E'
		}
		copyOfState := s.state
		s.saved = &copyOfState
	case "~", "]":
		if s.saved == nil {
			return 'E'
		}
		if cmd == "~" {
			s.state = *s.saved
		}
		s.saved = nil
	default:
		if len(cmd) == 3 && cmd[0] == '=' {
			port := int(cmd[1]) - '0'
			if cmd[1] == 'B' {
				port = fabric.Standby
			} else if port < 0 || port >= 10 {
				return 'E'
			}
			value := fabric.Capacity(cmd[2])
			if value < -1 {
				return 'E'
			}
			s.state.Balance[port] = value
		} else {
			return s.parseRequest(cmd)
		}
	}
	return 'K'
}

func (s *Session) parseRequest(text string) byte {
	key := -1
	if len(text) == 3 && text[0] >= 'A' && text[0] <= 'Z' {
		key = int(text[0] - 'A')
		text = text[1:]
	}
	if len(text) != 2 || text[0] < '0' || text[0] > '9' || text[1] < '0' || text[1] > '9' {
		return 'E'
	}
	return s.state.Request(key, int(text[0]-'0'), int(text[1]-'0')+1)
}
