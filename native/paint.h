#pragma once
#undef small
namespace gp = Gdiplus;
int dpi = 96;
int d(int x) {
    return MulDiv(x, dpi, 96);
}
struct Palette {
    COLORREF paper, ink, sub, line, field, stripe, hover, selected, blue;
};
constexpr auto light = Palette{RGB(255, 255, 255), RGB(24, 24, 26),    RGB(76, 84, 96),
                               RGB(235, 235, 235), RGB(243, 243, 244), RGB(248, 248, 248),
                               RGB(238, 238, 240), RGB(210, 231, 255), RGB(0, 94, 181)};
constexpr auto night =
    Palette{RGB(28, 28, 30), RGB(240, 240, 242), RGB(194, 194, 201), RGB(43, 43, 46),   RGB(44, 44, 47),
            RGB(35, 35, 38), RGB(52, 52, 57),    RGB(29, 71, 118),   RGB(110, 184, 255)};
Palette colors = light;
HFONT uiFont, previewFont;
#include "text.h"
using LabelFont = std::unique_ptr<LabelStyle>;
LabelFont normal, small, bold, title;
HBRUSH paper, field;
LabelFont labelFont(int px, bool strong = false, int scale = dpi) {
    return std::make_unique<LabelStyle>(px * scale / 96.f, strong);
}
HFONT font(int px, Wide face = uiFace(), int scale = dpi) {
    bool noto = wcscmp(face, L"Noto Sans JP") == 0;
    return CreateFontW(-MulDiv(px, scale, 96), 0, 0, 0, noto ? FW_MEDIUM : FW_NORMAL, 0, 0, 0,
                       DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                       noto ? ANTIALIASED_QUALITY : CLEARTYPE_QUALITY, DEFAULT_PITCH, face);
}
void fill(HDC dc, RECT r, COLORREF c) {
    SetDCBrushColor(dc, c);
    FillRect(dc, &r, (HBRUSH)GetStockObject(DC_BRUSH));
}
gp::Color color(COLORREF c) {
    return gp::Color(GetRValue(c), GetGValue(c), GetBValue(c));
}
void label(HDC dc, RECT r, const Str &t, COLORREF c, const LabelFont &f = normal, int align = DT_LEFT) {
    if (t.empty() || r.right <= r.left || r.bottom <= r.top)
        return;
    if (!RectVisible(dc, &r))
        return;
    auto layout = f->layout(t, float(r.right - r.left), float(r.bottom - r.top), align);
    if (layout && textRenderer->draw(dc, r, c, layout.Get()))
        return;
    gp::Graphics g(dc);
    // Grid fitting can select bitmap glyphs for small Japanese text.
    g.SetTextRenderingHint(gp::TextRenderingHintAntiAlias);
    // Strengthen thin strokes without changing glyph widths or the heading weight.
    if (f->fallback.GetStyle() == gp::FontStyleRegular)
        g.SetTextContrast(0);
    gp::StringFormat format(gp::StringFormat::GenericTypographic());
    format.SetFormatFlags(align == DT_WORDBREAK ? 0 : gp::StringFormatFlagsNoWrap);
    format.SetTrimming(gp::StringTrimmingEllipsisCharacter);
    format.SetLineAlignment(align == DT_WORDBREAK ? gp::StringAlignmentNear : gp::StringAlignmentCenter);
    format.SetAlignment(align == DT_RIGHT ? gp::StringAlignmentFar :
                        align == DT_CENTER ? gp::StringAlignmentCenter : gp::StringAlignmentNear);
    gp::SolidBrush brush(color(c));
    gp::RectF box(float(r.left), float(r.top), float(r.right - r.left), float(r.bottom - r.top));
    g.DrawString(t.c_str(), int(t.size()), &f->fallback, box, &format, &brush);
}
int labelWidth(HDC dc, const Str &t, const LabelFont &f) {
    auto layout = f->layout(t, 65536.f, 1024.f);
    DWRITE_TEXT_METRICS metrics{};
    if (layout && SUCCEEDED(layout->GetMetrics(&metrics)))
        return int(metrics.width + 1);
    gp::Graphics g(dc);
    g.SetTextRenderingHint(gp::TextRenderingHintAntiAlias);
    gp::RectF bounds;
    g.MeasureString(t.c_str(), int(t.size()), &f->fallback, gp::PointF(0.f, 0.f),
                    gp::StringFormat::GenericTypographic(), &bounds);
    return int(bounds.Width + 1);
}
void roundPath(gp::GraphicsPath &p, float x, float y, float w, float h, float radius) {
    float z = radius * 2;
    p.AddArc(x, y, z, z, 180, 90);
    p.AddArc(x + w - z, y, z, z, 270, 90);
    p.AddArc(x + w - z, y + h - z, z, z, 0, 90);
    p.AddArc(x, y + h - z, z, z, 90, 90);
    p.CloseFigure();
}
void rounded(HDC dc, RECT r, COLORREF c, int radius = 7, COLORREF edge = CLR_INVALID, int scale = dpi) {
    if (r.right <= r.left || r.bottom <= r.top)
        return;
    gp::Graphics g(dc);
    g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
    gp::GraphicsPath p;
    roundPath(p, r.left + .5f, r.top + .5f, float(r.right - r.left - 1), float(r.bottom - r.top - 1),
              float(MulDiv(radius, scale, 96)));
    gp::SolidBrush b(color(c));
    g.FillPath(&b, &p);
    if (edge != CLR_INVALID) {
        gp::Pen pen(color(edge));
        g.DrawPath(&pen, &p);
    }
}
void focusRing(HDC dc, RECT r, int scale = dpi) {
    gp::Graphics g(dc);
    g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
    gp::GraphicsPath path;
    roundPath(path, r.left + 1.f, r.top + 1.f, float(r.right - r.left - 2), float(r.bottom - r.top - 2),
              float(MulDiv(5, scale, 96)));
    gp::Pen p(color(colors.blue), float(MulDiv(2, scale, 96)));
    g.DrawPath(&p, &path);
}
void fileIcon(HDC dc, int x, int y, int px, const Str &name, bool folder) {
    gp::Graphics g(dc);
    g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
    g.TranslateTransform(float(x), float(y));
    g.ScaleTransform(px / 64.f, px / 64.f);
    if (folder) {
        gp::SolidBrush back(gp::Color(55, 156, 240)), lip(gp::Color(163, 219, 255));
        gp::GraphicsPath p;
        p.AddArc(1, 6, 10, 10, 180, 90);
        p.AddLine(6, 6, 21, 6);
        p.AddBezier(21, 6, 25, 6, 26, 12, 30, 12);
        p.AddLine(30, 12, 58, 12);
        p.AddArc(53, 12, 10, 10, 270, 90);
        p.AddLine(63, 17, 63, 43);
        p.AddLine(63, 43, 1, 43);
        p.CloseFigure();
        g.FillPath(&back, &p);
        gp::GraphicsPath rim;
        roundPath(rim, 1, 16, 62, 37, 4);
        g.FillPath(&lip, &rim);
        gp::LinearGradientBrush face(gp::Point(0, 18), gp::Point(0, 59), gp::Color(130, 206, 255),
                                     gp::Color(81, 180, 244));
        gp::GraphicsPath front;
        roundPath(front, 1, 18, 62, 40, 4);
        g.FillPath(&face, &front);
        return;
    }
    auto c = packed(name)                                  ? RGB(35, 135, 238)
             : picture(name)                               ? RGB(141, 97, 224)
             : ends(name, L".pdf")                         ? RGB(219, 83, 72)
             : ends(name, L".xlsx") || ends(name, L".csv") ? RGB(25, 155, 111)
                                                           : RGB(115, 137, 161);
    gp::SolidBrush b(color(c)), fold(gp::Color(128, 255, 255, 255)), white(gp::Color(255, 255, 255));
    gp::GraphicsPath path;
    path.AddArc(9, 3, 10, 10, 180, 90);
    path.AddLine(14, 3, 38, 3);
    path.AddLine(38, 3, 55, 20);
    path.AddArc(45, 51, 10, 10, 0, 90);
    path.AddArc(9, 51, 10, 10, 90, 90);
    path.CloseFigure();
    g.FillPath(&b, &path);
    gp::Point points[] = {{38, 3}, {38, 20}, {55, 20}};
    g.FillPolygon(&fold, points, 3);
    if (packed(name)) {
        for (int i = 0; i < 6; i++)
            g.FillRectangle(&white, 21 + (i % 2) * 6, 4 + i * 6, 6, 6);
        g.FillRectangle(&white, 20, 40, 14, 12);
        g.FillRectangle(&b, 24, 46, 6, 4);
    } else if (picture(name)) {
        gp::Point pts[] = {{15, 49}, {27, 31}, {34, 40}, {39, 34}, {49, 49}};
        g.FillPolygon(&white, pts, 5);
        g.FillEllipse(&white, 19, 19, 8, 8);
    } else {
        for (int i = 0; i < 3; i++)
            g.FillRectangle(&white, 18, 26 + i * 9, i == 2 ? 19 : 28, 4);
    }
}
enum Id {
    Back = 10,
    Forward,
    Up,
    Places,
    Add,
    Pack,
    Extract,
    Grid,
    List,
    Preview,
    More,
    Find,
    Files,
    Text,
    Name,
    Date,
    Type,
    Size,
    Prev,
    Next,
    Less,
    Reset,
    Plus,
    Expand,
    Close,
    Cancel,
    Search,
    Clear,
    Separator,
    Open = 60,
    Quick,
    PickFile,
    PickFolder,
    PickLocation,
    AddSelected,
    CompressAll,
    ClearAll,
    Refresh,
    ShowFolder,
    Theme,
    Menu = 70,
    Candidate,
    Defaults,
    SaveList,
    Remove,
    GoTo,
    Place = 100,
    Mode = 110,
    History = 120,
    Basket = 180
};
void glyph(HDC dc, int id, int x, int y, COLORREF c, int px = 18) {
    gp::Graphics g(dc);
    g.SetSmoothingMode(gp::SmoothingModeAntiAlias);
    g.TranslateTransform(float(x), float(y));
    g.ScaleTransform(d(px) / 24.f, d(px) / 24.f);
    gp::Pen p(color(c), 1.5f);
    p.SetLineCap(gp::LineCapRound, gp::LineCapRound, gp::DashCapRound);
    p.SetLineJoin(gp::LineJoinRound);
    auto l = [&](int a, int b, int u, int v) { g.DrawLine(&p, a, b, u, v); };
    switch (id) {
    case Back:
    case Prev:
        l(15, 5, 8, 12);
        l(8, 12, 15, 19);
        break;
    case Forward:
    case Next:
        l(9, 5, 16, 12);
        l(16, 12, 9, 19);
        break;
    case Up:
        l(5, 12, 12, 5);
        l(12, 5, 19, 12);
        l(12, 5, 12, 20);
        break;
    case Add:
    case Plus:
        l(5, 12, 19, 12);
        l(12, 5, 12, 19);
        break;
    case Less:
        l(5, 12, 19, 12);
        break;
    case Pack:
    case Extract: {
        g.DrawRectangle(&p, 4, 13, 16, 8);
        l(2, 13, 22, 13);
        l(10, 17, 14, 17);
        l(12, 2, 12, 10);
        int a = 6, b = id == Pack ? 10 : 2;
        l(8, a, 12, b);
        l(12, b, 16, a);
        break;
    }
    case Grid:
        for (int a : {4, 14})
            for (int b : {4, 14})
                g.DrawRectangle(&p, a, b, 6, 6);
        break;
    case List:
        for (int a : {6, 12, 18}) {
            l(4, a, 5, a);
            l(9, a, 20, a);
        }
        break;
    case Preview:
        g.DrawRectangle(&p, 2, 4, 20, 16);
        l(15, 4, 15, 20);
        break;
    case More: {
        gp::SolidBrush dot(color(c));
        for (int a : {4, 11, 18})
            g.FillEllipse(&dot, a - 1, 10, 4, 4);
        break;
    }
    case Find:
        g.DrawEllipse(&p, 4, 4, 12, 12);
        l(15, 15, 21, 21);
        break;
    case Clear:
    case Close:
        l(6, 6, 18, 18);
        l(18, 6, 6, 18);
        break;
    case Places:
        l(6, 9, 12, 15);
        l(12, 15, 18, 9);
        break;
    case Expand:
        l(4, 10, 4, 4);
        l(4, 4, 10, 4);
        l(20, 14, 20, 20);
        l(20, 20, 14, 20);
        l(5, 5, 19, 19);
        break;
    }
}
