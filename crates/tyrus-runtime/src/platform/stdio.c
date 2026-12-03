#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

#ifdef _WIN32
#define NOMINMAX
#include <windows.h>
#endif

static size_t tyrus_write_descriptor(const void *buffer, size_t bytes, int descriptor) {
#ifdef _WIN32
    DWORD standard_handle = descriptor == 2 ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE;
    HANDLE handle = GetStdHandle(standard_handle);
    if (handle == NULL || handle == INVALID_HANDLE_VALUE) return 0;
    DWORD console_mode;
    if (GetConsoleMode(handle, &console_mode)) {
        FILE *stream = descriptor == 2 ? stderr : stdout;
        return fwrite(buffer, 1, bytes, stream);
    }
    const unsigned char *cursor = (const unsigned char *)buffer;
    size_t written_total = 0;
    while (written_total < bytes) {
        size_t remaining = bytes - written_total;
        DWORD chunk = remaining > MAXDWORD ? MAXDWORD : (DWORD)remaining;
        DWORD written = 0;
        if (!WriteFile(handle, cursor + written_total, chunk, &written, NULL) || written == 0) break;
        written_total += written;
    }
    return written_total;
#else
    FILE *stream = descriptor == 2 ? stderr : stdout;
    return fwrite(buffer, 1, bytes, stream);
#endif
}

size_t tyrus_stdio_write(const void *buffer, size_t bytes, int descriptor) {
    return tyrus_write_descriptor(buffer, bytes, descriptor);
}

int tyrus_stdio_flush(int descriptor) {
#ifdef _WIN32
    DWORD standard_handle = descriptor == 2 ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE;
    HANDLE handle = GetStdHandle(standard_handle);
    DWORD console_mode;
    if (handle != NULL && handle != INVALID_HANDLE_VALUE && GetConsoleMode(handle, &console_mode)) {
        FILE *stream = descriptor == 2 ? stderr : stdout;
        return fflush(stream);
    }
    return 0;
#else
    FILE *stream = descriptor == 2 ? stderr : stdout;
    return fflush(stream);
#endif
}

int tyrus_dprintf(int descriptor, const char *format, ...) {
#ifdef _WIN32
    va_list arguments;
    va_start(arguments, format);
    va_list measure_arguments;
    va_copy(measure_arguments, arguments);
    int required = _vscprintf(format, measure_arguments);
    va_end(measure_arguments);
    if (required < 0) {
        va_end(arguments);
        return -1;
    }
    size_t capacity = (size_t)required + 1;
    char stack_buffer[1024];
    char *buffer = capacity <= sizeof(stack_buffer) ? stack_buffer : (char *)malloc(capacity);
    if (buffer == NULL) {
        va_end(arguments);
        return -1;
    }
    int formatted = vsnprintf(buffer, capacity, format, arguments);
    va_end(arguments);
    size_t written = formatted < 0 ? 0 : tyrus_write_descriptor(buffer, (size_t)formatted, descriptor);
    if (formatted >= 0 && written == (size_t)formatted) tyrus_stdio_flush(descriptor);
    if (buffer != stack_buffer) free(buffer);
    return formatted >= 0 && written == (size_t)formatted ? formatted : -1;
#else
    FILE *stream = descriptor == 2 ? stderr : stdout;
    va_list arguments;
    va_start(arguments, format);
    int result = vfprintf(stream, format, arguments);
    va_end(arguments);
    fflush(stream);
    return result;
#endif
}
