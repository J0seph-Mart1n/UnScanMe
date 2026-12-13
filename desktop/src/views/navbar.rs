use crate::{
    settings::Settings,
    views::{ConvertState, Status},
    Route,
};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

const NAVBAR_CSS: Asset = asset!("/assets/styling/navbar.css");

#[component]
pub fn Navbar() -> Element {
    let mut settings = use_context::<Signal<Settings>>();
    let state = use_context::<ConvertState>();
    let mut is_maximized = use_signal(|| dioxus::desktop::window().is_maximized());
    let busy = matches!((state.status)(), Status::Busy(_) | Status::Downloading(_));
    let provider = settings.read().provider;
    let is_cloud = provider.is_cloud();
    let target_cloud = settings.read().preferred_cloud_provider();
    let model = settings.read().active_model().to_string();
    let badge_label = if is_cloud {
        provider.short_label().to_uppercase()
    } else {
        "LOCAL AI".to_string()
    };
    let pill_label = if is_cloud {
        format!("{} · {}", provider.short_label(), model)
    } else {
        model
    };

    let start_drag = move |evt: MouseEvent| {
        if evt.trigger_button() == Some(MouseButton::Primary) {
            dioxus::desktop::window().drag();
        }
    };

    let toggle_max = move |_| {
        let win = dioxus::desktop::window();
        win.toggle_maximized();
        is_maximized.set(win.is_maximized());
    };

    rsx! {
        document::Link { rel: "stylesheet", href: NAVBAR_CSS }

        nav {
            id: "navbar",
            aria_label: "Main navigation and window controls",
            onmousedown: start_drag,
            ondoubleclick: toggle_max,

            div { class: "nav-brand",
                span { class: "nav-emblem", aria_hidden: "true",
                    svg {
                        width: "15",
                        height: "15",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        path { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }
                        polyline { points: "14 2 14 8 20 8" }
                        line { x1: "9", y1: "15", x2: "15", y2: "15" }
                    }
                }
                span { "UnScanMe" }
                span { class: "nav-badge", "{badge_label}" }
            }

            div {
                class: "nav-tabs",
                onmousedown: move |evt| evt.stop_propagation(),
                ondoubleclick: move |evt| evt.stop_propagation(),
                Link { to: Route::Convert {}, active_class: "active", "Workbench" }
                Link { to: Route::SettingsPage {}, active_class: "active", "Settings" }
            }

            div { class: "nav-right",
                div {
                    class: "nav-status",
                    onmousedown: move |evt| evt.stop_propagation(),
                    ondoubleclick: move |evt| evt.stop_propagation(),
                    div { class: "exec-switch", role: "group", aria_label: "AI execution mode",
                        button {
                            class: if !is_cloud { "exec-switch-btn active" } else { "exec-switch-btn" },
                            aria_pressed: "{!is_cloud}",
                            disabled: busy,
                            title: "Run locally using Ollama",
                            onclick: move |_| {
                                settings.write().switch_execution_mode(false);
                                let _ = settings.read().save();
                            },
                            "Ollama"
                        }
                        button {
                            class: if is_cloud { "exec-switch-btn active" } else { "exec-switch-btn" },
                            aria_pressed: "{is_cloud}",
                            disabled: busy,
                            title: "Run faster using {target_cloud} API key",
                            onclick: move |_| {
                                settings.write().switch_execution_mode(true);
                                let _ = settings.read().save();
                            },
                            "API Key"
                        }
                    }
                    Link {
                        to: Route::SettingsPage {},
                        class: "nav-model-pill",
                        title: "Click to change AI provider, API key, or model",
                        span { class: "nav-dot", aria_hidden: "true" }
                        "{pill_label}"
                    }
                }

                span { class: "nav-sep", aria_hidden: "true" }

                div {
                    class: "win-controls",
                    role: "group",
                    aria_label: "Window controls",
                    onmousedown: move |evt| evt.stop_propagation(),
                    ondoubleclick: move |evt| evt.stop_propagation(),
                    button {
                        class: "win-btn",
                        title: "Minimize",
                        aria_label: "Minimize window",
                        onclick: move |_| dioxus::desktop::window().set_minimized(true),
                        svg {
                            width: "13",
                            height: "13",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            stroke_linecap: "round",
                            line { x1: "5", y1: "12", x2: "19", y2: "12" }
                        }
                    }
                    button {
                        class: "win-btn",
                        title: if is_maximized() { "Restore" } else { "Maximize" },
                        aria_label: if is_maximized() { "Restore window" } else { "Maximize window" },
                        onclick: toggle_max,
                        if is_maximized() {
                            svg {
                                width: "12",
                                height: "12",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                rect { x: "4", y: "8", width: "12", height: "12", rx: "2" }
                                path { d: "M8 8V6a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2" }
                            }
                        } else {
                            svg {
                                width: "12",
                                height: "12",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                rect { x: "4", y: "4", width: "16", height: "16", rx: "2" }
                            }
                        }
                    }
                    button {
                        class: "win-btn win-btn-close",
                        title: "Close",
                        aria_label: "Close window",
                        onclick: move |_| dioxus::desktop::window().close(),
                        svg {
                            width: "13",
                            height: "13",
                            view_box: "0 0 24 24",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            stroke_linecap: "round",
                            line { x1: "6", y1: "6", x2: "18", y2: "18" }
                            line { x1: "18", y1: "6", x2: "6", y2: "18" }
                        }
                    }
                }
            }
        }

        main { id: "content", Outlet::<Route> {} }
    }
}
