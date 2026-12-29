package main

import (
	"bufio"
	"gateway/protocol"
	"os"
	"strings"
)

func main() {
	rows := bufio.NewScanner(os.Stdin)
	writer := bufio.NewWriter(os.Stdout)
	for rows.Scan() {
		fields := strings.Fields(rows.Text())
		if len(fields) < 2 || len(fields[0]) != 1 || len(fields[1]) != 10 {
			os.Exit(2)
		}
		s := protocol.New(fields[1], fields[0][0])
		for _, op := range fields[2:] {
			writer.WriteByte(s.Execute(op))
		}
		writer.WriteByte('\n')
	}
	if rows.Err() != nil || writer.Flush() != nil {
		os.Exit(1)
	}
}
