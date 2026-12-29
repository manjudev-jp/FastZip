#pragma once
using Microsoft::WRL::ComPtr;
HWND win, list, search, editor;
HINSTANCE instance;
bool dark = false;
int theme = 0;
constexpr Wide prefs = L"Software\\FastZip\\Desktop";
Str textOf(HWND h) {
    int n = GetWindowTextLength(h);
    Str s(n + 1, L'\0');
    s.resize(GetWindowText(h, s.data(), n + 1));
    return s;
}
// Use the same text as the surrounding labels while idle. EDIT keeps its own
// painting for caret movement, selection, IME composition and scrolled text.
bool paintIdleEdit(HWND h, UINT msg, WPARAM w, const LabelFont &style, Wide hint = L"") {
    if ((msg != WM_PAINT && msg != WM_PRINTCLIENT) || GetFocus() == h ||
        SendMessage(h, EM_GETFIRSTVISIBLELINE, 0, 0) != 0)
        return false;
    Str text = textOf(h);
    PAINTSTRUCT ps{};
    HDC dc = msg == WM_PAINT ? BeginPaint(h, &ps) : (HDC)w;
    RECT r;
    GetClientRect(h, &r);
    fill(dc, r, colors.field);
    if (text.empty())
        label(dc, r, hint, colors.sub, style);
    else
        label(dc, r, text, colors.ink, style);
    if (msg == WM_PAINT)
        EndPaint(h, &ps);
    return true;
}
HWND control(int id) {
    return GetDlgItem(win, id);
}
DWORD setting(Wide key, DWORD fallback = 0, Wide root = prefs) {
    DWORD result = 0, n = sizeof(result);
    return RegGetValueW(HKEY_CURRENT_USER, root, key, RRF_RT_REG_DWORD, nullptr, &result, &n) == ERROR_SUCCESS
               ? result
               : fallback;
}
Str saved(Wide key) {
    DWORD n = 0;
    RegGetValueW(HKEY_CURRENT_USER, prefs, key, RRF_RT_REG_SZ, nullptr, nullptr, &n);
    Str s(n / 2 + 1, 0);
    if (RegGetValueW(HKEY_CURRENT_USER, prefs, key, RRF_RT_REG_SZ, nullptr, s.data(), &n))
        return L"";
    return s.c_str();
}
void save(Wide key, DWORD value) {
    RegSetKeyValueW(HKEY_CURRENT_USER, prefs, key, REG_DWORD, &value, sizeof(value));
}
void saveText(Wide key, const Str &s) {
    RegSetKeyValueW(HKEY_CURRENT_USER, prefs, key, REG_SZ, s.c_str(), DWORD((s.size() + 1) * 2));
}
void tint(HWND h) {
    BOOL enable = dark;
    DwmSetWindowAttribute(h, 20, &enable, sizeof(enable));
}
void alert(const Str &s, HWND owner = win) {
    MessageBoxW(owner, s.c_str(), L"FastZip", MB_OK | MB_ICONWARNING);
}
Str known(REFKNOWNFOLDERID id) {
    PWSTR p = nullptr;
    if (FAILED(SHGetKnownFolderPath(id, 0, nullptr, &p)))
        return L"";
    Str s = p;
    CoTaskMemFree(p);
    return s;
}
void reveal(const Str &folder) {
    if (PathIsDirectoryW(folder.c_str()))
        ShellExecuteW(win, L"explore", folder.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
    else
        alert(L"フォルダーが見つかりません。");
}
Paths pick(HWND owner, bool folder, bool multi, bool archive = false) {
    ComPtr<IFileOpenDialog> dlg;
    Paths result;
    if (FAILED(CoCreateInstance(CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&dlg))))
        return result;
    DWORD opts = 0;
    dlg->GetOptions(&opts);
    dlg->SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | (folder ? FOS_PICKFOLDERS : 0) |
                    (multi ? FOS_ALLOWMULTISELECT : 0));
    COMDLG_FILTERSPEC filter{L"圧縮ファイル", L"*.zip;*.7z;*.tar.gz;*.tgz"};
    if (archive)
        dlg->SetFileTypes(1, &filter);
    ComPtr<IShellItemArray> arr;
    if (FAILED(dlg->Show(owner)) || FAILED(dlg->GetResults(&arr)))
        return result;
    DWORD n = 0;
    arr->GetCount(&n);
    for (DWORD i = 0; i < n; ++i) {
        ComPtr<IShellItem> f;
        PWSTR s = nullptr;
        if (SUCCEEDED(arr->GetItemAt(i, &f)) && SUCCEEDED(f->GetDisplayName(SIGDN_FILESYSPATH, &s))) {
            result.emplace_back(s);
            CoTaskMemFree(s);
        }
    }
    return result;
}
#include "option_layout.h"
LRESULT CALLBACK optionEdit(HWND h, UINT msg, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR data) {
    auto &style = reinterpret_cast<OptionLayout *>(data)->body;
    if (style && paintIdleEdit(h, msg, w, style))
        return 0;
    auto result = DefSubclassProc(h, msg, w, l);
    if (msg == WM_SETFOCUS || msg == WM_KILLFOCUS || msg == WM_SETTEXT)
        InvalidateRect(h, nullptr, TRUE);
    return result;
}
INT_PTR CALLBACK options(HWND h, UINT msg, WPARAM w, LPARAM l) {
    auto *ui = (OptionLayout *)GetWindowLongPtr(h, DWLP_USER);
    if (msg == WM_INITDIALOG) {
        ui = (OptionLayout *)l;
        SetWindowLongPtr(h, DWLP_USER, l);
        auto *t = &ui->task;
        bool pack = t->format != 0;
        tint(h);
        SetDialogDpiChangeBehavior(h, DDC_DISABLE_ALL, DDC_DISABLE_ALL);
        for (int id : {203, 205})
            SetWindowSubclass(GetDlgItem(h, id), optionEdit, 1, (DWORD_PTR)ui);
        for (int id : {211, 212, 213, 214, 215})
            SetWindowSubclass(GetDlgItem(h, id), drawChoice, 1, (DWORD_PTR)ui);
        for (int id : {208, 210})
            SetWindowTheme(GetDlgItem(h, id), dark ? L"DarkMode_Explorer" : L"Explorer", nullptr);
        for (int id : {IDOK, IDCANCEL, 206})
            SendDlgItemMessage(h, id, BM_SETSTYLE, BS_OWNERDRAW, TRUE);
        SetWindowText(h, pack ? L"圧縮" : L"展開");
        Str info = t->files.size() > 1 ? to_wstring(t->files.size()) + L" 項目を圧縮" : base(t->files[0]);
        SetDlgItemText(h, 201, info.c_str());
        SetDlgItemText(h, IDOK, pack ? L"圧縮する" : ui->scope() ? L"選択を展開" : L"すべて展開");
        if (ui->scope()) {
            SetDlgItemText(h, 215, (L"選択した " + to_wstring(t->members.size()) + L" 項目").c_str());
            CheckDlgButton(h, 215, BST_CHECKED);
        }
        for (int id : {215, 211})
            ShowWindow(GetDlgItem(h, id), ui->scope() ? SW_SHOW : SW_HIDE);
        if (!pack) {
            SetDlgItemText(h, 214, L"この展開先を次回も使う");
            SetDlgItemText(h, 212, L"完了後に展開先を開く");
        }
        SetDlgItemText(h, 202, pack ? L"ファイル名（拡張子を除く）" : L"フォルダー名");
        SetDlgItemText(h, 203, t->name.c_str());
        SetDlgItemText(h, 204, pack ? L"保存先" : L"展開先");
        SetDlgItemText(h, 205, t->dir.c_str());
        for (int i = 207; i <= 210; i++)
            ShowWindow(GetDlgItem(h, i), pack ? SW_SHOW : SW_HIDE);

        for (Wide s : {L"ZIP", L"7z", L"tar.gz"})
            SendDlgItemMessage(h, 208, CB_ADDSTRING, 0, (LPARAM)s);
        for (Wide s : {L"高速", L"標準", L"高圧縮"})
            SendDlgItemMessage(h, 210, CB_ADDSTRING, 0, (LPARAM)s);
        SendDlgItemMessage(h, 208, CB_SETCURSEL, pack ? t->format - 1 : 0, 0);
        SendDlgItemMessage(h, 210, CB_SETCURSEL, t->level == 1 ? 0 : t->level == 9 ? 2 : 1, 0);
        CheckDlgButton(h, 212, t->open);
        CheckDlgButton(h, 213, t->close);
        CheckDlgButton(h, 214, !saved(pack ? L"PackDir" : L"ExtractDir").empty());
        ui->layout(h, GetDpiForWindow(h));
        SendMessage(h, WM_NEXTDLGCTL, (WPARAM)GetDlgItem(h, 203), TRUE);
        return FALSE;
    }
    if (!ui)
        return FALSE;
    auto *t = &ui->task;
    if (msg == WM_DPICHANGED) {
        ui->layout(h, HIWORD(w), (RECT *)l);
        return TRUE;
    }
    if (msg == WM_PAINT || msg == WM_PRINTCLIENT) {
        PAINTSTRUCT ps{};
        HDC dc = msg == WM_PAINT ? BeginPaint(h, &ps) : (HDC)w;
        ui->paint(h, dc);
        if (msg == WM_PAINT)
            EndPaint(h, &ps);
        return TRUE;
    }
    if (msg == WM_LBUTTONDOWN) {
        POINT pt{GET_X_LPARAM(l), GET_Y_LPARAM(l)};
        if (PtInRect(&ui->nameBox, pt) || PtInRect(&ui->pathBox, pt)) {
            SetFocus(GetDlgItem(h, PtInRect(&ui->nameBox, pt) ? 203 : 205));
            return TRUE;
        }
    }
    if (msg == WM_COMMAND) {
        int id = LOWORD(w);
        if ((id == 203 || id == 205) && (HIWORD(w) == EN_SETFOCUS || HIWORD(w) == EN_KILLFOCUS)) {
            InvalidateRect(h, id == 203 ? &ui->nameBox : &ui->pathBox, FALSE);
            return TRUE;
        }
        if ((id == 211 || id == 215) && HIWORD(w) == BN_CLICKED) {
            SetDlgItemText(h, IDOK, IsDlgButtonChecked(h, 211) ? L"すべて展開" : L"選択を展開");
            return TRUE;
        }
        if (id == 206) {
            auto files = pick(h, true, false);
            if (!files.empty())
                SetDlgItemText(h, 205, files[0].c_str());
            return TRUE;
        }
        if (id == IDCANCEL) {
            EndDialog(h, id);
            return TRUE;
        }
        if (id == IDOK) {
            auto name = textOf(GetDlgItem(h, 203)), dir = textOf(GetDlgItem(h, 205));
            if (name.empty() || name.find_first_of(L"\\/:*?\"<>|") != Str::npos) {
                alert(L"有効な名前を入力してください。", h);
                return TRUE;
            }
            if (!fs::path(dir).is_absolute() || !PathIsDirectoryW(dir.c_str())) {
                alert(L"保存先のフォルダーを選択してください。", h);
                return TRUE;
            }
            t->dir = dir;
            t->name = name;
            if (t->format) {
                t->format = 1 + unsigned(SendDlgItemMessage(h, 208, CB_GETCURSEL, 0, 0));
                auto idx = SendDlgItemMessage(h, 210, CB_GETCURSEL, 0, 0);
                t->level = idx == 0 ? 1 : idx == 2 ? 9 : 6;
                save(L"Format", t->format);
                save(L"Level", t->level);
            } else if (IsDlgButtonChecked(h, 211))
                t->members.clear();
            t->open = IsDlgButtonChecked(h, 212) != 0;
            t->close = IsDlgButtonChecked(h, 213) != 0;
            save(t->format ? L"PackOpen" : L"ExtractOpen", t->open);
            save(t->format ? L"PackClose" : L"ExtractClose", t->close);
            saveText(t->format ? L"PackDir" : L"ExtractDir", IsDlgButtonChecked(h, 214) ? dir : L"");
            EndDialog(h, IDOK);
            return TRUE;
        }
    }
    if (msg == WM_DRAWITEM) {
        ui->draw(*(DRAWITEMSTRUCT *)l);
        return TRUE;
    }
    if (msg == WM_CTLCOLOREDIT) {
        SetTextColor((HDC)w, colors.ink);
        SetBkColor((HDC)w, colors.field);
        return (INT_PTR)field;
    }
    if (msg == WM_CTLCOLORDLG || msg == WM_CTLCOLORSTATIC ||
        msg == WM_CTLCOLORBTN) {
        SetTextColor((HDC)w, colors.ink);
        SetBkColor((HDC)w, colors.paper);
        return (INT_PTR)paper;
    }
    return FALSE;
}

struct Picture {
    UINT width = 0, height = 0;
    std::vector<BYTE> pixels;
    bool decode(std::vector<BYTE> &buf) {
        ComPtr<IWICImagingFactory> factory;
        ComPtr<IWICStream> stream;
        ComPtr<IWICBitmapDecoder> decoder;
        ComPtr<IWICBitmapFrameDecode> frame;
        ComPtr<IWICFormatConverter> converter;
        if (buf.empty() ||
            FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER,
                                    IID_PPV_ARGS(&factory))) ||
            FAILED(factory->CreateStream(&stream)) ||
            FAILED(stream->InitializeFromMemory(buf.data(), DWORD(buf.size()))) ||
            FAILED(factory->CreateDecoderFromStream(stream.Get(), nullptr, WICDecodeMetadataCacheOnDemand,
                                                    &decoder)) ||
            FAILED(decoder->GetFrame(0, &frame)) || FAILED(frame->GetSize(&width, &height)) || !width ||
            !height || uint64_t(width) * height > 64000000)
            return false;
        ComPtr<IWICBitmapScaler> scaler;
        IWICBitmapSource *src = frame.Get();
        if (max(width, height) > 2048) {
            double factor = 2048. / max(width, height);
            width = max(1u, UINT(width * factor));
            height = max(1u, UINT(height * factor));
            if (FAILED(factory->CreateBitmapScaler(&scaler)) ||
                FAILED(scaler->Initialize(src, width, height, WICBitmapInterpolationModeLinear)))
                return false;
            src = scaler.Get();
        }
        if (FAILED(factory->CreateFormatConverter(&converter)) ||
            FAILED(converter->Initialize(src, GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, nullptr,
                                         0, WICBitmapPaletteTypeCustom)))
            return false;
        pixels.resize(size_t(width) * height * 4);
        if (FAILED(converter->CopyPixels(nullptr, width * 4, UINT(pixels.size()), pixels.data()))) {
            pixels.clear();
            return false;
        }
        return true;
    }
    void paint(HDC dc, RECT r, int zoom) {
        gp::Graphics g(dc);
        g.SetClip(gp::Rect(r.left, r.top, r.right - r.left, r.bottom - r.top));
        gp::Bitmap bmp(width, height, width * 4, PixelFormat32bppPARGB, pixels.data());
        double scale = min(double(r.right - r.left) / width, double(r.bottom - r.top) / height) * zoom / 100;
        int w = int(width * scale), h = int(height * scale);
        g.SetInterpolationMode(gp::InterpolationModeHighQualityBicubic);
        g.DrawImage(&bmp, (r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2, w, h);
    }
};
Str decodeText(std::vector<BYTE> &b) {
    Str s;
    size_t len = min(b.size(), size_t(262144));
    if (!len)
        return L"";
    if (len >= 2 && ((b[0] == 255 && b[1] == 254) || (b[0] == 254 && b[1] == 255))) {
        for (size_t i = 2; i + 1 < len; i += 2)
            s += wchar_t(b[0] == 255 ? b[i] + 256 * b[i + 1] : b[i + 1] + 256 * b[i]);
    } else {
        if (memchr(b.data(), 0, len))
            return L"";
        s.resize(len);
        int n = 0;
        for (UINT cp : {65001u, 932u}) {
            n = MultiByteToWideChar(cp, MB_ERR_INVALID_CHARS, (LPCSTR)b.data(), int(len), s.data(), int(len));
            if (n)
                break;
        }
        s.resize(n);
        if (!s.empty() && s.front() == 0xfeff)
            s.erase(0, 1);
    }
    Str lines;
    lines.reserve(s.size());
    for (auto c : s) {
        if (c == L'\n' && (lines.empty() || lines.back() != L'\r'))
            lines += L'\r';
        lines += c;
    }
    if (b.size() > len)
        lines += L"\r\n…（先頭 256 KiB まで表示）";
    return lines;
}
