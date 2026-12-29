#include <pthread.h>
extern pthread_mutex_t jobs, ports;
void WaitResponse(void);

void pump(void) {
    pthread_mutex_lock(&jobs);
    pthread_mutex_lock(&ports);
    pthread_mutex_unlock(&ports);
    pthread_mutex_unlock(&jobs);
    WaitResponse();
}

void drain(void) {
    pthread_mutex_lock(&jobs);
    pthread_mutex_lock(&ports);
    pthread_mutex_unlock(&ports);
    pthread_mutex_unlock(&jobs);
}
