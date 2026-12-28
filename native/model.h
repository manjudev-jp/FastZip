#pragma once
#include "bridge.h"
#include <algorithm>
#include <atomic>
#include <functional>
#include <map>
#include <memory>
#include <set>
#include <string>
#include <thread>
#include <utility>
#include <vector>
#include <filesystem>
namespace fs = std::filesystem;
using Str = std::wstring;
using Paths = std::vector<Str>;
using std::max;
using std::min;
using std::to_wstring;
Str lower(Str s) {
    if (!s.empty())
        CharLowerBuffW(s.data(), DWORD(s.size()));
    return s;
}
bool ends(const Str &s, Wide ext) {
    size_t n = wcslen(ext);
    return s.size() >= n && !_wcsicmp(s.c_str() + s.size() - n, ext);
}
bool packed(const Str &s) {
    return ends(s, L".zip") || ends(s, L".7z") || ends(s, L".tar.gz") || ends(s, L".tgz");
}
bool picture(const Str &s) {
    for (auto e : {L".png", L".jpg", L".jpeg", L".gif", L".bmp", L".webp"})
        if (ends(s, e))
            return true;
    return false;
}
Str base(const Str &s) {
    auto pos = s.find_last_of(L"\\/");
    return pos == Str::npos ? s : s.substr(pos + 1);
}
Str parent(const Str &s) {
    return fs::path(s).parent_path().wstring();
}
Str stem(const Str &s) {
    return ends(s, L".tar.gz") ? base(s).substr(0, base(s).size() - 7) : fs::path(s).stem().wstring();
}
Str sizeText(Bytes n) {
    if (n < 1024)
        return to_wstring(n) + L" B";
    double v = double(n);
    int i = 0;
    while (v >= 1024 && i < 4) {
        v /= 1024;
        ++i;
    }
    wchar_t buf[48];
    swprintf_s(buf, L"%.1f ", v);
    return Str(buf) + std::array<Wide, 5>{L"B", L"KiB", L"MiB", L"GiB", L"TiB"}[i];
}
Str dateText(Bytes n) {
    if (!n)
        return L"";
    ULARGE_INTEGER t;
    t.QuadPart = (n + 11644473600ULL) * 10000000ULL;
    FILETIME f{t.LowPart, t.HighPart}, local;
    SYSTEMTIME st;
    if (!FileTimeToLocalFileTime(&f, &local) || !FileTimeToSystemTime(&local, &st))
        return L"";
    wchar_t buf[48];
    swprintf_s(buf, L"%04d/%02d/%02d  %02d:%02d", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute);
    return buf;
}
struct Row {
    Str name;
    bool folder;
    Bytes size, modified;
    Str type() const {
        if (folder)
            return L"フォルダー";
        if (packed(name))
            return L"圧縮ファイル";
        Str ext = fs::path(name).extension().wstring();
        if (ext.size() <= 1)
            return L"ファイル";
        CharUpperBuffW(ext.data(), DWORD(ext.size()));
        return ext.substr(1) + (picture(name) ? L" 画像" : L" ファイル");
    }
};
using Rows = std::vector<Row>;
struct Picture;
struct Result {
    std::shared_ptr<Picture> image;
    Rows rows;
    std::vector<unsigned char> bytes;
    Str text;
    bool error = false;
};
extern "C" void item(void *c, Wide name, bool folder, Bytes size, Bytes modified) {
    static_cast<Result *>(c)->rows.push_back({name, folder, size, modified});
}
extern "C" void message(void *c, Wide text, bool error) {
    auto &r = *static_cast<Result *>(c);
    r.text = text;
    r.error = error;
}
extern "C" void data(void *c, const unsigned char *p, size_t n) {
    static_cast<Result *>(c)->bytes.assign(p, p + n);
}
struct Task {
    Paths files, members;
    Str dir, name;
    unsigned format = 1, level = 6;
    bool open = false, close = false;
    void run(Result &r) const {
        std::vector<Wide> paths, entries;
        for (auto &v : files)
            paths.push_back(v.c_str());
        for (auto &v : members)
            entries.push_back(v.c_str());
        Request args{paths.data(), paths.size(), entries.data(), entries.size(),
                     dir.c_str(),  name.c_str(), format,         level};
        execute(&r, &args);
    }
};

// Each lane retains only the latest requested work. The UI polls completion
// while busy. Superseded work never publishes stale rows or preview pixels.
struct Lane {
    size_t id;
    std::thread worker;
    std::atomic<bool> ready{false};
    Result output;
    using Work = std::function<void(Result &)>;
    Work queued;
    bool discard = false;
    explicit Lane(size_t id) : id(id) {}
    bool running() const { return worker.joinable(); }
    void cancel() {
        queued = {};
        if (running()) {
            discard = true;
            interrupt(id, true);
        }
    }
    void start(Work work) {
        if (running()) {
            cancel();
            queued = std::move(work);
            return;
        }
        interrupt(id, false);
        discard = false;
        ready = false;
        worker = std::thread([this, w = std::move(work)] {
            try {
                w(output);
            } catch (...) {
                output.error = true;
                output.text = L"処理を続行できませんでした。";
            }
            ready = true;
        });
    }
    void poll(const std::function<void(Result)> &accept) {
        if (!running() || !ready)
            return;
        worker.join();
        Result r = std::exchange(output, Result{});
        if (queued)
            start(std::exchange(queued, Work{}));
        else if (!discard)
            accept(std::move(r));
    }
    ~Lane() {
        cancel();
        if (running())
            worker.join();
    }
};
struct Location {
    Str path, inside;
    bool archive = false;
    Str title() const {
        auto s = base(inside.empty() ? path : inside);
        return s.empty() ? path : s;
    }
    Str full() const { return inside.empty() ? path : path + L" / " + inside; }
};
struct Browser {
    Location here;
    std::vector<Location> back, forward;
    Rows all, rows;
    std::vector<size_t> visible, order;
    std::set<Str> selected;
    Paths basket;
    int column = 0;
    bool desc = false;
    Str member(const Str &name) const { return here.inside.empty() ? name : here.inside + L"/" + name; }
    Str path(const Row &r) const {
        return here.archive ? member(r.name) : (fs::path(here.path) / r.name).wstring();
    }
    const Row &at(int i) const { return rows[visible[i]]; }
    bool valid(int i) const { return i >= 0 && size_t(i) < visible.size(); }
    void branch() {
        rows.clear();
        Str prefix = here.inside.empty() ? L"" : here.inside + L"/";
        std::set<Str> dirs;
        for (auto &r : all) {
            if (r.name.compare(0, prefix.size(), prefix) != 0)
                continue;
            auto slash = r.name.find(L'/', prefix.size());
            auto name = r.name.substr(prefix.size(), slash - prefix.size());
            if (name.empty())
                continue;
            bool dir = slash != Str::npos || r.folder;
            if (dir && !dirs.insert(name).second)
                continue;
            rows.push_back({std::move(name), dir, r.size, r.modified});
        }
    }
    Paths selection() const {
        if (!here.archive)
            return {selected.begin(), selected.end()};
        Paths out;
        for (auto &r : all) {
            Str key = r.name;
            for (;;) {
                if (selected.count(key)) {
                    out.push_back(r.name);
                    break;
                }
                auto i = key.rfind(L'/');
                if (i == Str::npos)
                    break;
                key.resize(i);
            }
        }
        return out;
    }
    void sort() {
        order.resize(rows.size());
        for (size_t i = 0; i < rows.size(); ++i)
            order[i] = i;
        std::sort(order.begin(), order.end(), [this](size_t x, size_t y) {
            auto &a = rows[x];
            auto &b = rows[y];
            if (a.folder != b.folder)
                return a.folder;
            int cmp = 0;
            if (column == 1)
                cmp = (a.modified > b.modified) - (a.modified < b.modified);
            if (column == 2)
                cmp = a.type().compare(b.type());
            if (column == 3)
                cmp = (a.size > b.size) - (a.size < b.size);
            if (!cmp)
                cmp = StrCmpLogicalW(a.name.c_str(), b.name.c_str());
            return desc ? cmp > 0 : cmp < 0;
        });
    }
    void filter(const Str &needle) {
        if (needle.empty()) {
            visible = order;
            return;
        }
        // Fold the short query once, without allocating a second copy of every
        // file name. Keep Windows matching for non-ASCII case pairs and UTF-16
        // surrogate pairs, which cannot be folded independently.
        auto lo = lower(needle);
        auto hi = needle;
        CharUpperBuffW(hi.data(), DWORD(hi.size()));
        bool windows = false;
        for (size_t i = 0; i < needle.size(); ++i) {
            if ((needle[i] >= 128 && lo[i] != hi[i]) || (needle[i] >= 0xd800 && needle[i] <= 0xdfff))
                windows = true;
        }
        const bool exact = lo == hi;
        visible.clear();
        for (size_t i : order) {
            const auto &name = rows[i].name;
            if (name.size() < needle.size())
                continue;
            bool match = false;
            if (windows) {
                match = StrStrIW(name.c_str(), needle.c_str()) != nullptr;
            } else if (exact) {
                match = name.find(needle) != Str::npos;
            } else {
                const size_t last = name.size() - needle.size();
                for (size_t j = 0; j <= last; ++j) {
                    if (name[j] != lo[0] && name[j] != hi[0])
                        continue;
                    size_t k = 1;
                    while (k < lo.size() && (name[j + k] == lo[k] || name[j + k] == hi[k]))
                        ++k;
                    if (k == lo.size()) {
                        match = true;
                        break;
                    }
                }
            }
            if (match)
                visible.push_back(i);
        }
    }
};
