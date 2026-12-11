use std::thread;

use desktop_github::{OAuthApplication, PROTOCOL_LAUNCHER_ARGUMENT, protocol_launch_url};
use desktop_state::SignInStore;
use desktop_win::{
    single_instance::{InstanceListener, InstancePipe, InstanceRole, claim, send_to_primary},
    url_protocol::register_url_protocol,
};
use gpui_kit::App;

const ARGUMENT_SEPARATOR: char = '\0';

#[cfg(debug_assertions)]
const CHANNEL: &str = "dev";

#[cfg(not(debug_assertions))]
const CHANNEL: &str = "release";

pub(crate) enum Startup {
    Primary(Option<InstanceListener>),
    Forwarded,
}

fn pipe() -> InstancePipe {
    let user = std::env::var("USERNAME").unwrap_or_default();
    InstancePipe::new(&format!("github-desktop-native-{CHANNEL}-{user}"))
}

fn launch_arguments() -> Vec<String> {
    std::env::args().skip(1).collect()
}

pub(crate) fn start() -> Startup {
    let pipe = pipe();
    match claim(&pipe) {
        Ok(InstanceRole::Primary(listener)) => Startup::Primary(Some(listener)),
        Ok(InstanceRole::Secondary) => {
            let message = launch_arguments().join(&ARGUMENT_SEPARATOR.to_string());
            if let Err(error) = send_to_primary(&pipe, message.as_bytes()) {
                log::error!("cannot forward the launch to the running instance: {error}");
            }
            Startup::Forwarded
        }
        Err(error) => {
            log::error!("cannot claim the single instance: {error}");
            Startup::Primary(None)
        }
    }
}

pub(crate) fn register_protocol() {
    let protocol = OAuthApplication::current().callback_protocol();
    let registered = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|executable| {
            register_url_protocol(protocol, &executable, &[PROTOCOL_LAUNCHER_ARGUMENT])
                .map_err(|error| error.to_string())
        });
    if let Err(error) = registered {
        log::error!("cannot register the {protocol} protocol: {error}");
    }
}

fn handle_arguments(arguments: &[String], cx: &mut App) {
    let protocol = OAuthApplication::current().callback_protocol();
    if let Some(url) = protocol_launch_url(arguments, &[protocol]) {
        SignInStore::handle_app_url(&url, cx);
    }
}

pub(crate) fn handle_launch_arguments(cx: &mut App) {
    handle_arguments(&launch_arguments(), cx);
}

fn activate(cx: &mut App) {
    cx.activate(true);
    for window in cx.windows() {
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
    }
}

pub(crate) fn listen(mut listener: InstanceListener, cx: &App) {
    let (sender, receiver) = async_channel::unbounded::<Vec<u8>>();
    let spawned = thread::Builder::new()
        .name("single-instance".to_owned())
        .spawn(move || {
            loop {
                match listener.accept() {
                    Ok(message) => {
                        if sender.send_blocking(message).is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        log::error!("cannot receive a launch from another instance: {error}");
                        return;
                    }
                }
            }
        });
    if let Err(error) = spawned {
        log::error!("cannot listen for other instances: {error}");
        return;
    }
    cx.spawn(async move |cx| {
        while let Ok(message) = receiver.recv().await {
            let text = String::from_utf8_lossy(&message);
            let arguments: Vec<String> = text
                .split(ARGUMENT_SEPARATOR)
                .filter(|argument| !argument.is_empty())
                .map(str::to_owned)
                .collect();
            cx.update(|cx| {
                activate(cx);
                handle_arguments(&arguments, cx);
            });
        }
    })
    .detach();
}
