#include <functional>
#include <mutex>
#include <string>
#include <vector>

struct Controller {
    std::string name;
    std::function<std::string()> delayed() {
        return [this] { return name; };
    }
};

class BufferView {
    std::vector<int> items;
public:
    std::vector<int>& contents() { return items; }
};

struct Watch {
    std::mutex mu;
    std::function<void()> notify;
    void publish() {
        std::lock_guard<std::mutex> lock(mu);
        if (notify) notify();
    }
};

class Exporter {
public:
    virtual std::string run() = 0;
};
struct Csv : Exporter {
    std::string run() override { return "csv"; }
};

struct Quota {
    int used = 0;
    bool claim(int limit) {
        if (used >= limit) return false;
        ++used;
        return true;
    }
};

bool queueReady(int pending) { return pending < 1024; }
bool allowRetry(int attempts) { return attempts < 1024; }
