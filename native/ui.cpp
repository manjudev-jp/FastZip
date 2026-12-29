#define UNICODE
#define _UNICODE
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <gdiplus.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <uxtheme.h>
#include <dwmapi.h>
#include <array>
#include <mutex>
#include "model.h"
#include "paint.h"
#include "platform.h"
Browser browser;
Lane reading(0), loading(1), working(2);
Task job;
Paths history, locations;
Str notice, description, query, previewKey;
Picture pictureData;
std::mutex lockProgress;
Str operation;
bool keyboard = false, grid = false, pane = true, large = false, syncing = false, hasText = false,
     drag = false, closing = false, basketJob = false;
int zoom = 100, side = 310, width, height, split, top, bottom, hot = -1;
int cols[5];
RECT searchBox;
HIMAGELIST icons[2]{};
std::map<int, int> fades;
std::map<int, ULONGLONG> started;
// affectUI --aui-ease, cubic-bezier(.22,1,.36,1), sampled over 120 ms.
int fade(ULONGLONG elapsed) {
    if (elapsed >= 120)
        return 0;
    double lo = 0, hi = 1;
    for (int i = 0; i < 10; i++) {
        double t = (lo + hi) * .5, u = 1 - t;
        if (.66 * u * u * t + 1.08 * u * t * t + t * t * t < elapsed / 120.)
            lo = t;
        else
            hi = t;
    }
    double u = 1 - hi;
    return int(100 * u * u * u);
}
void layout();
void view(int, bool);
#include "selection.h"
void action(int id);
void preview();
void navigate(Location to, bool remember = true, bool refresh = false);
void selectChanged();
void repaint() {
    InvalidateRect(win, nullptr, FALSE);
}
void pulse() {
    SetTimer(win, 1, 30, nullptr);
}
bool busy() {
    return working.running();
}
extern "C" void progress(void *, Wide name, Bytes bytes, Bytes total, size_t count) {
    std::lock_guard<std::mutex> guard(lockProgress);
    operation = to_wstring(count) + L" 項目   " + sizeText(bytes) + (total ? L" / " + sizeText(total) : L"") +
                L"     " + base(name);
}
void place(int id, int x, int y, int w, int h, bool show = true) {
    HWND ctrl = control(id);
    if (show)
        SetWindowPos(ctrl, nullptr, x, y, max(w, 0), max(h, 0),
                     SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    else
        ShowWindow(ctrl, SW_HIDE);
}
void themeChanged() {
    dark = theme == 2 ||
           (!theme && !setting(L"AppsUseLightTheme", 1,
                               L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"));
    colors = dark ? night : light;
    if (paper)
        DeleteObject(paper);
    if (field)
        DeleteObject(field);
    paper = CreateSolidBrush(colors.paper);
    field = CreateSolidBrush(colors.field);
    tint(win);
    for (auto h : {list, editor, search})
        SetWindowTheme(h, dark ? L"DarkMode_Explorer" : L"Explorer", nullptr);
    ListView_SetBkColor(list, colors.paper);
    ListView_SetTextBkColor(list, colors.paper);
    ListView_SetTextColor(list, colors.ink);
    RedrawWindow(win, nullptr, nullptr, RDW_ERASE | RDW_INVALIDATE | RDW_ALLCHILDREN);
}
void updatePreviewFont() {
    auto previous = previewFont;
    bool prose = ends(previewKey, L".txt") || ends(previewKey, L".md");
    previewFont = prose ? font(15 * zoom / 100) : font(14 * zoom / 100, L"Consolas");
    SendMessage(editor, WM_SETFONT, (WPARAM)previewFont, TRUE);
    if (previous)
        DeleteObject(previous);
}
void fonts() {
    auto previousFont = uiFont;
    uiFont = font(15);
    normal = labelFont(15);
    small = labelFont(14);
    bold = labelFont(15, true);
    title = labelFont(17, true);
    updatePreviewFont();
    for (HWND h = GetWindow(win, GW_CHILD); h; h = GetWindow(h, GW_HWNDNEXT))
        if (h != editor)
            SendMessage(h, WM_SETFONT, (WPARAM)uiFont, TRUE);
    if (previousFont)
        DeleteObject(previousFont);
    for (int i = 0; i < 2; i++) {
        int px = d(i ? 60 : 33);
        auto previous = icons[i];
        icons[i] = ImageList_Create(px, px, ILC_COLOR32, 1, 1);
        ListView_SetImageList(list, icons[i], i ? LVSIL_NORMAL : LVSIL_SMALL);
        if (previous)
            ImageList_Destroy(previous);
    }
    ListView_SetIconSpacing(list, d(116), d(106));
}
void layout() {
    RECT r;
    GetClientRect(win, &r);
    width = r.right;
    height = r.bottom;
    if (!width || !height)
        return;
    bool compact = width < d(950);
    int bar = d(60), x = d(12), b = d(32), y = (bar - b) / 2;
    for (int id : {Back, Forward, Up}) {
        place(id, x, y, d(28), b);
        x += d(28);
    }
    int right = width - d(10);
    auto end = [&](int id, int px, int gap = 4) {
        right -= d(px);
        place(id, right, y, d(px), b);
        right -= d(gap);
    };
    end(More, 32);
    end(Preview, 32, 10);
    int sw = compact ? d(114) : min(d(230), width / 5);
    right -= sw;
    searchBox = {right, y, right + sw, y + b};
    place(Search, right + d(30), y + d(6), sw - d(56), d(22));
    place(Clear, right + sw - d(25), y + d(4), d(22), d(24), !query.empty());
    right -= d(12);
    end(List, 32, 0);
    end(Grid, 32, 12);
    end(Extract, browser.here.archive ? 116 : 76, 6);
    end(Pack, 76);
    end(Add, 32, 8);
    place(Places, x + d(4), d(7), right - x - d(4), bar - d(14));
    bottom = height - d(32);
    bool show = pane || large;
    int panel = std::clamp(d(side), d(246), max(d(246), width - d(440)));
    split = large ? 0 : show ? width - panel : width;
    top = bar + (grid ? 0 : d(33));
    cols[0] = d(12);
    cols[4] = split - d(13);
    cols[3] = cols[4] - d(92);
    cols[2] = cols[3] - (split >= d(610) ? d(124) : 0);
    cols[1] = cols[2] - (!browser.here.archive && split >= d(520) ? d(151) : 0);
    for (int i = 0; i < 4; i++)
        place(Name + i, cols[i], bar, cols[i + 1] - cols[i], d(32), !large && !grid && cols[i + 1] > cols[i]);
    place(Files, d(7), top, split - d(14), bottom - top, !large);
    if (!grid && !large) {
        RECT cr;
        GetClientRect(list, &cr);
        ListView_SetColumnWidth(list, 0, max(1L, cr.right));
    }
    place(Separator, split - d(4), bar, d(9), bottom - bar, pane && !large);
    place(Close, width - d(38), bar + d(9), d(28), d(28), show);
    place(Expand, width - d(68), bar + d(9), d(28), d(28), show);
    place(Text, split + d(17), bar + d(67), width - split - d(34), bottom - bar - d(114), show && hasText);
    int sx = split + (width - split - d(190)) / 2;
    for (int id : {Prev, Less, Reset, Plus, Next}) {
        int bw = d(id == Reset ? 58 : 33);
        place(id, sx, bottom - d(39), bw, d(30), show && (hasText || !pictureData.pixels.empty()));
        sx += bw;
    }
    place(Cancel, width - d(105), bottom + d(1), d(95), d(30), busy());
    EnableWindow(control(Back), !browser.back.empty() || large);
    EnableWindow(control(Forward), !browser.forward.empty());
    EnableWindow(control(Up), browser.here.archive || parent(browser.here.path) != browser.here.path);
    for (int id : {Pack, Extract, Add})
        EnableWindow(control(id), !busy());
    SetWindowText(control(Places), browser.here.full().c_str());
    Wide extract = !browser.here.archive ? L"展開" :
                   browser.selected.empty() ? L"すべて展開" : L"選択を展開";
    if (textOf(control(Extract)) != extract)
        SetWindowText(control(Extract), extract);
    RedrawWindow(win, nullptr, nullptr, RDW_INVALIDATE | RDW_ALLCHILDREN);
}
void button(DRAWITEMSTRUCT &it) {
    HDC dc = it.hDC;
    int id = it.CtlID;
    RECT r = it.rcItem;
    int w = r.right, h = r.bottom;
    auto &c = colors;
    bool checked = (id == List && !grid) || (id == Grid && grid) || (id == Preview && (pane || large));
    bool muted = (it.itemState & ODS_DISABLED) != 0;
    bool head = id >= Name && id <= Size;
    bool command = id == Pack || id == Extract;
    COLORREF commandFill = dark ? RGB(31, 51, 73) : RGB(233, 243, 255);
    COLORREF ink = muted ? (dark ? RGB(112, 115, 122) : RGB(170, 175, 182))
                         : command || checked || (head && browser.column == id - Name) ? c.blue
                         : head ? c.sub : c.ink;
    fill(dc, r, id == Clear ? c.field : c.paper);
    if (id == Separator) {
        fill(dc, {w / 2, 0, w / 2 + 1, h}, c.line);
    } else if (id == Grid || id == List) {
        RECT box = r;
        if (id == Grid)
            box.right += d(8);
        else
            box.left -= d(8);
        rounded(dc, box, c.field);
        InflateRect(&r, -d(2), -d(2));
        if (checked)
            rounded(dc, r, c.paper, 5, c.line);
        else
            ink = c.sub;
    } else if (command && !muted)
        rounded(dc, r, commandFill);
    else if (checked)
        rounded(dc, r, c.field);
    if (id != Separator && !muted && ((it.itemState & ODS_SELECTED) || fades[id])) {
        int v = (it.itemState & ODS_SELECTED) ? 100 : fades[id];
        auto mix = [&](int a, int b) { return (a * (100 - v) + b * v) / 100; };
        auto from = command ? commandFill : c.paper;
        auto to = command ? c.selected : c.hover;
        rounded(dc, r, RGB(mix(GetRValue(from), GetRValue(to)), mix(GetGValue(from), GetGValue(to)),
                           mix(GetBValue(from), GetBValue(to))));
    }
    if (id == Places) {
        label(dc, {d(7), 0, w - d(24), h / 2 + d(2)}, browser.here.title(), ink,
              w < d(180) ? bold : title);
        label(dc, {d(7), h / 2, w - d(10), h - d(2)},
              browser.here.archive ? L"圧縮ファイル"
                                   : L"この PC  /  " + to_wstring(browser.rows.size()) + L" 項目",
              c.sub, small);
        glyph(dc, Places, w - d(20), (h - d(14)) / 2, c.sub, 14);
    } else if (head) {
        RECT box = {d(8), 0, w - d(6), h};
        Str name = textOf(it.hwndItem);
        label(dc, box, name, ink, small, id == Size ? DT_RIGHT : DT_LEFT);
        if (id != Size)
            fill(dc, {w - 1, d(10), w, h - d(10)}, c.line);
        if (browser.column == id - Name) {
            int x = id == Size ? d(13) : id == Date ? d(75) : d(47), y = h / 2;
            gp::Graphics g(dc);
            g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
            gp::Pen p(color(ink), 1.4f * dpi / 96);
            int sign = browser.desc ? -1 : 1;
            g.DrawLine(&p, x - d(4), y + sign * d(2), x, y - sign * d(2));
            g.DrawLine(&p, x, y - sign * d(2), x + d(4), y + sign * d(2));
        }
    } else if (id == Pack || id == Extract) {
        glyph(dc, id, d(10), (h - d(18)) / 2, ink);
        label(dc, {d(34), 0, w, h}, textOf(it.hwndItem), ink, bold);
    } else if (id == Reset || id == Cancel)
        label(dc, r, id == Reset ? to_wstring(zoom) + L"%" : L"キャンセル", ink, small, DT_CENTER);
    else if (id != Separator)
        glyph(dc, id, (w - d(18)) / 2, (h - d(18)) / 2, ink);
    if ((it.itemState & ODS_FOCUS) && !(it.itemState & ODS_NOFOCUSRECT)) {
        InflateRect(&r, -2, -2);
        focusRing(dc, r);
    }
}
void drawRow(NMLVCUSTOMDRAW &draw) {
    int i = int(draw.nmcd.dwItemSpec);
    if (!browser.valid(i))
        return;
    HDC dc = draw.nmcd.hdc;
    RECT r{};
    ListView_GetItemRect(list, i, &r, LVIR_BOUNDS);
    auto &row = browser.at(i);
    auto &c = colors;
    bool selected = ListView_GetItemState(list, i, LVIS_SELECTED) != 0;
    if (grid) {
        r.right = r.left + d(112);
        r.bottom = r.top + d(94);
    }
    fill(dc, r, c.paper);
    InflateRect(&r, -1, -1);
    if (selected || i == hot || (!grid && i % 2))
        rounded(dc, r, selected ? c.selected : i == hot ? c.hover : c.stripe, 5);
    if (GetFocus() == list && ListView_GetItemState(list, i, LVIS_FOCUSED) && keyboard)
        focusRing(dc, r);
    if (grid) {
        fileIcon(dc, (r.left + r.right - d(54)) / 2, r.top + d(5), d(54), row.name, row.folder);
        label(dc, {r.left + d(3), r.top + d(59), r.right - d(3), r.bottom}, row.name, c.ink, small,
              DT_CENTER);
    } else {
        int x = r.left + d(11);
        fileIcon(dc, x, (r.top + r.bottom - d(19)) / 2, d(19), row.name, row.folder);
        label(dc, {x + d(27), r.top, cols[1] - d(15), r.bottom}, row.name, c.ink);
        if (cols[2] > cols[1])
            label(dc, {cols[1], r.top, cols[2] - d(11), r.bottom}, dateText(row.modified), c.sub, small);
        if (cols[3] > cols[2])
            label(dc, {cols[2], r.top, cols[3] - d(10), r.bottom}, row.type(), c.sub, small);
        if (!row.folder)
            label(dc, {cols[3] - d(10), r.top, r.right - d(12), r.bottom}, sizeText(row.size), c.sub, small,
                  DT_RIGHT);
    }
}

int current() {
    int i = ListView_GetNextItem(list, -1, LVNI_FOCUSED | LVNI_SELECTED);
    return i < 0 ? ListView_GetNextItem(list, -1, LVNI_SELECTED) : i;
}
void paint(HDC dc) {
    RECT r;
    GetClientRect(win, &r);
    auto &c = colors;
    fill(dc, r, c.paper);
    rounded(dc, searchBox, c.field, 7, c.line);
    if (GetFocus() == search)
        focusRing(dc, searchBox);
    glyph(dc, Find, searchBox.left + d(8), searchBox.top + d(8), c.sub, 16);
    fill(dc, {0, d(60) - 1, width, d(60)}, c.line);
    fill(dc, {0, top - 1, split, top}, c.line);
    fill(dc, {0, bottom, width, bottom + 1}, c.line);
    if (pane || large) {
        int i = current();
        bool summary = !large && !browser.selected.empty() &&
                       (browser.selected.size() > 1 || !browser.valid(i));
        bool one = browser.valid(i) && !summary;
        Str name = one        ? browser.at(i).name
                   : summary ? to_wstring(browser.selected.size()) + L" 項目を選択"
                              : browser.here.title();
        bool dir = one ? browser.at(i).folder : !browser.here.archive;
        int left = split + d(22), right = width - d(22), center = (split + width) / 2;
        bool content = hasText || !pictureData.pixels.empty();
        label(dc, {left, d(68), width - d(76), d(103)}, content ? name : L"プレビュー", c.ink, bold);
        if (content) {
            label(dc, {left, d(102), right, d(125)},
                  one ? browser.at(i).type() + L"   ·   " + sizeText(browser.at(i).size) : L"", c.sub, small);
            if (!pictureData.pixels.empty())
                pictureData.paint(dc, {left, d(140), right, bottom - d(54)}, zoom);
        } else {
            fileIcon(dc, center - d(39), d(121), d(78), summary ? browser.here.path : name, dir);
            label(dc, {left, d(209), right, d(236)}, name, c.ink, title, DT_CENTER);
            label(dc, {left, d(236), right, d(261)},
                  one        ? browser.at(i).type()
                  : summary ? browser.here.title()
                             : to_wstring(browser.rows.size()) + L" 項目",
                  c.sub, normal, DT_CENTER);
            int y = d(283);
            auto detail = [&](Wide key, Str value) {
                fill(dc, {left, y, right, y + 1}, c.line);
                label(dc, {left, y, left + d(74), y + d(34)}, key, c.sub, small);
                label(dc, {left + d(73), y, right, y + d(34)}, value, c.ink, small, DT_RIGHT);
                y += d(34);
            };
            if (one && !dir)
                detail(L"サイズ", sizeText(browser.at(i).size));
            if (one && browser.at(i).modified)
                detail(L"更新日時", dateText(browser.at(i).modified));
            if (summary) {
                size_t shown = 0;
                for (auto &key : browser.selected) {
                    if (shown == 4 || y + d(68) > bottom)
                        break;
                    detail(to_wstring(++shown).c_str(), base(key));
                }
                if (shown < browser.selected.size())
                    detail(L"その他", to_wstring(browser.selected.size() - shown) + L" 項目");
            } else if (!one) {
                auto folders =
                    std::count_if(browser.rows.begin(), browser.rows.end(), [](auto &r) { return r.folder; });
                detail(L"フォルダー", to_wstring(folders));
                detail(L"ファイル", to_wstring(browser.rows.size() - folders));
            }
            RECT msg = {left, y + d(12), right, bottom - d(12)};
            label(dc, msg, description, c.sub, small, DT_WORDBREAK);
        }
    }
    Str status = notice;
    if (busy()) {
        std::lock_guard<std::mutex> guard(lockProgress);
        status = (job.format ? L"圧縮中    " : L"展開中    ") + operation;
    }
    if (status.empty())
        status = browser.here.inside.empty() ? browser.here.title()
                                             : base(browser.here.path) + L"   /   " + browser.here.inside;
    Str count = to_wstring(browser.visible.size()) + (query.empty() ? L" 項目" : L" 件が一致");
    if (!browser.selected.empty()) {
        count += L"    " + to_wstring(browser.selected.size()) + L" 件選択";
        size_t shown = ListView_GetSelectedCount(list);
        if (browser.here.archive && shown < browser.selected.size())
            count += L"（表示外 " + to_wstring(browser.selected.size() - shown) + L" 件）";
    }
    if (!browser.basket.empty())
        count += L"    圧縮リスト " + to_wstring(browser.basket.size());
    int limit = busy() ? width - d(110) : max(d(160), width - d(32) - labelWidth(dc, count, small));
    fileIcon(dc, d(14), bottom + d(8), d(16), browser.here.path, !browser.here.archive);
    label(dc, {d(38), bottom, limit, height}, status, c.sub, small);
    if (!busy())
        label(dc, {limit, bottom, width - d(16), height}, count, c.sub, small, DT_RIGHT);
}
void clearPreview() {
    loading.cancel();
    pictureData = {};
    description.clear();
    hasText = false;
    previewKey.clear();
    SetWindowText(editor, L"");
    zoom = 100;
}
void preview() {
    int i = current();
    if (!browser.valid(i) || (!pane && !large) || browser.at(i).folder ||
        (!large && browser.selected.size() > 1)) {
        clearPreview();
        layout();
        return;
    }
    auto &row = browser.at(i);
    auto key = browser.path(row);
    if (key == previewKey) {
        layout();
        return;
    }
    clearPreview();
    previewKey = key;
    if (!packed(key) && !ends(key, L".pdf") && !ends(key, L".docx") && !ends(key, L".xlsx") &&
        !ends(key, L".pptx") && !ends(key, L".exe")) {
        auto file = browser.here.archive ? browser.here.path : key;
        Str member = browser.here.archive ? key : L"";
        description = L"読み込み中…";
        loading.start([file, member, image = picture(key)](Result &r) {
            inspect(&r, file.c_str(), member.empty() ? nullptr : member.c_str());
            if (!r.error && image) {
                auto hr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
                if (SUCCEEDED(hr)) {
                    auto decoded = std::make_shared<Picture>();
                    if (decoded->decode(r.bytes))
                        r.image = std::move(decoded);
                    CoUninitialize();
                }
                std::vector<unsigned char>().swap(r.bytes);
            }
        });
        pulse();
    }
    layout();
}
void selectChanged() {
    if (syncing)
        return;
    KillTimer(win, 2);
    SetTimer(win, 2, 65, nullptr);
}
void display(bool clearLocal = false) {
    marquee.finish(false);
    marquee.anchor = -1;
    syncing = true;
    hot = -1;
    if (clearLocal && !browser.here.archive)
        browser.selected.clear();
    if (ListView_GetSelectedCount(list)) {
        ListView_SetItemState(list, -1, 0, LVIS_SELECTED | LVIS_FOCUSED);
    }
    ListView_SetItemCountEx(list, int(browser.visible.size()), LVSICF_NOSCROLL);
    if (!browser.selected.empty())
        for (int i = 0; browser.valid(i); ++i)
            if (browser.selected.count(browser.path(browser.at(i))))
                ListView_SetItemState(list, i, LVIS_SELECTED, LVIS_SELECTED);
    syncing = false;
    if (!browser.visible.empty())
        ListView_EnsureVisible(list, 0, FALSE);
    InvalidateRect(list, nullptr, TRUE);
    selectChanged();
    layout();
}
void resetRows() {
    marquee.finish(false);
    syncing = true;
    ListView_SetItemCount(list, 0);
    browser.visible.clear();
    browser.order.clear();
    browser.rows.clear();
    SetWindowText(search, L"");
    query.clear();
    syncing = false;
    large = false;
    clearPreview();
}
void renderRows() {
    browser.sort();
    browser.filter(query);
    display();
}
void navigate(Location to, bool remember, bool refresh) {
    if (to.path.empty())
        return;
    if (remember && !browser.here.path.empty() && browser.here.full() != to.full()) {
        if (browser.back.size() >= 80)
            browser.back.erase(browser.back.begin());
        browser.back.push_back(browser.here);
        browser.forward.clear();
    }
    bool reuse = !refresh && to.archive && browser.here.archive && browser.here.path == to.path &&
                 !reading.running() && !browser.all.empty();
    resetRows();
    browser.here = to;
    if (reuse) {
        browser.branch();
        notice.clear();
        renderRows();
        return;
    }
    browser.all = Rows{};
    browser.rows = Rows{};
    browser.selected.clear();
    notice = L"読み込み中…";
    layout();
    reading.start([to](Result &r) { scan(&r, to.path.c_str(), to.archive); });
    pulse();
}
void view(int i, bool full) {
    if (!browser.valid(i))
        return;
    auto &row = browser.at(i);
    auto path = browser.path(row);
    if (row.folder) {
        if (browser.here.archive)
            navigate({browser.here.path, path, true});
        else
            navigate({path});
    } else if (!browser.here.archive && packed(path))
        navigate({path, L"", true});
    else {
        large = full;
        preview();
    }
}
void jump(int delta) {
    for (int i = current() + delta; browser.valid(i); i += delta) {
        if (browser.at(i).folder)
            continue;
        ListView_SetItemState(list, -1, 0, LVIS_SELECTED | LVIS_FOCUSED);
        ListView_SetItemState(list, i, LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
        ListView_EnsureVisible(list, i, FALSE);
        preview();
        return;
    }
}
void process(Paths files, bool pack, bool quick = false, Paths members = {}, bool basket = false) {
    if (busy() || files.empty())
        return;
    Task t;
    t.files = std::move(files);
    t.members = std::move(members);
    auto &file = t.files[0];
    bool dir = PathIsDirectoryW(file.c_str());
    if (!pack && (dir || t.files.size() != 1 || !packed(file))) {
        alert(L"展開する ZIP・7z・tar.gz を 1 つ選んでください。");
        return;
    }
    t.format = pack ? (quick ? 1 : std::clamp(setting(L"Format", 1), 1ul, 3ul)) : 0;
    t.level = quick ? 6 : setting(L"Level", 6);
    t.dir = quick ? L"" : saved(pack ? L"PackDir" : L"ExtractDir");
    if (t.dir.empty() || !PathIsDirectoryW(t.dir.c_str()))
        t.dir = parent(file);
    t.name = t.files.size() > 1 ? base(parent(file)) : dir ? base(file) : stem(file);
    if (t.name.empty())
        t.name = L"FastZip";
    t.open = setting(pack ? L"PackOpen" : L"ExtractOpen") != 0;
    t.close = setting(pack ? L"PackClose" : L"ExtractClose") != 0;
    OptionLayout dialog(t);
    if (!quick && DialogBoxParam(instance, MAKEINTRESOURCE(200), win, options, (LPARAM)&dialog) != IDOK)
        return;
    job = std::move(t);
    operation.clear();
    basketJob = basket;
    working.start([](Result &r) { job.run(r); });
    pulse();
    layout();
}
void add(Paths paths) {
    for (auto &s : paths)
        if (std::find(browser.basket.begin(), browser.basket.end(), s) == browser.basket.end())
            browser.basket.push_back(s);
    if (!paths.empty())
        notice = L"圧縮リストに追加しました。＋ から確認できます。";
    repaint();
}
void poll() {
    reading.poll([](Result r) {
        if (notice == L"読み込み中…" || !r.text.empty())
            notice = r.text;
        if (r.error) {
            alert(r.text);
            if (!browser.back.empty())
                action(Back);
            return;
        }
        if (browser.here.archive) {
            browser.all = std::move(r.rows);
            browser.branch();
        } else
            browser.rows = std::move(r.rows);
        renderRows();
    });
    loading.poll([](Result r) {
        description = r.text;
        if (!r.error) {
            if (picture(previewKey)) {
                if (r.image)
                    pictureData = std::move(*r.image);
                else
                    description = L"この画像を表示できません。";
            } else {
                Str s = decodeText(r.bytes);
                if (!s.empty()) {
                    hasText = true;
                    updatePreviewFont();
                    SetWindowText(editor, s.c_str());
                } else
                    description = r.bytes.empty() ? L"空のファイルです。" : L"この形式は情報のみ表示します。";
            }
        }
        layout();
    });
    working.poll([](Result r) {
        if (r.error) {
            notice = r.text;
            if (!closing && r.text.find(L"キャンセル") == Str::npos)
                alert(r.text);
        } else {
            if (job.open)
                reveal(job.format ? parent(r.text) : r.text);
            if (job.close)
                closing = true;
            if (basketJob)
                browser.basket.clear();
            history.insert(history.begin(), r.text);
            if (history.size() > 50)
                history.pop_back();
            if (!closing && !browser.here.archive && browser.here.path == parent(r.text))
                navigate(browser.here, false, true);
            notice = L"完了    " + r.text;
        }
        job = {};
        layout();
        if (closing)
            PostMessage(win, WM_CLOSE, 0, 0);
    });
    if (!reading.running() && !loading.running() && !working.running())
        KillTimer(win, 1);
}

void entry(HMENU m, int id, const Str &label, bool checked = false, bool enabled = true) {
    AppendMenu(m, MF_STRING | (checked ? MF_CHECKED : 0) | (enabled ? 0 : MF_GRAYED), id, label.c_str());
}
HMENU sub(HMENU m, Wide caption) {
    auto h = CreatePopupMenu();
    AppendMenu(m, MF_POPUP, (UINT_PTR)h, caption);
    return h;
}
void popup(int id, POINT pt = {}) {
    HMENU m = CreatePopupMenu();
    auto &b = browser;
    bool local = !b.here.archive;
    bool archive = local && b.selected.size() == 1 && packed(*b.selected.begin()) &&
                   !PathIsDirectoryW(b.selected.begin()->c_str());
    if (id == Files) {
        if (archive)
            entry(m, Open, L"中身を表示");
        if (!local || archive) {
            entry(m, Extract, local ? L"展開先を指定…" : b.selected.empty() ? L"すべて展開…" : L"選択を展開…");
            if (local)
                entry(m, Quick, L"同名フォルダーに展開");
            AppendMenu(m, MF_SEPARATOR, 0, nullptr);
        }
        if (local) {
            entry(m, Pack, L"圧縮…");
            entry(m, AddSelected, L"圧縮リストに追加", false, !b.selected.empty());
            AppendMenu(m, MF_SEPARATOR, 0, nullptr);
        }
        entry(m, Preview, L"プレビュー", pane);
    } else if (id == Places) {
        entry(m, 0, b.here.full(), false, false);
        AppendMenu(m, MF_SEPARATOR, 0, nullptr);
        int n = 0;
        for (Wide s : {L"ダウンロード", L"デスクトップ", L"ドキュメント", L"ピクチャ", L"ホーム"}) {
            entry(m, Place + n, s, locations[n] == b.here.path, !locations[n].empty());
            ++n;
        }
        entry(m, PickLocation, L"別の場所を開く…");
        entry(m, ShowFolder, L"エクスプローラーで表示");
        entry(m, Refresh, L"更新\tF5");
    } else if (id == Add) {
        entry(m, AddSelected, L"選択項目を追加", false, local && !b.selected.empty());
        entry(m, PickFile, L"ファイルを追加…\tCtrl+O");
        entry(m, PickFolder, L"フォルダーを追加…");
        if (!b.basket.empty()) {
            AppendMenu(m, MF_SEPARATOR, 0, nullptr);
            entry(m, CompressAll, L"リストを圧縮…  (" + to_wstring(b.basket.size()) + L")");
            auto s = sub(m, L"リストから外す");
            HMENU page = s;
            for (size_t i = 0; i < b.basket.size(); ++i) {
                if (b.basket.size() > 50 && i % 50 == 0)
                    page = sub(
                        s, (to_wstring(i + 1) + L" – " + to_wstring(min(i + 50, b.basket.size()))).c_str());
                entry(page, Basket + int(i), b.basket[i]);
            }
            entry(m, ClearAll, L"リストを空にする");
        }
    } else {
        auto s = sub(m, L"今回の履歴");
        if (history.empty())
            entry(s, 0, L"履歴はありません", false, false);
        for (size_t i = 0; i < history.size(); i++)
            entry(s, History + int(i), history[i]);
        entry(m, Refresh, L"更新\tF5");
        entry(m, ShowFolder, L"エクスプローラーで表示");
        s = sub(m, L"テーマ");
        entry(s, Mode, L"Windows に合わせる", theme == 0);
        entry(s, Mode + 1, L"ライト", theme == 1);
        entry(s, Mode + 2, L"ダーク", theme == 2);
        s = sub(m, L"Windows 連携");
        Result r;
        int flags = integrate(&r, 0, false);
        entry(s, Menu, L"右クリックメニューに追加", flags & 1);
        entry(s, Candidate, L"既定のアプリの候補に登録", flags & 2);
        entry(s, Defaults, L"既定のアプリを設定…");
    }
    if (id != Files) {
        RECT r;
        GetWindowRect(control(id), &r);
        pt = {r.left, r.bottom};
    }
    int cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, win, nullptr);
    DestroyMenu(m);
    if (cmd)
        action(cmd);
}
void action(int id) {
    auto &b = browser;
    auto loc = b.here;
    if (id >= Basket) {
        if (size_t(id - Basket) < b.basket.size())
            b.basket.erase(b.basket.begin() + id - Basket);
        repaint();
        return;
    }
    if (id >= History) {
        if (size_t(id - History) < history.size()) {
            auto s = history[id - History];
            reveal(PathIsDirectoryW(s.c_str()) ? s : parent(s));
        }
        return;
    }
    if (id >= Mode) {
        theme = id - Mode;
        save(L"Theme", theme);
        themeChanged();
        return;
    }
    if (id >= Place) {
        if (size_t(id - Place) < locations.size())
            navigate({locations[id - Place]});
        return;
    }
    switch (id) {
    case More:
    case Places:
    case Add:
        popup(id);
        break;
    case Menu:
    case Candidate:
    case Defaults: {
        Result r;
        auto flags = integrate(&r, 0, false);
        if (!r.error)
            integrate(&r, id - Menu + 1, !(flags & (id == Menu ? 1 : 2)));
        if (r.error)
            alert(r.text);
        break;
    }
    case Back:
    case Forward: {
        if (large) {
            action(Close);
            break;
        }
        auto &from = id == Back ? b.back : b.forward;
        auto &dest = id == Back ? b.forward : b.back;
        if (!from.empty()) {
            auto to = from.back();
            from.pop_back();
            dest.push_back(loc);
            navigate(to, false);
        }
        break;
    }
    case Up:
        if (!loc.inside.empty()) {
            auto i = loc.inside.rfind(L'/');
            loc.inside = i == Str::npos ? L"" : loc.inside.substr(0, i);
            navigate(loc);
        } else
            navigate({parent(loc.path)});
        break;
    case Refresh:
        navigate(loc, false, true);
        break;
    case Grid:
    case List:
        large = false;
        grid = id == Grid;
        ListView_SetView(list, grid ? LV_VIEW_ICON : LV_VIEW_DETAILS);
        ListView_SetIconSpacing(list, d(116), d(106));
        layout();
        SetFocus(list);
        break;
    case Preview:
        large = false;
        pane = !pane;
        save(L"Pane", pane);
        preview();
        break;
    case Expand:
        large = !large;
        preview();
        break;
    case Close:
        if (large)
            large = false;
        else {
            pane = false;
            save(L"Pane", 0);
        }
        preview();
        SetFocus(list);
        break;
    case Clear:
        SetWindowText(search, L"");
        SetFocus(search);
        break;
    case Prev:
    case Next:
        jump(id == Next ? 1 : -1);
        break;
    case Less:
    case Reset:
    case Plus: {
        zoom = id == Reset ? 100 : std::clamp(zoom + (id == Plus ? 25 : -25), 50, 400);
        if (hasText)
            updatePreviewFont();
        InvalidateRect(control(Reset), nullptr, TRUE);
        repaint();
        break;
    }
    case Name:
    case Date:
    case Type:
    case Size:
        b.desc = b.column == id - Name ? !b.desc : false;
        b.column = id - Name;
        renderRows();
        break;
    case PickLocation: {
        auto paths = pick(win, true, false);
        if (!paths.empty())
            navigate({paths.front()});
        break;
    }
    case PickFile:
    case PickFolder:
        add(pick(win, id == PickFolder, true));
        break;
    case ShowFolder:
        reveal(loc.archive ? parent(loc.path) : loc.path);
        break;
    case Open:
        view(current(), true);
        break;
    case AddSelected:
        if (!loc.archive)
            add(b.selection());
        break;
    case ClearAll:
        b.basket.clear();
        notice.clear();
        repaint();
        break;
    case CompressAll:
        process(b.basket, true, false, {}, true);
        break;
    case Pack:
        if (!loc.archive && !b.selected.empty())
            process(b.selection(), true);
        else if (!b.basket.empty())
            action(CompressAll);
        else
            process(pick(win, false, true), true);
        break;
    case Quick:
    case Extract:
        if (loc.archive)
            process({loc.path}, false, false, b.selection());
        else
            process(b.selected.empty() ? pick(win, false, false, true) : b.selection(), false, id == Quick);
        break;
    case Cancel:
        if (busy())
            interrupt(2, true);
        break;
    }
}
void launch(Paths paths, Str cmd = L"") {
    if (paths.empty())
        return;
    auto &first = paths.front();
    bool single = paths.size() == 1 && packed(first) && !PathIsDirectoryW(first.c_str());
    if (cmd == L"--pack" || cmd == L"--zip")
        process(paths, true, cmd == L"--zip");
    else if (cmd == L"--extract" || cmd == L"--extract-to")
        process(paths, false, cmd == L"--extract");
    else if (single)
        navigate({first, L"", true});
    else if (cmd == L"--folder")
        navigate({first});
    else
        add(paths);
}
void createControls() {
    HWND tips =
        CreateWindowEx(WS_EX_TOPMOST, TOOLTIPS_CLASS, nullptr, WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0,
                       0, 0, win, nullptr, instance, nullptr);
    auto make = [&](int id, Wide cls, Wide label, DWORD style) {
        auto h = CreateWindowEx(0, cls, label, WS_TABSTOP | WS_CHILD | style, 0, 0, 1, 1, win,
                                (HMENU)(INT_PTR)id, instance, nullptr);
        if (*label) {
            TOOLINFO tool{sizeof(tool)};
            tool.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
            tool.hwnd = win;
            tool.uId = (UINT_PTR)h;
            tool.lpszText = const_cast<wchar_t *>(label);
            SendMessage(tips, TTM_ADDTOOL, 0, (LPARAM)&tool);
        }
        return h;
    };
    auto btn = [&](int id, Wide label) { make(id, L"BUTTON", label, BS_OWNERDRAW | BS_NOTIFY); };
    int id = Back;
    for (Wide s : {L"戻る", L"進む", L"上の階層", L"場所を選択", L"圧縮リストに追加", L"圧縮", L"展開",
                   L"アイコン表示", L"一覧表示"})
        btn(id++, s);
    search = make(Search, L"EDIT", L"", ES_AUTOHSCROLL);
    SendMessage(search, EM_SETLIMITTEXT, 4096, 0);
    btn(Clear, L"検索を解除");
    btn(Preview, L"プレビュー");
    btn(More, L"その他");
    id = Name;
    for (Wide s : {L"名前", L"更新日時", L"種類", L"サイズ"})
        btn(id++, s);
    list = make(Files, WC_LISTVIEW, L"",
                LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SHOWSELALWAYS | LVS_OWNERDATA | LVS_SHAREIMAGELISTS |
                    LVS_AUTOARRANGE);
    ListView_SetExtendedListViewStyle(list, LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT);
    LVCOLUMN column{};
    column.mask = LVCF_WIDTH;
    column.cx = d(400);
    ListView_InsertColumn(list, 0, &column);
    btn(Separator, L"プレビューの幅を変更");
    editor = make(Text, L"EDIT", L"", ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL);
    id = Prev;
    for (Wide s :
         {L"前へ", L"次へ", L"縮小", L"倍率をリセット", L"拡大", L"大きく表示", L"閉じる", L"キャンセル"})
        btn(id++, s);
    fonts();
    themeChanged();
    DragAcceptFiles(win, TRUE);
}

LRESULT CALLBACK track(HWND h, UINT msg, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR) {
    int id = GetDlgCtrlID(h);
    if (h == search && (msg == WM_PAINT || msg == WM_PRINTCLIENT) && GetWindowTextLength(h) == 0 &&
        GetFocus() != h) {
        auto result = DefSubclassProc(h, msg, w, l);
        HDC dc = msg == WM_PAINT ? GetDC(h) : (HDC)w;
        RECT r;
        GetClientRect(h, &r);
        label(dc, r, width < d(950) ? L"検索" : L"検索  (Ctrl+F)", colors.sub, normal);
        if (msg == WM_PAINT)
            ReleaseDC(h, dc);
        return result;
    }
    if (h == list && marquee.handle(msg, w, l))
        return 0;
    if (h == list && msg == WM_PAINT && marquee.moved) {
        auto result = DefSubclassProc(h, msg, w, l);
        marquee.outline();
        return result;
    }
    if (id == Separator) {
        if (msg == WM_SETCURSOR) {
            SetCursor(LoadCursor(nullptr, IDC_SIZEWE));
            return TRUE;
        }
        if (msg == WM_LBUTTONDBLCLK) {
            side = 310;
            save(L"Side", side);
            layout();
            return 0;
        }
        if (msg == WM_LBUTTONDOWN) {
            SetFocus(h);
            SetCapture(h);
            drag = true;
            return 0;
        }
        if (msg == WM_MOUSEMOVE && drag) {
            POINT p;
            GetCursorPos(&p);
            ScreenToClient(win, &p);
            side = std::clamp(MulDiv(width - p.x, 96, dpi), 246, max(246, MulDiv(width, 96, dpi) - 440));
            layout();
            return 0;
        }
        if (msg == WM_LBUTTONUP && drag) {
            ReleaseCapture();
            save(L"Side", side);
            return 0;
        }
        if (msg == WM_CAPTURECHANGED)
            drag = false;
    }
    if (msg == WM_MOUSEMOVE) {
        TRACKMOUSEEVENT ev{sizeof(ev), TME_LEAVE, h, 0};
        TrackMouseEvent(&ev);
        if (h == list) {
            LVHITTESTINFO info{};
            info.pt = {GET_X_LPARAM(l), GET_Y_LPARAM(l)};
            int next = ListView_HitTest(list, &info);
            if (next != hot) {
                if (hot >= 0)
                    ListView_RedrawItems(list, hot, hot);
                hot = next;
                if (hot >= 0)
                    ListView_RedrawItems(list, hot, hot);
            }
        } else if (fades[id] != 100) {
            fades[id] = 100;
            InvalidateRect(h, nullptr, FALSE);
        }
    }
    if (msg == WM_MOUSELEAVE) {
        if (h == list) {
            if (hot >= 0)
                ListView_RedrawItems(list, hot, hot);
            hot = -1;
        } else {
            BOOL motion = TRUE;
            SystemParametersInfo(SPI_GETCLIENTAREAANIMATION, 0, &motion, 0);
            started[id] = GetTickCount64();
            fades[id] = motion ? 99 : 0;
            InvalidateRect(h, nullptr, FALSE);
            if (motion)
                SetTimer(win, 3, 16, nullptr);
        }
    }
    if (h == list && msg == WM_PAINT && browser.visible.empty()) {
        auto result = DefSubclassProc(h, msg, w, l);
        HDC dc = GetDC(h);
        RECT r;
        GetClientRect(h, &r);
        label(dc, r,
              reading.running() ? L"読み込み中…"
              : query.empty()   ? L"このフォルダーは空です"
                                : L"一致する項目がありません",
              colors.sub, normal, DT_CENTER);
        ReleaseDC(h, dc);
        return result;
    }
    return DefSubclassProc(h, msg, w, l);
}
LRESULT notify(NMHDR *hdr) {
    if (hdr->hwndFrom != list)
        return 0;
    auto &b = browser;
    switch (hdr->code) {
    case NM_CUSTOMDRAW: {
        auto &draw = *(NMLVCUSTOMDRAW *)hdr;
        if (draw.nmcd.dwDrawStage == CDDS_PREPAINT)
            return CDRF_NOTIFYITEMDRAW;
        if (draw.nmcd.dwDrawStage == CDDS_ITEMPREPAINT) {
            drawRow(draw);
            return CDRF_SKIPDEFAULT;
        }
        break;
    }
    case LVN_GETDISPINFO: {
        auto &it = ((NMLVDISPINFO *)hdr)->item;
        if ((it.mask & LVIF_TEXT) && b.valid(it.iItem))
            lstrcpynW(it.pszText, b.at(it.iItem).name.c_str(), it.cchTextMax);
        break;
    }
    case LVN_ITEMCHANGED:
    case LVN_ODSTATECHANGED: {
        if (syncing)
            break;
        int first, last;
        UINT now, before;
        if (hdr->code == LVN_ITEMCHANGED) {
            auto &v = *(NMLISTVIEW *)hdr;
            first = last = v.iItem;
            now = v.uNewState;
            before = v.uOldState;
        } else {
            auto &v = *(NMLVODSTATECHANGE *)hdr;
            first = v.iFrom;
            last = v.iTo;
            now = v.uNewState;
            before = v.uOldState;
        }
        if ((now ^ before) & LVIS_SELECTED) {
            if (first < 0) {
                first = 0;
                last = int(b.visible.size()) - 1;
            }
            for (int i = first; i <= last && b.valid(i); i++) {
                auto key = b.path(b.at(i));
                if (now & LVIS_SELECTED)
                    b.selected.insert(key);
                else
                    b.selected.erase(key);
            }
            selectChanged();
        }
        break;
    }
    case NM_CLICK:
    case NM_DBLCLK: {
        auto &click = *(NMITEMACTIVATE *)hdr;
        int i = click.iItem;
        if (!b.valid(i) || click.uKeyFlags)
            break;
        auto &row = b.at(i);
        bool archive = !row.folder && !b.here.archive && packed(row.name);
        if ((hdr->code == NM_DBLCLK && !archive) ||
            (hdr->code == NM_CLICK && archive && (grid || click.ptAction.x < cols[1] - d(10))))
            PostMessage(win, WM_COMMAND, Open, 0);
        break;
    }
    }
    return 0;
}
bool keys(MSG &m) {
    if (m.message != WM_KEYDOWN && m.message != WM_SYSKEYDOWN)
        return false;
    HWND f = GetFocus();
    auto k = m.wParam;
    bool ctrl = GetKeyState(VK_CONTROL) < 0;
    if (k == VK_TAB) {
        auto next = GetNextDlgTabItem(win, f, GetKeyState(VK_SHIFT) < 0);
        if (next)
            SetFocus(next);
    } else if (ctrl && k == 'F') {
        SetFocus(search);
        SendMessage(search, EM_SETSEL, 0, -1);
    } else if (ctrl && k == 'O')
        action(PickFile);
    else if (ctrl && k == VK_RETURN)
        action(browser.here.archive ? Extract : Pack);
    else if (k == VK_F5)
        action(Refresh);
    else if (k == VK_ESCAPE) {
        if (marquee.down)
            marquee.finish(true);
        else if (large)
            action(Close);
        else if (!query.empty() || f == search) {
            SetWindowText(search, L"");
            SetFocus(list);
        } else if (busy())
            action(Cancel);
        else {
            browser.selected.clear();
            ListView_SetItemState(list, -1, 0, LVIS_SELECTED);
            selectChanged();
        }
    } else if ((k == VK_DOWN || k == VK_RETURN) && f == search) {
        SetFocus(list);
        if (browser.valid(0)) {
            ListView_SetItemState(list, 0, LVIS_FOCUSED, LVIS_FOCUSED);
            ListView_EnsureVisible(list, 0, FALSE);
        }
    } else if (f == search)
        return false;
    else if (k == VK_BACK)
        action(Up);
    else if (k == VK_RETURN && f == list)
        action(Open);
    else if (k == VK_RETURN && f != editor)
        SendMessage(f, BM_CLICK, 0, 0);
    else if (k == 'A' && ctrl && f == list) {
        ListView_SetItemState(list, -1, LVIS_SELECTED, LVIS_SELECTED);
    } else if ((k == VK_LEFT || k == VK_RIGHT) && f == control(Separator)) {
        side = std::clamp(side + (k == VK_LEFT ? 20 : -20), 246, 1400);
        save(L"Side", side);
        layout();
    } else if (large && (k == VK_LEFT || k == VK_RIGHT))
        jump(k == VK_LEFT ? -1 : 1);
    else if (m.message == WM_SYSKEYDOWN && (k == VK_LEFT || k == VK_RIGHT))
        action(k == VK_LEFT ? Back : Forward);
    else
        return false;
    return true;
}
LRESULT CALLBACK windowProc(HWND h, UINT msg, WPARAM w, LPARAM l) {
    switch (msg) {
    case WM_CREATE:
        win = h;
        dpi = GetDpiForWindow(h);
        createControls();
        for (HWND child = GetWindow(win, GW_CHILD); child; child = GetWindow(child, GW_HWNDNEXT))
            SetWindowSubclass(child, track, 1, 0);
        return 0;
    case WM_GETMINMAXINFO: {
        MONITORINFO monitor{sizeof(monitor)};
        GetMonitorInfo(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &monitor);
        auto &area = monitor.rcWork;
        ((MINMAXINFO *)l)->ptMinTrackSize = {min(LONG(d(800)), area.right - area.left),
                                             min(LONG(d(540)), area.bottom - area.top)};
        return 0;
    }
    case WM_SIZE:
        if (w != SIZE_MINIMIZED && list)
            layout();
        return 0;
    case WM_DPICHANGED: {
        dpi = HIWORD(w);
        fonts();
        auto &r = *(RECT *)l;
        MONITORINFO monitor{sizeof(monitor)};
        GetMonitorInfo(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &monitor);
        auto &area = monitor.rcWork;
        SetWindowPos(h, nullptr, r.left, r.top, min(r.right - r.left, area.right - area.left),
                     min(r.bottom - r.top, area.bottom - area.top), SWP_NOZORDER);
        layout();
        return 0;
    }
    case WM_SETTINGCHANGE:
        if (list && !theme)
            themeChanged();
        return 0;
    case WM_ERASEBKGND:
        return 1;
    case WM_LBUTTONDOWN:
        if (PtInRect(&searchBox, {GET_X_LPARAM(l), GET_Y_LPARAM(l)}))
            SetFocus(search);
        break;
    case WM_PAINT: {
        PAINTSTRUCT ps;
        auto dc = BeginPaint(h, &ps);
        paint(dc);
        EndPaint(h, &ps);
        return 0;
    }
    case WM_PRINTCLIENT:
        paint((HDC)w);
        return 0;
    case WM_DRAWITEM:
        button(*(DRAWITEMSTRUCT *)l);
        return TRUE;
    case WM_CTLCOLOREDIT:
    case WM_CTLCOLORSTATIC: {
        bool find = (HWND)l == search;
        SetTextColor((HDC)w, colors.ink);
        SetBkColor((HDC)w, find ? colors.field : colors.paper);
        return (LRESULT)(find ? field : paper);
    }
    case WM_COMMAND:
        if (LOWORD(w) == Search) {
            if (HIWORD(w) == EN_CHANGE && !syncing) {
                query = textOf(search);
                browser.filter(query);
                display(true);
            } else {
                InvalidateRect(search, nullptr, TRUE);
                repaint();
            }
        } else if (HIWORD(w) == BN_CLICKED)
            action(LOWORD(w));
        return 0;
    case WM_NOTIFY:
        return notify((NMHDR *)l);
    case WM_CONTEXTMENU:
        if ((HWND)w == list) {
            POINT p{GET_X_LPARAM(l), GET_Y_LPARAM(l)};
            if (p.x == -1)
                GetCursorPos(&p);
            popup(Files, p);
            return 0;
        }
        break;
    case WM_DROPFILES: {
        HDROP drop = (HDROP)w;
        Paths paths;
        UINT count = DragQueryFile(drop, 0xffffffff, nullptr, 0);
        for (UINT i = 0; i < count; i++) {
            UINT n = DragQueryFile(drop, i, nullptr, 0);
            Str file(n + 1, 0);
            DragQueryFile(drop, i, file.data(), n + 1);
            file.resize(n);
            paths.push_back(file);
        }
        DragFinish(drop);
        launch(paths);
        return 0;
    }
    case WM_TIMER:
        if (w == 1) {
            poll();
            if (busy()) {
                RECT r = {0, bottom, width, height};
                InvalidateRect(win, &r, FALSE);
            }
        }
        if (w == 2 && !marquee.down) {
            KillTimer(win, 2);
            preview();
        }
        if (w == 3) {
            bool any = false;
            for (auto &[id, v] : fades)
                if (v > 0 && v < 100) {
                    v = fade(GetTickCount64() - started[id]);
                    InvalidateRect(control(id), nullptr, FALSE);
                    any |= v > 0;
                }
            if (!any)
                KillTimer(win, 3);
        }
        return 0;
    case WM_CLOSE:
        if (busy()) {
            if (!closing && MessageBox(h, L"処理を中止して終了しますか？", L"FastZip",
                                       MB_YESNO | MB_ICONQUESTION) == IDYES) {
                closing = true;
                action(Cancel);
                if (!busy())
                    DestroyWindow(h);
            }
            return 0;
        }
        reading.cancel();
        loading.cancel();
        DestroyWindow(h);
        return 0;
    case WM_DESTROY:
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProc(h, msg, w, l);
}
extern "C" void desktop() {
    instance = GetModuleHandle(nullptr);
    OleInitialize(nullptr);
    INITCOMMONCONTROLSEX init{sizeof(init), ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES};
    InitCommonControlsEx(&init);
    gp::GdiplusStartupInput input;
    ULONG_PTR token;
    gp::GdiplusStartup(&token, &input, nullptr);
    WNDCLASS wc{};
    wc.hInstance = instance;
    wc.lpfnWndProc = windowProc;
    wc.lpszClassName = L"FastZipDesktop";
    wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
    wc.hIcon = LoadIcon(instance, MAKEINTRESOURCE(1));
    RegisterClass(&wc);
    locations = {known(FOLDERID_Downloads), known(FOLDERID_Desktop), known(FOLDERID_Documents),
                 known(FOLDERID_Pictures), known(FOLDERID_Profile)};
    theme = setting(L"Theme");
    pane = setting(L"Pane", 1) != 0;
    side = std::clamp(setting(L"Side", 310), 246ul, 1400ul);
    dpi = GetDpiForSystem();
    RECT area;
    SystemParametersInfo(SPI_GETWORKAREA, 0, &area, 0);
    int w = min(d(1100), int(area.right - area.left)), h = min(d(730), int(area.bottom - area.top));
    HWND root = CreateWindow(wc.lpszClassName, L"FastZip", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                             (area.left + area.right - w) / 2, (area.top + area.bottom - h) / 2, w, h,
                             nullptr, nullptr, instance, nullptr);
    if (!root) {
        alert(L"ウィンドウを作成できませんでした。");
        return;
    }
    int argc;
    auto argv = CommandLineToArgvW(GetCommandLine(), &argc);
    Paths paths;
    Str cmd;
    for (int i = 1; i < argc; ++i) {
        if (i == 1 && wcsncmp(argv[i], L"--", 2) == 0) {
            cmd = argv[i];
            continue;
        }
        std::error_code ec;
        auto path = fs::absolute(argv[i], ec);
        if (!ec)
            paths.push_back(path.wstring());
    }
    LocalFree(argv);
    bool browse =
        paths.size() == 1 && (cmd == L"--folder" || ((cmd == L"--open" || cmd.empty()) && packed(paths[0]) &&
                                                     !PathIsDirectoryW(paths[0].c_str())));
    if (browse)
        launch(paths, cmd);
    else
        navigate({PathIsDirectoryW(locations[0].c_str()) ? locations[0] : locations.back()});
    ShowWindow(root, SW_SHOWNORMAL);
    ShowWindow(root, SW_SHOWNA);
    UpdateWindow(root);
    SetFocus(list);
    if (!browse)
        launch(paths, cmd);
    MSG m;
    while (GetMessage(&m, nullptr, 0, 0) > 0) {
        if (m.message == WM_KEYDOWN) {
            keyboard = true;
            SendMessage(root, WM_CHANGEUISTATE, MAKEWPARAM(UIS_CLEAR, UISF_HIDEFOCUS), 0);
        } else if (m.message == WM_LBUTTONDOWN) {
            keyboard = false;
            SendMessage(root, WM_CHANGEUISTATE, MAKEWPARAM(UIS_SET, UISF_HIDEFOCUS), 0);
        }
        if (keys(m))
            continue;
        TranslateMessage(&m);
        DispatchMessage(&m);
    }
    for (auto icon : icons)
        ImageList_Destroy(icon);
    for (auto f : {uiFont, previewFont})
        DeleteObject(f);
    for (auto f : {&normal, &small, &bold, &title})
        f->reset();
    DeleteObject(field);
    DeleteObject(paper);
    gp::GdiplusShutdown(token);
    OleUninitialize();
}
