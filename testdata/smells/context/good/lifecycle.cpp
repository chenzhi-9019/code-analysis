#include <functional>
#include <mutex>
#include <string>
#include <vector>

struct Controller {
    std::string name;
    std::function<std::string()> delayed() {
        return [copy = name] { return copy; };
    }
};

class BufferView {
    std::vector<int> items;
public:
    const std::vector<int>& contents() const { return items; }
};

struct Watch {
    std::mutex mu;
    std::function<void()> notify;
    void publish() {
        std::function<void()> snapshot;
        {
            std::lock_guard<std::mutex> lock(mu);
            snapshot = notify;
        }
        if (snapshot) snapshot();
    }
};

class Exporter {
public:
    virtual ~Exporter() = default;
    virtual std::string run() = 0;
};
struct Csv : Exporter {
    std::string run() override { return "csv"; }
};

class Quota {
    std::mutex mu;
    int used = 0;
public:
    bool claim(int limit) {
        std::lock_guard<std::mutex> lock(mu);
        if (used >= limit) return false;
        ++used;
        return true;
    }
};

constexpr int queue_capacity = 1024;
constexpr int retry_limit = 1024;
bool queueReady(int pending) { return pending < queue_capacity; }
bool allowRetry(int attempts) { return attempts < retry_limit; }
