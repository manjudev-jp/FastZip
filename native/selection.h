#pragma once
// Capture before the list starts its built-in file drag. Hit testing follows
// actual item bounds in both views. Escape restores the selection on mouse down.
struct Marquee {
    bool down = false, moved = false, additive = false, shift = false;
    POINT start{};
    RECT box{};
    int anchor = -1;
    std::set<int> previous, active;
    static void mark(int i, bool yes) {
        if (browser.valid(i)) {
            ListView_SetItemState(list, i, yes ? LVIS_SELECTED : 0, LVIS_SELECTED);
        }
    }
    void apply(const std::set<int> &target) {
        for (int i : active)
            if (!target.count(i))
                mark(i, false);
        for (int i : target)
            if (!active.count(i))
                mark(i, true);
        active = target;
    }
    void finish(bool restore) {
        if (!down)
            return;
        if (restore)
            apply(previous);
        down = false;
        moved = false;
        previous.clear();
        active.clear();
        if (GetCapture() == list)
            ReleaseCapture();
        InvalidateRect(list, nullptr, FALSE);
    }
    bool handle(UINT msg, WPARAM w, LPARAM l) {
        POINT pt{GET_X_LPARAM(l), GET_Y_LPARAM(l)};
        if (msg == WM_CAPTURECHANGED) {
            finish(true);
            return false;
        }
        if (msg == WM_LBUTTONDBLCLK) {
            LVHITTESTINFO info{};
            info.pt = pt;
            int i = ListView_HitTest(list, &info);
            if (browser.valid(i))
                view(i, true);
            return true;
        }
        if (msg == WM_LBUTTONDOWN) {
            SetFocus(list);
            SetCapture(list);
            down = true;
            start = pt;
            additive = (w & MK_CONTROL) != 0;
            shift = (w & MK_SHIFT) != 0;
            for (int i = -1; (i = ListView_GetNextItem(list, i, LVNI_SELECTED)) >= 0;)
                previous.insert(i);
            active = previous;
            return true;
        }
        if (!down)
            return false;
        if (msg == WM_MOUSEMOVE && (w & MK_LBUTTON)) {
            if (!moved && abs(start.x - pt.x) < d(4) && abs(start.y - pt.y) < d(4))
                return true;
            moved = true;
            RECT area;
            GetClientRect(list, &area);
            if (!grid && (pt.y < 0 || pt.y >= area.bottom)) {
                int before = ListView_GetTopIndex(list);
                ListView_Scroll(list, 0, pt.y < 0 ? -d(31) : d(31));
                RECT cell{};
                ListView_GetItemRect(list, 0, &cell, LVIR_BOUNDS);
                start.y -= (ListView_GetTopIndex(list) - before) * (cell.bottom - cell.top);
            }
            box = {min(start.x, pt.x), min(start.y, pt.y), max(start.x, pt.x) + 1, max(start.y, pt.y) + 1};
            std::set<int> target;
            if (additive)
                target = previous;
            int first = 0, end = int(browser.visible.size());
            if (!grid && end) {
                RECT cell;
                ListView_GetItemRect(list, 0, &cell, LVIR_BOUNDS);
                int step = max(1L, cell.bottom - cell.top);
                first = max(0, int((box.top - cell.top) / step));
                end = min(end, int((box.bottom - cell.top) / step) + 1);
            }
            for (int i = first; i < end; ++i) {
                RECT cell, overlap;
                ListView_GetItemRect(list, i, &cell, LVIR_BOUNDS);
                if (IntersectRect(&overlap, &box, &cell))
                    target.insert(i);
            }
            apply(target);
            InvalidateRect(list, nullptr, FALSE);
            return true;
        }
        if (msg == WM_LBUTTONUP) {
            LVHITTESTINFO hit{};
            hit.pt = start;
            int i = ListView_HitTest(list, &hit);
            bool open = false;
            if (!moved) {
                std::set<int> target;
                if (additive)
                    target = previous;
                if (browser.valid(i)) {
                    if (shift && browser.valid(anchor)) {
                        for (int j = min(i, anchor); j <= max(i, anchor); j++)
                            target.insert(j);
                    } else {
                        anchor = i;
                        if (!target.erase(i))
                            target.insert(i);
                    }
                    ListView_SetItemState(list, i, LVIS_FOCUSED, LVIS_FOCUSED);
                    ListView_SetSelectionMark(list, i);
                    auto &r = browser.at(i);
                    open = !additive && !shift && !r.folder && !browser.here.archive && packed(r.name) &&
                           (grid || start.x < cols[1] - d(10));
                }
                apply(target);
            }
            finish(false);
            if (open)
                view(i, true);
            return true;
        }
        return false;
    }
    void outline() {
        HDC dc = GetDC(list);
        {
            gp::Graphics g(dc);
            gp::SolidBrush b(gp::Color(33, 1, 144, 254));
            gp::Pen p(gp::Color(1, 144, 254));
            gp::Rect r(box.left, box.top, box.right - box.left, box.bottom - box.top);
            g.FillRectangle(&b, r);
            g.DrawRectangle(&p, r);
        }
        ReleaseDC(list, dc);
    }
} marquee;
