package invoice

type Invoice struct { Discount int }
type Line struct { Unit, Count, Freight int }

func (l Line) Total() int { return l.Unit*l.Count + l.Freight }
func (i Invoice) Price(l Line) int { return l.Total() - i.Discount }
