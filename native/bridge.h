#pragma once
#include <cstdint>
#include <cstddef>
using Wide = const wchar_t *;
using Bytes = uint64_t;
extern "C" {
struct Request {
    const Wide *inputs;
    size_t count;
    const Wide *selected;
    size_t selections;
    Wide directory, name;
    uint32_t format, level;
};
void desktop();
void item(void *, Wide, bool, Bytes, Bytes);
void data(void *, const unsigned char *, size_t);
void message(void *, Wide, bool);
void progress(void *, Wide, Bytes, Bytes, size_t);
void interrupt(size_t, bool);
void scan(void *, Wide, bool);
void inspect(void *, Wide, Wide);
void execute(void *, const Request *);
int integrate(void *, int, bool);
}
