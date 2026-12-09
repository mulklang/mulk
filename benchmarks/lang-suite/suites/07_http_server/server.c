#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static const char RESP_JSON[] =
    "HTTP/1.1 200 OK\r\n"
    "Content-Type: application/json\r\n"
    "Content-Length: 27\r\n"
    "Connection: keep-alive\r\n"
    "\r\n"
    "{\"message\":\"Hello, World!\"}";

static const char RESP_CLOSE[] =
    "HTTP/1.1 200 OK\r\n"
    "Content-Type: application/json\r\n"
    "Content-Length: 27\r\n"
    "Connection: close\r\n"
    "\r\n"
    "{\"message\":\"Hello, World!\"}";

typedef struct { int lfd; } WorkerArg;

static void* worker_loop(void* arg) {
    int lfd = ((WorkerArg*)arg)->lfd;
    char buf[4096];
    for (;;) {
        int cli = accept(lfd, NULL, NULL);
        if (cli < 0) continue;
        int yes = 1;
        setsockopt(cli, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
        size_t fill = 0;
        for (;;) {
            ssize_t n = recv(cli, buf + fill, sizeof(buf) - 1 - fill, 0);
            if (n <= 0) break;
            fill += (size_t)n;
            buf[fill] = '\0';
            char* end = strstr(buf, "\r\n\r\n");
            if (!end) {
                if (fill >= sizeof(buf) - 1) break;
                continue;
            }
            int want_close = (strstr(buf, "Connection: close") != NULL);
            const char* resp = want_close ? RESP_CLOSE : RESP_JSON;
            size_t rlen = want_close ? sizeof(RESP_CLOSE) - 1 : sizeof(RESP_JSON) - 1;
            send(cli, resp, rlen, 0);
            if (want_close) break;
            size_t consumed = (size_t)((end + 4) - buf);
            if (fill > consumed) {
                memmove(buf, end + 4, fill - consumed);
                fill -= consumed;
            } else {
                fill = 0;
            }
        }
        close(cli);
    }
    return NULL;
}

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    const char* penv = getenv("PORT");
    int port = penv ? atoi(penv) : 8080;
    int lfd = socket(AF_INET, SOCK_STREAM, 0);
    int yes = 1;
    setsockopt(lfd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (bind(lfd, (struct sockaddr*)&addr, sizeof(addr)) != 0 || listen(lfd, 256) != 0) return 1;

    WorkerArg wa = { lfd };
    pthread_t ths[8];
    for (int i = 0; i < 8; ++i) pthread_create(&ths[i], NULL, worker_loop, &wa);
    for (int i = 0; i < 8; ++i) pthread_join(ths[i], NULL);
    return 0;
}
