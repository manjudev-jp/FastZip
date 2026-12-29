#pragma once

// The modal window may be on a different monitor from its owner.
struct OptionLayout {
    Task &task;
    int scale = 96;
    HFONT editFont = nullptr;
    LabelFont body, heading, buttonFont;
    RECT nameBox{}, pathBox{};
    int footer = 0;

    explicit OptionLayout(Task &t) : task(t) {}
    ~OptionLayout() {
        if (editFont)
            DeleteObject(editFont);
    }
    int px(int n) const { return MulDiv(n, scale, 96); }
    bool scope() const { return !task.format && !task.members.empty(); }
    void layout(HWND h, int dpiValue, const RECT *suggested = nullptr) {
        scale = dpiValue;
        body = labelFont(15, false, scale);
        heading = labelFont(17, true, scale);
        buttonFont = labelFont(15, true, scale);
        HFONT old = editFont;
        editFont = font(15, L"Meiryo UI", scale);
        for (HWND child = GetWindow(h, GW_CHILD); child; child = GetWindow(child, GW_HWNDNEXT))
            SendMessage(child, WM_SETFONT, (WPARAM)editFont, FALSE);
        if (old)
            DeleteObject(old);

        auto place = [&](int id, int x, int y, int w, int height) {
            SetWindowPos(GetDlgItem(h, id), nullptr, px(x), px(y), px(x + w) - px(x), px(y + height) - px(y),
                         SWP_NOZORDER | SWP_NOACTIVATE);
        };
        place(201, 22, 14, 460, 36);
        if (scope()) {
            place(215, 24, 56, 222, 30);
            place(211, 260, 56, 222, 30);
        }
        int y = scope() ? 100 : 64;
        auto fieldBox = [&](int id, int w) {
            place(id - 1, 24, y, 456, 22);
            y += 26;
            RECT box{px(24), px(y), px(24 + w), px(y + 36)};
            place(id, 34, y + 7, w - 20, 22);
            SendDlgItemMessage(h, id, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, 0);
            return box;
        };
        nameBox = fieldBox(203, 456);
        y += 50;
        pathBox = fieldBox(205, 364);
        place(206, 396, y, 84, 36);
        y += 44;
        place(214, 24, y, 456, 28);
        y += 36;
        if (task.format) {
            place(207, 24, y, 220, 22);
            place(209, 260, y, 220, 22);
            for (int id : {208, 210}) {
                SendDlgItemMessage(h, id, CB_SETITEMHEIGHT, -1, px(26));
                place(id, id == 208 ? 24 : 260, y + 26, 220, 150);
            }
            y += 70;
        }
        place(212, 24, y, 222, 28);
        place(213, 260, y, 222, 28);
        y += 46;
        footer = px(y);
        place(IDCANCEL, 246, y + 14, 106, 36);
        place(IDOK, 362, y + 14, 118, 36);

        RECT frame{0, 0, px(504), px(y + 64)}, anchor;
        AdjustWindowRectExForDpi(&frame, GetWindowLong(h, GWL_STYLE), FALSE, GetWindowLong(h, GWL_EXSTYLE), scale);
        int w = frame.right - frame.left, height = frame.bottom - frame.top;
        if (suggested)
            anchor = *suggested;
        else
            GetWindowRect(GetParent(h), &anchor);
        MONITORINFO info{sizeof(info)};
        GetMonitorInfo(MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST), &info);
        auto &work = info.rcWork;
        int left = max(work.left, min(work.right - w, (anchor.left + anchor.right - w) / 2));
        int top = max(work.top, min(work.bottom - height, (anchor.top + anchor.bottom - height) / 2));
        SetWindowPos(h, nullptr, left, top, w, height, SWP_NOZORDER | SWP_NOACTIVATE);
        RedrawWindow(h, nullptr, nullptr, RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
    void paint(HWND h, HDC dc) const {
        RECT area;
        GetClientRect(h, &area);
        fill(dc, area, colors.paper);
        fill(dc, {0, footer, area.right, area.bottom}, colors.stripe);
        fill(dc, {0, footer, area.right, footer + 1}, colors.line);
        for (int id : {203, 205}) {
            RECT r = id == 203 ? nameBox : pathBox;
            rounded(dc, r, colors.field, 7, dark ? RGB(75, 76, 83) : RGB(207, 211, 217), scale);
            if (GetFocus() == GetDlgItem(h, id))
                focusRing(dc, r, scale);
        }
    }
    void draw(DRAWITEMSTRUCT &it) const {
        auto dc = it.hDC;
        RECT r = it.rcItem;
        int id = it.CtlID;
        Str text = textOf(it.hwndItem);
        fill(dc, r, id == IDOK || id == IDCANCEL ? colors.stripe : colors.paper);
        if (id == 201) {
            fileIcon(dc, 0, px(2), px(32), task.files.front(), task.files.size() > 1 ||
                     (task.format && PathIsDirectoryW(task.files.front().c_str())));
            r.left = px(42);
            label(dc, r, text, colors.ink, heading);
        } else if (it.CtlType == ODT_STATIC) {
            label(dc, r, text, colors.ink, buttonFont);
        } else {
            bool primary = id == IDOK, pressed = it.itemState & ODS_SELECTED;
            COLORREF bg = primary ? colors.blue : pressed ? colors.hover : colors.paper;
            if (primary && pressed)
                bg = dark ? RGB(146, 203, 255) : RGB(0, 72, 147);
            rounded(dc, r, bg, 7, primary ? CLR_INVALID : dark ? RGB(86, 88, 94) : RGB(200, 205, 211), scale);
            label(dc, r, text, primary ? colors.paper : colors.ink, buttonFont, DT_CENTER);
            if ((it.itemState & ODS_FOCUS) && !(it.itemState & ODS_NOFOCUSRECT)) {
                InflateRect(&r, -px(3), -px(3));
                DrawFocusRect(dc, &r);
            }
        }
    }
    void choice(HWND h, HDC dc) const {
        RECT r;
        GetClientRect(h, &r);
        fill(dc, r, colors.paper);
        int id = GetDlgCtrlID(h), size = px(16), top = (r.bottom - size) / 2;
        bool checked = SendMessage(h, BM_GETCHECK, 0, 0) == BST_CHECKED;
        RECT mark{px(2), top, px(2) + size, top + size};
        if (id == 211 || id == 215) {
            gp::Graphics g(dc);
            g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
            gp::Pen line(color(checked ? colors.blue : colors.sub), float(px(2)));
            g.DrawEllipse(&line, px(3), top + px(1), px(14), px(14));
            if (checked) {
                gp::SolidBrush b(color(colors.blue));
                g.FillEllipse(&b, px(6), top + px(4), px(8), px(8));
            }
        } else {
            rounded(dc, mark, checked ? colors.blue : colors.paper, 4, checked ? colors.blue : colors.sub, scale);
            if (checked) {
                gp::Graphics g(dc);
                g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
                gp::Pen line(color(colors.paper), float(px(2)));
                gp::Point points[] = {{px(5), top + px(8)}, {px(9), top + px(12)}, {px(15), top + px(4)}};
                g.DrawLines(&line, points, 3);
            }
        }
        RECT text = r;
        text.left = px(26);
        label(dc, text, textOf(h), colors.ink, body);
        if (GetFocus() == h && !(SendMessage(h, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS))
            focusRing(dc, r, scale);
    }
};

// Keep the native radio/checkbox behavior, keyboard navigation and accessible state.
LRESULT CALLBACK drawChoice(HWND h, UINT msg, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR data) {
    if (msg == WM_PAINT || msg == WM_PRINTCLIENT) {
        PAINTSTRUCT ps{};
        HDC dc = msg == WM_PAINT ? BeginPaint(h, &ps) : (HDC)w;
        reinterpret_cast<OptionLayout *>(data)->choice(h, dc);
        if (msg == WM_PAINT)
            EndPaint(h, &ps);
        return 0;
    }
    auto result = DefSubclassProc(h, msg, w, l);
    if (msg == BM_SETCHECK || msg == BM_SETSTATE || msg == WM_SETFOCUS || msg == WM_KILLFOCUS)
        InvalidateRect(h, nullptr, FALSE);
    return result;
}
