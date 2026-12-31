//! Notchi: un notch vivo para Windows 10/11.
//!
//! Arquitectura (docs/superpowers/specs/2026-10-27-notch-app-design.md):
//! - Un hilo de UI posee una ventana por capas siempre encima, el renderer
//!   Direct2D y el estado. Solo se dibuja mientras algo se mueve.
//! - Los servicios (medios, energía, Bluetooth…) corren en sus propios hilos
//!   y hablan con la UI a través de [`events::EventSink`].
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod plog;
mod acting;
mod activities;
mod addon;
mod agent_doors;
mod agent_link;
mod agent_peek;
mod app;
mod autostart;
mod battery;
mod clock;
mod clock_peek;
mod commands;
mod crowd;
mod demo;
mod dim;
mod dragdrop;
mod events;
mod gfx;
mod glass;
#[cfg(test)]
mod i18n_guard;
mod icons;
mod image_text;
mod island;
mod language;
mod mascot;
mod move_peek;
mod pages;
mod paths;
mod pc;
mod props;
mod rows;
mod saver;
mod scroll_bar;
mod services;
mod settings_window;
mod shell;
mod sim;
mod snip_peek;
mod state;
mod tips;
mod top_bar;
mod tray;
mod typing;
mod ui;
mod window;
mod winfmt;
mod work_line;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

fn main() {
    std::process::exit(entry());
}

fn entry() -> i32 {
    // Un ayudante de IA cuenta un paso, a veces varios por segundo: entra y
    // sale, sin nada de lo de abajo.
    if let Some(code) = agent_link::run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return code;
    }
    // El que se lanza con permiso para el límite de carga hace solo eso.
    if let Some(code) = services::charge::run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return code;
    }
    // Antes de leer los ajustes; el log aún no está abierto. Al desinstalar no
    // se crea nada nuevo.
    let uninstalling = std::env::args().any(|a| a == "--uninstall");
    let imported = if uninstalling { None } else { paths::import_from_notchi() };
    plog::init(paths::log_path());
    if let Some(m) = imported {
        pinfo!("import: {m}");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    pinfo!("Brimsy {} starting (args: {:?})", env!("CARGO_PKG_VERSION"), args);
    addon::remember_launch(&args);
    std::panic::set_hook(Box::new(|info| {
        perror!("panic: {info}");
        services::panels::quiet::give_back_now(true);
    }));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // Antes de que Rusty Files borre la carpeta (D151).
    if notchi_core::addon::Remote::from_args(&args) == notchi_core::addon::Remote::Uninstall {
        return addon::uninstall();
    }
    // El lanzador de Rusty Files solo lanza la versión instalada (D141).
    if let Some(code) = addon::delegate_if_launcher(&args) {
        return code;
    }
    // Instancia única: el mutex vive mientras el proceso. Si ya hay una, se
    // le manda la orden de los argumentos (Abrir abre Ajustes; una versión
    // más nueva la releva; D141).
    let mutex = unsafe { CreateMutexW(None, true, w!("Local\\Brimsy.Island")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let remote = notchi_core::addon::Remote::from_args(&args);
        let leaving = addon::signal_running(remote);
        let takes_over = leaving == Some(true) && remote != notchi_core::addon::Remote::Quit;
        let ours = takes_over && mutex.as_ref().is_ok_and(|m| addon::wait_for_mutex(*m, 8000));
        if !ours {
            pinfo!("another instance is running ({remote:?}, leaving: {leaving:?}); exiting");
            return 0;
        }
        pinfo!("took over from an older version");
    } else if notchi_core::addon::Remote::from_args(&args) == notchi_core::addon::Remote::Quit {
        pinfo!("--quit with nothing running; exiting");
        return 0;
    }
    let _mutex = mutex;
    if let Err(e) = unsafe { OleInitialize(None) } {
        perror!("OleInitialize failed: {e}");
        return 2;
    }
    let code = app::main_entry();
    unsafe { OleUninitialize() };
    pinfo!("Brimsy exiting with code {code}");
    code
}
