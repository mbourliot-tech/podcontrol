//! Icône près de l'horloge de Windows : menu, couleur selon l'état du parc et notifications.

use crate::alerts::{Line, describe, next_events, summary};
use crate::fleet::read_link;
use crate::ssh;
use crate::web::App;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::{env, fs, thread};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NAME: &str = "podcontrol-supervisor";
const CALLBACK: u32 = WM_APP + 1;
const REFRESH: u32 = WM_APP + 2;
/// Touche Entrée sur l'icône ; absent de windows-sys.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const OPEN: usize = 1;
const NOTIFY: usize = 2;
const AUTOSTART: usize = 3;
const QUIT: usize = 4;
const LINKS: usize = 5;
struct Tray {
    app: Arc<App>,
    /// Présent quand les notifications sont coupées.
    quiet: PathBuf,
}

static TRAY: OnceLock<Tray> = OnceLock::new();
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Message envoyé par Windows quand la barre des tâches redémarre.
static TASKBAR: AtomicU32 = AtomicU32::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Copie un texte dans un champ de taille fixe, terminé par un zéro.
fn fill(field: &mut [u16], text: &str) {
    let mut end = 0;
    for c in text.chars() {
        if end + c.len_utf16() >= field.len() {
            break;
        }
        end += c.encode_utf16(&mut field[end..]).len();
    }
    field[end] = 0;
}

fn fr() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x0c }
}

fn say(french: &'static str, english: &'static str) -> &'static str {
    if fr() { french } else { english }
}

/// Le programme n'a pas de fenêtre : lancé depuis un terminal, il écrit quand même dedans.
pub fn attach_console() -> bool {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}

pub fn show_error(message: &str) {
    unsafe { MessageBoxW(null_mut(), wide(message).as_ptr(), wide(NAME).as_ptr(), MB_OK | MB_ICONERROR) };
}

/// Propose de remplacer la version qui tourne déjà. Renvoie vrai si elle a reçu l'ordre de quitter.
pub fn replace(port: u16, running: &str) -> bool {
    let mine = env!("CARGO_PKG_VERSION");
    let question = if fr() {
        format!("podcontrol-supervisor {running} est en marche. Le remplacer par la version {mine} ?\n\nVos machines et votre mot de passe sont gardés.")
    } else {
        format!("podcontrol-supervisor {running} is running. Replace it with version {mine}?\n\nYour machines and your password are kept.")
    };
    unsafe {
        if MessageBoxW(null_mut(), wide(&question).as_ptr(), wide(NAME).as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) != IDYES {
            return false;
        }
        let class = wide(NAME);
        let mut window = FindWindowW(class.as_ptr(), wide(&title(port)).as_ptr());
        if window.is_null() {
            // Version 0.2.0 : le port n'était pas dans le titre.
            window = FindWindowW(class.as_ptr(), class.as_ptr());
            if !FindWindowExW(null_mut(), window, class.as_ptr(), class.as_ptr()).is_null() {
                // Plusieurs en marche : impossible de savoir lequel fermer.
                return false;
            }
        }
        !window.is_null() && PostMessageW(window, WM_COMMAND, QUIT, 0) != 0
    }
}

/// Titre de la fenêtre cachée, pour retrouver celle d'un port.
fn title(port: u16) -> String {
    format!("{NAME} {port}")
}

pub fn start(app: Arc<App>, data: PathBuf) {
    let tray = Tray { app: app.clone(), quiet: data.join("no-notifications") };
    if TRAY.set(tray).is_err() {
        return;
    }
    tokio::spawn(watch(app));
    thread::spawn(|| unsafe { run() });
}

/// Suit les nouvelles du parc pour l'icône et les notifications.
async fn watch(app: Arc<App>) {
    let mut news = app.fleet.news.subscribe();
    while let Some(events) = next_events(&mut news).await {
        let lines: Vec<Line> = events.iter().filter_map(|e| describe(e, fr())).collect();
        let window = WINDOW.load(Ordering::Relaxed) as HWND;
        if window.is_null() {
            continue;
        }
        unsafe { PostMessageW(window, REFRESH, 0, 0) };
        if !lines.is_empty() && TRAY.get().is_some_and(|t| !t.quiet.exists()) {
            let (title, text) = summary(&lines, 3, fr());
            notify(&title, &text, lines.iter().all(|l| l.good));
        }
    }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data
}

fn notify(title: &str, text: &str, good: bool) {
    let mut data = icon_data(WINDOW.load(Ordering::Relaxed) as HWND);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = if good { NIIF_INFO } else { NIIF_WARNING };
    fill(&mut data.szInfoTitle, title);
    fill(&mut data.szInfo, text);
    let shown = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0;
    println!("notification ({}): {title}: {}", if shown { "sent" } else { "refused" }, text.replace('\n', " | "));
}

/// Les trois blocs du logo ; celui du haut est rouge s'il y a un problème.
unsafe fn draw_icon(problem: bool) -> HICON {
    let mut pixels = vec![0u32; 32 * 32];
    let top = if problem { 0xffdc3c3d } else { 0xff0aac23 };
    for (left, up, color) in [(1, 17, 0xff338ced), (17, 17, 0xffc763cc), (9, 2, top)] {
        for y in 0..13 {
            for x in 0..14 {
                let corner = (x == 0 || x == 13) && (y == 0 || y == 12);
                if !corner {
                    pixels[(up + y) * 32 + left + x] = color;
                }
            }
        }
    }
    let mask = [0u8; 32 * 32 / 8];
    unsafe { CreateIcon(null_mut(), 32, 32, 1, 32, mask.as_ptr(), pixels.as_ptr().cast()) }
}

/// Met à jour (ou crée) l'icône et son texte d'après l'état du parc.
unsafe fn refresh(window: HWND, action: NOTIFY_ICON_MESSAGE) {
    let Some(tray) = TRAY.get() else { return };
    let (online, total, problems) = tray.app.fleet.summary();
    let mut text = format!("podcontrol : {online}/{total} {}", say("en ligne", "online"));
    if problems > 0 {
        text += &format!("\n{problems} {}", if problems > 1 { say("problèmes", "problems") } else { say("problème", "problem") });
    }
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    data.uCallbackMessage = CALLBACK;
    fill(&mut data.szTip, &text);
    unsafe {
        data.hIcon = draw_icon(problems > 0);
        Shell_NotifyIconW(action, &data);
        if action == NIM_ADD {
            data.Anonymous.uVersion = NOTIFYICON_VERSION;
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
        DestroyIcon(data.hIcon);
    }
}

unsafe fn run() {
    unsafe {
        let class = wide(NAME);
        let title = wide(&title(TRAY.get().map_or(0, |t| t.app.port)));
        let mut description: WNDCLASSW = std::mem::zeroed();
        description.lpfnWndProc = Some(receive);
        description.hInstance = GetModuleHandleW(null());
        description.lpszClassName = class.as_ptr();
        RegisterClassW(&description);
        TASKBAR.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        // Fenêtre jamais affichée : elle ne sert qu'à recevoir les messages de l'icône.
        let window = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), description.hInstance, null());
        if window.is_null() {
            return;
        }
        refresh(window, NIM_ADD);
        WINDOW.store(window as usize, Ordering::Relaxed);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn receive(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            CALLBACK => match l as u32 {
                NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => command(window, OPEN),
                WM_CONTEXTMENU => menu(window),
                _ => {}
            },
            REFRESH => refresh(window, NIM_MODIFY),
            WM_COMMAND => command(window, w & 0xffff),
            _ if message != 0 && message == TASKBAR.load(Ordering::Relaxed) => refresh(window, NIM_ADD),
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    0
}

unsafe fn menu(window: HWND) {
    let Some(tray) = TRAY.get() else { return };
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, OPEN, wide(say("Ouvrir", "Open")).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING | check(!tray.quiet.exists()), NOTIFY, wide("Notifications").as_ptr());
        AppendMenuW(menu, MF_STRING | check(autostart()), AUTOSTART, wide(say("Démarrer avec Windows", "Start with Windows")).as_ptr());
        let text = say("Ouvrir le terminal depuis un autre superviseur", "Open the terminal from another supervisor");
        AppendMenuW(menu, MF_STRING | check(links()), LINKS, wide(text).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, QUIT, wide(say("Quitter", "Quit")).as_ptr());
        SetMenuDefaultItem(menu, OPEN as u32, 0);
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Sans cela, le menu resterait ouvert après un clic ailleurs.
        SetForegroundWindow(window);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON, at.x, at.y, 0, window, null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }
}

fn command(window: HWND, id: usize) {
    let Some(tray) = TRAY.get() else { return };
    match id {
        OPEN => crate::open_browser(&tray.app.page()),
        NOTIFY if tray.quiet.exists() => drop(fs::remove_file(&tray.quiet)),
        NOTIFY => drop(fs::write(&tray.quiet, "")),
        AUTOSTART => set_autostart(!autostart()),
        LINKS => set_links(!links()),
        QUIT => {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
            std::process::exit(0);
        }
        _ => {}
    }
}

/// Programmes lancés à l'ouverture de session de cet utilisateur seulement.
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart() -> bool {
    has_value(RUN, NAME)
}

fn has_value(key: &str, name: &str) -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}

/// `value` se termine par un zéro.
fn set_value(key: &str, name: &str, value: &[u16]) {
    let size = size_of_val(value) as u32;
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, value.as_ptr().cast(), size) };
}

fn set_autostart(on: bool) {
    if !on {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr()) };
        return;
    }
    let Ok(program) = env::current_exe() else { return };
    // Même commande qu'aujourd'hui, sans ouvrir la page à chaque démarrage.
    let mut line: Vec<u16> = Vec::new();
    for part in [program.into_os_string()].into_iter().chain(env::args_os().skip(1).filter(|a| a != "--no-browser")) {
        line.push(b'"' as u16);
        line.extend(part.encode_wide());
        line.extend("\" ".encode_utf16());
    }
    line.extend("--no-browser\0".encode_utf16());
    set_value(RUN, NAME, &line);
}

/// Liens « podcontrol: » de cet utilisateur : le navigateur les confie à ce programme, après accord.
const LINK: &str = r"Software\Classes\podcontrol";
const LINK_COMMAND: &str = r"Software\Classes\podcontrol\shell\open\command";

fn links() -> bool {
    has_value(LINK_COMMAND, "")
}

fn set_links(on: bool) {
    if !on {
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LINK).as_ptr()) };
        return;
    }
    let Ok(program) = env::current_exe() else { return };
    let line: Vec<u16> = [b'"' as u16].into_iter().chain(program.as_os_str().encode_wide()).chain(wide("\" --open \"%1\"")).collect();
    set_value(LINK, "", &wide("URL:podcontrol"));
    set_value(LINK, "URL Protocol", &wide(""));
    set_value(LINK_COMMAND, "", &line);
}

/// Ouvre podcontrol sur la machine d'un lien. La première fois, l'utilisateur doit accepter la machine.
pub fn open_link(data: &Path, link: &str) -> Result<(), String> {
    let config = read_link(data, link).ok_or_else(|| say("Ce lien n'est pas valable.", "This link is not valid."))?;
    let machine = format!("{}@{} {}", config.account, config.address, config.port);
    let file = data.join("links");
    let accepted = fs::read_to_string(&file).unwrap_or_default();
    if !accepted.lines().any(|l| l == machine) {
        let question = format!(
            "{}\n\n{}@{}  (port {})\n\n{}",
            say("Une page web demande d'ouvrir podcontrol sur cette machine :", "A web page asks to open podcontrol on this machine:"),
            config.account,
            config.address,
            config.port,
            say(
                "Acceptez seulement si vous venez de cliquer sur « Ouvrir podcontrol ». La question ne sera plus posée pour cette machine.",
                "Accept only if you have just clicked \"Open podcontrol\". You will not be asked again for this machine."
            )
        );
        let style = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND;
        if unsafe { MessageBoxW(null_mut(), wide(&question).as_ptr(), wide(NAME).as_ptr(), style) } != IDYES {
            return Ok(());
        }
        fs::write(file, accepted + &machine + "\n").map_err(|e| e.to_string())?;
    }
    ssh::open_terminal(data, &config.target(), &config.user_key).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_overflows() {
        let mut field = [1u16; 6];
        fill(&mut field, "ab😀😀");
        assert_eq!(String::from_utf16_lossy(&field[..4]), "ab😀");
        assert_eq!(field[4], 0);
    }
}
