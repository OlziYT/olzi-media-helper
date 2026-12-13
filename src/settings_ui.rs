//! Paint native controls only while Settings is open. The dialog manager still
//! owns keyboard navigation, accessibility, hit testing and per-monitor layout.
use super::*;
use windows_sys::Win32::{
    Foundation::RECT,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
         Shell::{DefSubclassProc, SetWindowSubclass}},
};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub bg: u32, pub text: u32, pub muted: u32, pub field: u32, pub line: u32, pub accent: u32, pub ink: u32,
}

pub(super) fn palette(dark: bool) -> Palette {
    if dark {
        Palette { bg: 0x211c1a, text: 0xf9f6f5, muted: 0xcbbfbd, field: 0x362e2b,
            line: 0x584b47, accent: 0xf3bbaf, ink: 0x301b20 }
    } else {
        Palette { bg: 0xfaf8f8, text: 0x2a2022, muted: 0x6a5a58, field: 0xffffff,
            line: 0xe0d7d6, accent: 0x994e61, ink: 0xffffff }
    }
}

pub(super) fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, (&raw mut hc).cast(), 0) == 0
            || hc.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}

fn px(hwnd: HWND, value: i32) -> i32 {
    (value * unsafe { GetDpiForWindow(hwnd) } as i32 + 48) / 96
}

pub(super) unsafe fn size_lists(hwnd: HWND) {
    unsafe {
        for id in [LANGUAGE, FREQUENCY] {
            for index in [usize::MAX, 0] {
                SendDlgItemMessageW(hwnd, id, CB_SETITEMHEIGHT, index, px(hwnd, 27) as isize);
            }
        }
    }
}

pub(super) unsafe fn install(hwnd: HWND) {
    unsafe {
        for id in [100, 101, LANGUAGE, FREQUENCY, STARTUP, AUTO, BETA, RELEASES, IDOK, IDCANCEL] {
            SetWindowSubclass(GetDlgItem(hwnd,id), Some(control), id as usize, 0);
        }
        size_lists(hwnd);
    }
}

// Supersample only the small shapes. Text is always rendered at the monitor's
// native DPI, and no drawing surface is retained in the tray process.
unsafe fn smooth(dc: HDC, r: RECT, draw: impl Fn(HDC, i32, i32, i32)) {
    unsafe {
        let (w,h) = (r.right-r.left, r.bottom-r.top);
        if w <= 0 || h <= 0 {return;}
        let tmp = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc,w*4,h*4);
        if !tmp.is_null() && !bitmap.is_null() {
            let prev = SelectObject(tmp,bitmap);
            let saved = SaveDC(dc);
            StretchBlt(tmp,0,0,w*4,h*4,dc,r.left,r.top,w,h,SRCCOPY);
            draw(tmp,w*4,h*4,4);
            SetStretchBltMode(dc,HALFTONE);
            SetBrushOrgEx(dc,0,0,null_mut());
            StretchBlt(dc,r.left,r.top,w,h,tmp,0,0,w*4,h*4,SRCCOPY);
            RestoreDC(dc,saved);
            SelectObject(tmp,prev);
        }
        if !bitmap.is_null() {DeleteObject(bitmap);}
        if !tmp.is_null() {DeleteDC(tmp);}
    }
}

unsafe fn rounded(dc: HDC, r: RECT, color: u32, edge: u32, radius: i32) {
    unsafe {
        smooth(dc,r,|buf,w,h,k| {
            let mut bounds = RECT {left:0,top:0,right:w,bottom:h};
            shape(buf,bounds,edge,radius*k);
            if color != edge {
                InflateRect(&mut bounds,-k,-k);
                shape(buf,bounds,color,(radius-2)*k);
            }
        });
    }
}
unsafe fn shape(dc: HDC, r: RECT, fill: u32, radius: i32) {
    unsafe {
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        SetDCBrushColor(dc, fill);
        SetDCPenColor(dc, fill);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
    }
}

unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, &r, GetStockObject(DC_BRUSH));
    }
}

// Small circular country marks in the language picker. Draw directly at the
// target resolution instead of relying on emoji support in the system font.
unsafe fn flag(dc: HDC, index: usize, x: i32, y: i32, size: i32) {
    unsafe {
        let saved = SaveDC(dc);
        let circle = CreateEllipticRgn(x, y, x + size + 1, y + size + 1);
        ExtSelectClipRgn(dc, circle as _, RGN_AND);
        DeleteObject(circle as _);
        let rect = |a,b,c,d| RECT {
            left:x + size*a/24, top:y + size*b/24, right:x + size*c/24, bottom:y + size*d/24
        };
        let stripe = |a,b,c,d,color| fill(dc,rect(a,b,c,d),color);
        let (red, white, blue, gold) = (0x3531dc,0xffffff,0x972719,0x00d6ff);
        stripe(0,0,24,24,white);
        match index {
            2 | 5 => {
                stripe(0,0,8,24,if index == 2 {blue} else {0x508b00});
                stripe(16,0,24,24,red);
            }
            3 => {
                stripe(0,0,24,24,red);
                stripe(0,6,24,18,gold);
                stripe(6,10,10,15,red);
            }
            4 => {
                stripe(0,0,24,24,red);
                stripe(0,0,10,24,0x007600);
                shape(dc,rect(6,8,14,16),gold,size);
                stripe(8,10,12,14,white);
            }
            6 => {
                stripe(0,0,24,8,0);
                stripe(0,8,24,16,red);
                stripe(0,16,24,24,gold);
            }
            7 => stripe(0,0,24,12,red),
            _ => {
                for i in 0..7 { stripe(0,i*4,24,i*4+2,red); }
                stripe(0,0,12,13,blue);
                for i in [3,6,9] {
                    for j in [4,7,10] { stripe(i,j,i+1,j+1,white); }
                }
            }
        }
        RestoreDC(dc,saved);
    }
}

unsafe fn choice(hwnd: HWND, dc: HDC, mut r: RECT, index: usize, language: bool, color: u32) {
    unsafe {
        if index >= if language {LANGS.len()} else {HOURS.len()} { return; }
        let mut buf = [0u16; 256];
        let count = SendMessageW(hwnd, CB_GETLBTEXTLEN, index, 0);
        if count <= 0 || count as usize >= buf.len() { return; }
        SendMessageW(hwnd, CB_GETLBTEXT, index, buf.as_mut_ptr() as isize);
        r.left += px(hwnd,10);
        if language {
            let size = px(hwnd,16);
            let top = (r.bottom+r.top-size)/2;
            let bounds = RECT {left:r.left,top,right:r.left+size,bottom:top+size};
            smooth(dc,bounds,|buf,w,_,_| flag(buf, if index == 0 { system_language() } else {index},0,0,w));
            r.left += size + px(hwnd,8);
        }
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, color);
        DrawTextW(dc,buf.as_ptr(),count as _,&mut r,DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX|DT_END_ELLIPSIS);
    }
}

pub(super) unsafe fn item(d: Dialog, info: &DRAWITEMSTRUCT) {
    unsafe {
        let p = palette(d.dark);
        let selected = info.itemState & ODS_SELECTED != 0;
        let (bg,fg) = if high_contrast() {
            if selected {(GetSysColor(COLOR_HIGHLIGHT),GetSysColor(COLOR_HIGHLIGHTTEXT))}
            else {(GetSysColor(COLOR_WINDOW),GetSysColor(COLOR_WINDOWTEXT))}
        } else if selected {(p.accent,p.ink)} else {(p.field,p.text)};
        let dc = info.hDC;
        let saved = SaveDC(dc);
        fill(dc, info.rcItem, bg);
        choice(info.hwndItem, dc, info.rcItem, info.itemID as _, info.CtlID == LANGUAGE as u32, fg);
        RestoreDC(dc,saved);
    }
}

unsafe extern "system" fn control(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> isize {
    unsafe {
        let id = id as i32;
        if matches!(msg, WM_PRINTCLIENT | WM_PAINT) && !high_contrast() && let Some(d) = STATE.get() {
            if msg == WM_PRINTCLIENT {
                paint(hwnd,wp as HDC,id,palette(d.dark));
                return 0;
            }
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd,&mut ps);
            paint(hwnd,dc,id,palette(d.dark));
            EndPaint(hwnd,&ps);
            return 0;
        }
        let result = DefSubclassProc(hwnd,msg,wp,lp);
        if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS | BM_SETCHECK | BM_SETSTATE | WM_ENABLE | CB_SETCURSEL | WM_SETTEXT | WM_LBUTTONUP | WM_KEYUP) {
            InvalidateRect(hwnd,null(),0);
        }
        result
    }
}

unsafe fn paint(hwnd: HWND, dc: HDC, id: i32, p: Palette) {
    unsafe {
        let saved = SaveDC(dc);
        let mut r = RECT::default();
        GetClientRect(hwnd,&mut r);
        let (w,h) = (r.right,r.bottom);
        let dip = |n| px(hwnd,n);
        let focused = GetFocus() == hwnd;
        let enabled = IsWindowEnabled(hwnd) != 0;
        let mut color = if enabled {p.text} else {p.muted};
        let edge = if focused {p.accent} else {p.line};
        fill(dc,r,p.bg);
        SelectObject(dc,SendMessageW(hwnd, WM_GETFONT,0,0) as _);
        SetBkMode(dc,TRANSPARENT as _);
        let mut text = [0u16;256];
        let len = GetWindowTextW(hwnd,text.as_mut_ptr(),text.len() as i32);
        let mut font = null_mut();
        let mut align = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        match id {
            LANGUAGE | FREQUENCY => {
                rounded(dc,r,if enabled {p.field} else {p.bg},edge,dip(10));
                let index = SendMessageW(hwnd,CB_GETCURSEL,0,0);
                r.right -= dip(26);
                choice(hwnd,dc,r,index as _,id == LANGUAGE,color);
                let x = w-dip(15);
                let top = (h-dip(7))/2;
                smooth(dc,RECT {left:x-dip(5),top,right:x+dip(5),bottom:top+dip(7)},|buf,w,_,k| {
                    let pen = CreatePen(PS_SOLID, k*2, color);
                    let old = SelectObject(buf,pen);
                    MoveToEx(buf,k,k,null_mut());
                    LineTo(buf,w/2,w/2);
                    LineTo(buf,w-k,k);
                    SelectObject(buf,old);
                    DeleteObject(pen);
                });
            }
            STARTUP | AUTO | BETA => {
                let on = SendMessageW(hwnd,BM_GETCHECK,0,0) == BST_CHECKED as isize;
                let th = dip(18).min(h-2);
                let top = (h-th)/2;
                let left = w-dip(34);
                let track = if on {p.accent} else {p.field};
                rounded(dc,RECT {left,top,right:w-1,bottom:top+th}, track, if on {p.accent} else {edge},th);
                let pad = dip(3);
                let x = if on {w-1-th} else {left};
                let dot = if on {p.ink} else {p.muted};
                rounded(dc,RECT {left:x+pad,top:top+pad,right:x+th-pad,bottom:top+th-pad},dot,dot,th);
                if focused { DrawFocusRect(dc, &r); }
                r.right = left-dip(6);
            }
            100 => {
                let icon = LoadIconW(GetModuleHandleW(null()),1usize as _);
                DrawIconEx(dc,0,0,icon,w,h,0,null_mut(),DI_NORMAL);
            }
            101 => {
                font = CreateFontW(-dip(17),0,0,0,600,0,0,0,1,0,0,5,0,wide("Segoe UI").as_ptr());
                if !font.is_null() { SelectObject(dc,font); }
            }
            _ => {
                align |= DT_CENTER;
                let down = SendMessageW(hwnd,BM_GETSTATE,0,0) & BST_PUSHED as isize != 0;
                let bg = if down {p.line} else if id == IDOK {p.accent} else {p.field};
                if id == IDOK && !down {color=p.ink;}
                if id == RELEASES {color=p.accent;}
                rounded(dc,r,bg,if id == IDOK {p.accent} else {edge},dip(12));
                if focused {
                    let mut focus = r;
                    InflateRect(&mut focus,-dip(3),-dip(3));
                    DrawFocusRect(dc,&focus);
                }
            }
        }
        if !matches!(id, 100 | LANGUAGE | FREQUENCY) {
            SetTextColor(dc,color);
            DrawTextW(dc,text.as_ptr(),len,&mut r,align);
        }
        RestoreDC(dc,saved);
        if !font.is_null() { DeleteObject(font); }
    }
}
