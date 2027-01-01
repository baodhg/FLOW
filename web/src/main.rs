use std::error::Error;
use std::io::{BufRead, Write, stdin, stdout};
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use flow_desk::MenuBarItems;
use flow_desk::companion;
use flow_desk::window::{Confirmation, MAIN, ask_to_save};
use flow_web::door::Door;
use flow_web::outbox::Outbox;
use flow_web::page::{DeskPage, come_forward, context, in_browser, policy, step_back};
use flow_web::server::Server;
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, WindowEvent, Wry};

const PATIENCE: Duration = Duration::from_secs(5);
const STALL: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Order {
    Session(String),
    Code(String),
    Page(Value),
}

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    companion::run(&arguments).unwrap_or_else(|| {
        let [ui, port, folder @ ..] = arguments.as_slice() else {
            return companion::finish(Err("expected a page folder and a port"));
        };
        let port = port.to_str().and_then(|port| port.parse().ok());
        companion::finish(match port {
            Some(port) => run(PathBuf::from(ui), port, folder.first().map(PathBuf::from)),
            None => Err("the port must be a number".into()),
        })
    })
}

fn run(ui: PathBuf, port: u16, folder: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let mut first = String::new();
    stdin().lock().read_line(&mut first)?;
    let Order::Session(session) = serde_json::from_str(&first)? else {
        return Err("the first order must carry the session".into());
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let address = listener.local_addr()?.to_string();
    let mut context = context::<Wry>();
    let policy = policy(&mut context).ok_or("Desk has no content policy")?;
    let outbox = Arc::new(Outbox::default());
    let sent = Arc::clone(&outbox);
    let builder = in_browser(tauri::Builder::default())
        .channel_interceptor(move |page, channel, index, body| {
            let is_main = page.label() == MAIN;
            if is_main {
                sent.message(channel.0, index, body);
            }
            is_main
        })
        .on_window_event(|window, event| {
            if let (MAIN, WindowEvent::CloseRequested { api, .. }) = (window.label(), event) {
                api.prevent_close();
                let _ = window.hide();
            }
        });
    let confirmation = Confirmation::by(|app, review| {
        come_forward(app);
        let is_agreed = ask_to_save(app, review);
        step_back(app);
        is_agreed
    });
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(false);
    #[cfg_attr(not(target_os = "macos"), expect(unused_mut))]
    let mut app = flow_desk::assemble(builder, context, folder, confirmation)?;
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let door = Arc::new(Door::new(address, session));
    let server = Server {
        core: DeskPage {
            app: app.handle().clone(),
            outbox: Arc::clone(&outbox),
        },
        door: Arc::clone(&door),
        outbox: Arc::clone(&outbox),
        ui,
        policy,
        patience: PATIENCE,
        stall: STALL,
    };
    thread::spawn(move || server.serve(listener));
    let handle = app.handle().clone();
    thread::spawn(move || follow_orders(&handle, &door, &outbox));
    writeln!(stdout(), "ready")?;
    flow_desk::start(app, MenuBarItems::Hidden);
    Ok(())
}

fn follow_orders(app: &AppHandle<Wry>, door: &Door, outbox: &Outbox) {
    for line in stdin().lock().lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(Order::Code(code)) => door.expect(code),
            Ok(Order::Page(event)) => outbox.tell(&event),
            Ok(Order::Session(_)) => eprintln!("the session cannot change while FLOW runs"),
            Err(error) => eprintln!("cannot read an order: {error}"),
        }
    }
    app.exit(0);
}
