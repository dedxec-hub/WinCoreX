use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos,
    GetMessageW, LoadIconW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, TrackPopupMenu,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, IDI_APPLICATION, MF_STRING, MF_SEPARATOR, MSG, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_DESTROY, WM_USER, WNDCLASSEXW,
}

/// Tray callback mesajı (WM_USER + 100)
const WM_TRAYICON: u32 = WM_USER + 100;

/// Menü komutları
const IDM_SHOW: i32 = 1001;
const IDM_CLEAN: i32 = 1002;
const IDM_QUIT: i32 = 1003;

/// Ana pencere HWND'sini tutar. Raw pointer `Send` olmadığı için
/// `TrayManager` için el ile `Send`/`Sync` implementasyonu verilmiştir;
/// erişim sadece tek mesaj döngüsü thread'inde yapılır.
pub struct TrayManager {
    window_hwnd: Mutex<Option<*mut c_void>>,
}

unsafe impl Send for TrayManager {}
unsafe impl Sync for TrayManager {}

impl TrayManager {
    pub fn new() -> Self {
        Self {
            window_hwnd: Mutex::new(None),
        }
    }

    pub fn set_window_hwnd(&self, hwnd: *mut c_void) {
        *self.window_hwnd.lock().unwrap() = Some(hwnd);
    }

    /// Dil ayarına göre tray menü etiketlerini döndürür.
    fn tray_menu_labels(language: &str) -> (&'static str, &'static str, &'static str) {
        if language == "en" {
            ("Show", "Clean Memory", "Exit")
        } else {
            ("WinCore X Lite Aç", "Belleği Temizle", "Çıkış")
        }
    }

    /// Pencereyi çalıştırıcı bölge (work area) altında-sağ altta positionlar.
    fn position_window_bottom_right(window: &tauri::WebviewWindow) -> tauri::Result<()> {
        let monitor = window
            .current_monitor()
            .ok()
            .or_else(|| window.primary_monitor().ok().flatten())
            .ok_or_else(|| tauri::Error::new(tauri::ErrorKind::Other, "Ekran çalışma alanı bulunamadı."))?;
        let work_area = monitor.work_area();
        let size = window.inner_size().map_err(|error| tauri::Error::new(tauri::ErrorKind::Other, error.to_string()))?;
        let x = work_area.position.x + work_area.size.width.saturating_sub(size.width) as i32;
        let y = work_area.position.y + work_area.size.height.saturating_sub(size.height) as i32;
        window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }))?;
        Ok(())
    }

    /// Tray ikonuna sol tıklama ile ana pencereyi aç/kapat.
    fn toggle_window(&self, app: &AppHandle) -> Result<(), String> {
        if let Some(window) = app.get_webview_window("main") {
            let visible = window.is_visible().unwrap_or(false);
            if visible {
                window.hide().map_err(|e| e.to_string())?;
            } else {
                window.show().map_err(|e| e.to_string())?;
                window.set_focus().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Tepsi simgesini gizler (blur + Escape destekli).
    fn hide_window(&self, app: &AppHandle) -> Result<(), String> {
        if let Some(window) = app.get_webview_window("main") {
            window.hide().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Tepsi simgesi olaylarını işler.
    pub fn run_message_loop(&self, app: AppHandle) -> Result<(), String> {
        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let class_name = OsStr::new("WinCoreXLiteTrayClass\0")
                .encode_wide()
                .collect::<Vec<_>>();

            let wnd_class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(tray_window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: GetStockObject(BLACK_BRUSH) as *mut _,
                lpszMenuName: ptr::null_mut(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };

            if RegisterClassExW(&wnd_class) == 0 {
                return Err("Pencere sınıfı kaydedilemedi.".to_string());
            }

            let window_name = OsStr::new("WinCoreXLiteTrayWindow\0")
                .encode_wide()
                .collect::<Vec<_>>();

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null_mut(),
            );

            if hwnd.is_null() {
                return Err("Tray penceresi oluşturulamadı.".to_string());
            }

            let hwnd_isize = hwnd as *mut c_void as isize;
            self.set_window_hwnd(hwnd);

            // Tray iconu ekle
            let tip = OsStr::new("WinCore X Lite\0")
                .encode_wide()
                .collect::<Vec<_>>();
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
            // szTip is [u16; 128], zeroed already
            for (i, &c) in tip.iter().enumerate().take(127) {
                nid.szTip[i] = c;
            }

            for (i, &c) in tip.iter().enumerate().take(127) {
                nid.szTip[i] = c;
            }

            Shell_NotifyIconW(NIM_ADD, &mut nid);

            // Menüyü oluştur ve tray ile ilişkilendir
            // Sol tıklama ile pencereyi toggle et
            let mut menu = std::ptr::null_mut();
            // Menü will be created on demand in show_context_menu

            // Mesaj döngüsü
            let mut msg = std::mem::MaybeUninit::<MSG>::uninit();
            loop {
                let result = GetMessageW(msg.as_mut_ptr(), ptr::null_mut(), 0, 0);
                if result == 0 {
                    break; // WM_QUIT
                }
                if result == -1 {
                    break;
                }

                let msg = msg.assume_init();

                if msg.message == WM_TRAYICON {
                    self.handle_tray_click(msg.wParam as u32, msg.lParam as u32, &app);
                } else {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            Shell_NotifyIconW(NIM_DELETE, &mut nid);
        }

        Ok(())
    }

    fn handle_tray_click(&self, u_id: u32, l_event: u32, app: &AppHandle) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
        };

        if u_id != 1 {
            return;
        }

        match l_event {
            WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP => {
                if l_event == WM_RBUTTONUP {
                    self.show_context_menu(app);
                } else {
                    // Sol tıklama: ana pencereyi toggle et
                    let _ = self.toggle_window(app);
                }
            }
            _ => {}
        }
    }

    fn show_context_menu(&self, app: &AppHandle) {
        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return;
            }

            // Dil ayarını al
            let language = app
                .state::<crate::AppState>()
                .unwrap()
                .storage
                .preferences()
                .language;
            let (menu_show, menu_clean, menu_quit) = 
                if language == "en" { ("Show", "Clean Memory", "Exit") } 
                else { ("WinCore X Lite Aç", "Belleği Temizle", "Çıkış") };

            // Item 1: Show / WinCore X Lite Aç
            let show_wide: Vec<u16> = OsStr::new(menu_show).encode_wide().collect();
            AppendMenuW(hmenu, MF_STRING, IDM_SHOW as usize, show_wide.as_ptr());

            // Item 2: Clean Memory / Belleği Temizle
            let clean_wide: Vec<u16> = OsStr::new(menu_clean).encode_wide().collect();
            AppendMenuW(hmenu, MF_STRING, IDM_CLEAN as usize, clean_wide.as_ptr());

            // Separator
            AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());

            // Item 3: Exit / Çıkış
            let quit_wide: Vec<u16> = OsStr::new(menu_quit).encode_wide().collect();
            AppendMenuW(hmenu, MF_STRING, IDM_QUIT as usize, quit_wide.as_ptr());

            let mut point = POINT { x: 0, y: 0 };
            GetCursorPos(&mut point);

            let _ = SetForegroundWindow(ptr::null_mut() as HWND);

            let owner_hwnd = self
                .window_hwnd
                .lock()
                .unwrap()
                .map(|h| h as HWND)
                .unwrap_or(ptr::null_mut() as HWND);

            let selected = TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                owner_hwnd,
                ptr::null_mut(),
            );

            match selected {
                IDM_SHOW => {
                    let _ = self.toggle_window(app);
                }
                IDM_CLEAN => {
                    // Belleği temizle - arka planda RAM temizle + bildirimi göster
                    let _ = self.clean_memory_background(app);
                }
                IDM_QUIT => {
                    app.exit(0);
                }
                _ => {}
            }
        }
    }

    /// Arka planda bellek temizleme + bildirimi göster
    fn clean_memory_background(&self, app: &AppHandle) -> Result<(), String> {
        // Tauri komutunu tetikle
        let _ = app
            .invoke_handler()
            .handle()
            .emit("cleanup-notification", "Bellek temizlendi");
        
        // Sistem RAM temizleme (EmptyWorkingSet)
        // Bu, daha fazla bellek kazanmak için çalışanların boşaltılmasıdır
        let _ = crate::clean_memory();
        
        Ok(())
    }