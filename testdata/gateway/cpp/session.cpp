#include "router.hpp"
#include <stdexcept>

static bool digit(char x) { return x >= '0' && x <= '9'; }

static int units(char x) {
    if (digit(x)) return x - '0';
    if (x == 'F') return 10;
    return x == 'X' ? -1 : -2;
}

Session::Session(std::string_view lanes, char spare) {
    if (lanes.size() != 10) throw std::invalid_argument("lane count");
    for (size_t i = 0; i < lanes.size(); ++i) current.capacity[i] = units(lanes[i]);
    current.capacity.back() = units(spare);
}

char Session::control(char action) {
    if (action == 'N') current.receipts.clear();
    else if (action == '[' && !checkpoint) checkpoint = current;
    else if (checkpoint && (action == '~' || action == ']')) {
        if (action == '~') current = std::move(*checkpoint);
        checkpoint.reset();
    } else return 'E';
    return 'K';
}

char Session::dispatch(std::string_view event) {
    if (event.size() == 1) return control(event.front());
    char key = 0;
    if (event.size() == 3) {
        if (event[0] == '=') {
            auto value = units(event[2]);
            if (value == -2 || (!digit(event[1]) && event[1] != 'B')) return 'E';
            current.capacity[event[1] == 'B' ? 10 : event[1]-'0'] = value;
            return 'K';
        }
        key = event.front();
        if (key < 'A' || key > 'Z') return 'E';
        event.remove_prefix(1);
    }
    if (event.size() != 2 || !digit(event[0]) || !digit(event[1])) return 'E';
    return current.admit(event[0]-'0', event[1]-'0'+1, key);
}
