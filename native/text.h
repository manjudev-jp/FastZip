#pragma once

// DirectWrite shapes the strings. A reusable bitmap target composites the
// glyphs over the existing Win32 control background, including hover/selection.
using Microsoft::WRL::ComPtr;
class TextRenderer final : public Microsoft::WRL::RuntimeClass<
    Microsoft::WRL::RuntimeClassFlags<Microsoft::WRL::ClassicCom>, IDWriteTextRenderer> {
    ComPtr<IDWriteBitmapRenderTarget1> bitmap;
    ComPtr<IDWriteRenderingParams1> params;
    COLORREF ink{};

  public:
    ComPtr<IDWriteFactory1> factory;
    Wide face = L"Yu Gothic UI";

    bool init() {
        ComPtr<IDWriteGdiInterop> interop;
        ComPtr<IDWriteBitmapRenderTarget> target;
        if (FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory1),
                                      reinterpret_cast<IUnknown **>(factory.GetAddressOf()))) ||
            FAILED(factory->GetGdiInterop(&interop)) ||
            FAILED(interop->CreateBitmapRenderTarget(nullptr, 1, 1, &target)) ||
            FAILED(target.As(&bitmap)) || FAILED(bitmap->SetPixelsPerDip(1.f)) ||
            FAILED(bitmap->SetTextAntialiasMode(DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE)) ||
            FAILED(factory->CreateCustomRenderingParams(1.8f, 0.f, 0.6f, 0.f, DWRITE_PIXEL_GEOMETRY_FLAT,
                                                        DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, &params)))
            return false;
        ComPtr<IDWriteFontCollection> fonts;
        if (SUCCEEDED(factory->GetSystemFontCollection(&fonts))) {
            UINT32 index;
            BOOL found;
            for (Wide name : {L"Noto Sans JP", L"Yu Gothic UI", L"Meiryo UI"}) {
                if (SUCCEEDED(fonts->FindFamilyName(name, &index, &found)) && found) {
                    face = name;
                    break;
                }
            }
        }
        return true;
    }
    bool draw(HDC dc, RECT r, COLORREF color, IDWriteTextLayout *layout) {
        int w = r.right - r.left, h = r.bottom - r.top;
        SIZE size{};
        if (FAILED(bitmap->GetSize(&size)))
            return false;
        if ((size.cx < w || size.cy < h) && FAILED(bitmap->Resize(max(size.cx, LONG(w)), max(size.cy, LONG(h)))))
            return false;
        HDC buffer = bitmap->GetMemoryDC();
        ink = color;
        return BitBlt(buffer, 0, 0, w, h, dc, r.left, r.top, SRCCOPY) &&
               SUCCEEDED(layout->Draw(nullptr, this, 0, 0)) &&
               BitBlt(dc, r.left, r.top, w, h, buffer, 0, 0, SRCCOPY);
    }
    IFACEMETHODIMP IsPixelSnappingDisabled(void *, BOOL *disabled) override {
        *disabled = FALSE;
        return S_OK;
    }
    IFACEMETHODIMP GetCurrentTransform(void *, DWRITE_MATRIX *m) override {
        return bitmap->GetCurrentTransform(m);
    }
    IFACEMETHODIMP GetPixelsPerDip(void *, FLOAT *scale) override {
        *scale = 1.f;
        return S_OK;
    }
    IFACEMETHODIMP DrawGlyphRun(void *, FLOAT x, FLOAT y, DWRITE_MEASURING_MODE mode,
                                const DWRITE_GLYPH_RUN *run, const DWRITE_GLYPH_RUN_DESCRIPTION *,
                                IUnknown *) override {
        return bitmap->DrawGlyphRun(x, y, mode, run, params.Get(), ink);
    }
    IFACEMETHODIMP DrawInlineObject(void *ctx, FLOAT x, FLOAT y, IDWriteInlineObject *object,
                                   BOOL sideways, BOOL rtl, IUnknown *effect) override {
        return object->Draw(ctx, this, x, y, sideways, rtl, effect);
    }
    IFACEMETHODIMP DrawUnderline(void *, FLOAT, FLOAT, const DWRITE_UNDERLINE *, IUnknown *) override {
        return E_NOTIMPL;
    }
    IFACEMETHODIMP DrawStrikethrough(void *, FLOAT, FLOAT, const DWRITE_STRIKETHROUGH *, IUnknown *) override {
        return E_NOTIMPL;
    }
};
ComPtr<TextRenderer> textRenderer;
void initText() {
    auto renderer = Microsoft::WRL::Make<TextRenderer>();
    if (renderer && renderer->init())
        textRenderer = renderer;
}
Wide uiFace() { return textRenderer ? textRenderer->face : L"Yu Gothic UI"; }

struct LabelStyle {
    gp::Font fallback;
    ComPtr<IDWriteTextFormat> format;
    LabelStyle(float size, bool strong)
        : fallback(uiFace(), size, strong ? gp::FontStyleBold : gp::FontStyleRegular, gp::UnitPixel) {
        if (!textRenderer)
            return;
        auto factory = textRenderer->factory.Get();
        if (FAILED(factory->CreateTextFormat(uiFace(), nullptr,
                   strong ? DWRITE_FONT_WEIGHT_SEMI_BOLD : DWRITE_FONT_WEIGHT_NORMAL,
                   DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, L"ja-JP", &format)))
            return;
        format->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        format->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        DWRITE_TRIMMING trim{DWRITE_TRIMMING_GRANULARITY_CHARACTER};
        ComPtr<IDWriteInlineObject> ellipsis;
        if (SUCCEEDED(factory->CreateEllipsisTrimmingSign(format.Get(), &ellipsis)))
            format->SetTrimming(&trim, ellipsis.Get());
    }
    ComPtr<IDWriteTextLayout> layout(const Str &s, float w, float h, int align = DT_LEFT) const {
        ComPtr<IDWriteTextLayout> result;
        if (!format || FAILED(textRenderer->factory->CreateTextLayout(s.c_str(), UINT32(s.size()), format.Get(),
                                                                     w, h, &result)))
            return {};
        if (align == DT_WORDBREAK) {
            result->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            result->SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
        } else if (align == DT_RIGHT || align == DT_CENTER)
            result->SetTextAlignment(align == DT_RIGHT ? DWRITE_TEXT_ALIGNMENT_TRAILING : DWRITE_TEXT_ALIGNMENT_CENTER);
        return result;
    }
};
