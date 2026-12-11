#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static const char* find_bytes(const char* hay, size_t hay_len, const char* needle, size_t needle_len) {
    if (needle_len == 0) return hay;
    if (hay_len < needle_len) return NULL;
    const char* end = hay + (hay_len - needle_len) + 1;
    for (const char* p = hay; p < end; p++) {
        if (p[0] == needle[0] && memcmp(p, needle, needle_len) == 0) return p;
    }
    return NULL;
}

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

static int send_all(int fd, const char* buf, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t w = send(fd, buf + sent, len - sent, 0);
        if (w > 0) sent += (size_t)w;
        else if (w < 0 && errno == EINTR) continue;
        else return -1;
    }
    return 0;
}

static void* client_thread(void* arg) {
    int fd = (int)(intptr_t)arg;
    int yes = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
    char buf[4096];
    size_t fill = 0;
    for (;;) {
        if (fill >= sizeof(buf) - 1) break;
        ssize_t n = recv(fd, buf + fill, sizeof(buf) - 1 - fill, 0);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        fill += (size_t)n;
        buf[fill] = '\0';
        for (;;) {
            const char* end = find_bytes(buf, fill, "\r\n\r\n", 4);
            if (!end) break;
            size_t consumed = (size_t)((end + 4) - buf);
            int want_close = (find_bytes(buf, consumed, "Connection: close", 17) != NULL);
            const char* resp = want_close ? RESP_CLOSE : RESP_JSON;
            size_t rlen = want_close ? sizeof(RESP_CLOSE) - 1 : sizeof(RESP_JSON) - 1;
            if (send_all(fd, resp, rlen) != 0 || want_close) {
                close(fd);
                return NULL;
            }
            if (fill > consumed) {
                memmove(buf, end + 4, fill - consumed);
                fill -= consumed;
                buf[fill] = '\0';
            } else {
                fill = 0;
                buf[0] = '\0';
                break;
            }
        }
    }
    close(fd);
    return NULL;
}

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    const char* penv = getenv("PORT");
    int port = penv ? atoi(penv) : 8080;
    int lfd = socket(AF_INET, SOCK_STREAM, 0);
    int yes = 1;
    setsockopt(lfd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (bind(lfd, (struct sockaddr*)&addr, sizeof(addr)) != 0 || listen(lfd, 2048) != 0) {
        close(lfd);
        return 1;
    }

    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    pthread_attr_setstacksize(&attr, 65536);
    for (;;) {
        int cli = accept(lfd, NULL, NULL);
        if (cli < 0) continue;
        pthread_t th;
        if (pthread_create(&th, &attr, client_thread, (void*)(intptr_t)cli) != 0) {
            close(cli);
        }
    }
    pthread_attr_destroy(&attr);
    close(lfd);
    return 0;
}
