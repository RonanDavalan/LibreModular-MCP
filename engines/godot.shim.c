/* Relie un client X à un Xvfb par des paires de prises, là où socket(AF_UNIX) est refusé.
 * Le lanceur crée une paire de contrôle et la nomme : LMM_X_SERVE côté serveur, LMM_X_CONNECT
 * côté client. Une connexion est une paire neuve dont le client envoie un bout au serveur. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#define MAX_FD 4096
static char fake[MAX_FD];
static int listener = -1;

static int control(const char *name) {
    const char *value = getenv(name);
    return value ? atoi(value) : -1;
}

int socket(int domain, int type, int protocol) {
    static int (*real)(int, int, int);
    if (!real) real = dlsym(RTLD_NEXT, "socket");
    if (domain != AF_UNIX) return real(domain, type, protocol);
    int fd;
    if (control("LMM_X_SERVE") >= 0) {
        fd = fcntl(control("LMM_X_SERVE"), type & SOCK_CLOEXEC ? F_DUPFD_CLOEXEC : F_DUPFD, 3);
        listener = fd;
    } else {
        int ends[2];
        if (socketpair(AF_UNIX, type, 0, ends)) return -1;
        close(ends[1]);
        fd = ends[0];
    }
    if (fd >= 0 && fd < MAX_FD) fake[fd] = 1;
    return fd;
}

int bind(int fd, const struct sockaddr *address, socklen_t length) {
    static int (*real)(int, const struct sockaddr *, socklen_t);
    if (!real) real = dlsym(RTLD_NEXT, "bind");
    if (fd >= 0 && fd < MAX_FD && fake[fd]) return 0;
    return real(fd, address, length);
}

int listen(int fd, int backlog) {
    static int (*real)(int, int);
    if (!real) real = dlsym(RTLD_NEXT, "listen");
    if (fd >= 0 && fd < MAX_FD && fake[fd]) return 0;
    return real(fd, backlog);
}

int connect(int fd, const struct sockaddr *address, socklen_t length) {
    static int (*real)(int, const struct sockaddr *, socklen_t);
    if (!real) real = dlsym(RTLD_NEXT, "connect");
    if (fd < 0 || fd >= MAX_FD || !fake[fd]) return real(fd, address, length);
    const struct sockaddr_un *local = (const struct sockaddr_un *)address;
    size_t size = length - sizeof(sa_family_t);
    if (control("LMM_X_CONNECT") < 0 || !memmem(local->sun_path, size, ".X11-unix/X", 11)) {
        errno = ECONNREFUSED;
        return -1;
    }
    int ends[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, ends)) return -1;
    char byte = 0, space[CMSG_SPACE(sizeof(int))] = {0};
    struct iovec part = {&byte, 1};
    struct msghdr message = {0};
    message.msg_iov = &part;
    message.msg_iovlen = 1;
    message.msg_control = space;
    message.msg_controllen = sizeof(space);
    struct cmsghdr *header = CMSG_FIRSTHDR(&message);
    header->cmsg_level = SOL_SOCKET;
    header->cmsg_type = SCM_RIGHTS;
    header->cmsg_len = CMSG_LEN(sizeof(int));
    memcpy(CMSG_DATA(header), &ends[1], sizeof(int));
    int status = sendmsg(control("LMM_X_CONNECT"), &message, 0) == 1 ? 0 : -1;
    int flags = fcntl(fd, F_GETFL), descriptor = fcntl(fd, F_GETFD);
    if (!status && dup2(ends[0], fd) < 0) status = -1;
    if (!status) {
        fcntl(fd, F_SETFL, flags);
        fcntl(fd, F_SETFD, descriptor);
    }
    close(ends[0]);
    close(ends[1]);
    return status;
}

static int receive(int fd, int flags) {
    char byte, space[CMSG_SPACE(sizeof(int))];
    struct iovec part = {&byte, 1};
    struct msghdr message = {0};
    message.msg_iov = &part;
    message.msg_iovlen = 1;
    message.msg_control = space;
    message.msg_controllen = sizeof(space);
    if (recvmsg(fd, &message, flags & SOCK_CLOEXEC ? MSG_CMSG_CLOEXEC : 0) != 1) return -1;
    struct cmsghdr *header = CMSG_FIRSTHDR(&message);
    if (!header || header->cmsg_type != SCM_RIGHTS) {
        errno = ECONNABORTED;
        return -1;
    }
    int client;
    memcpy(&client, CMSG_DATA(header), sizeof(int));
    if (flags & SOCK_NONBLOCK) fcntl(client, F_SETFL, fcntl(client, F_GETFL) | O_NONBLOCK);
    return client;
}

int accept4(int fd, struct sockaddr *address, socklen_t *length, int flags) {
    static int (*real)(int, struct sockaddr *, socklen_t *, int);
    if (!real) real = dlsym(RTLD_NEXT, "accept4");
    if (fd != listener) return real(fd, address, length, flags);
    int client = receive(fd, flags);
    if (client >= 0 && address && length && *length >= sizeof(sa_family_t)) {
        ((struct sockaddr_un *)address)->sun_family = AF_UNIX;
        *length = sizeof(sa_family_t);
    }
    return client;
}

int accept(int fd, struct sockaddr *address, socklen_t *length) {
    return accept4(fd, address, length, 0);
}
