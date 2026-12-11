//! Setup: the steps to a first device. 1 this computer (checks), 2 Darling (one pkexec install, AppImage), 3 iOS
//! (download, or a runtime folder already on disk), 4 pre-translate (starts on its own once 2 and 3 are done),
//! 5 the first device, 6 the app menu entry (AppImage, optional).
use crate::api::{self, Fetch};
use crate::fmt;
use crate::pages::{dialogs, versions};
use crate::poll::use_poll;
use crate::ui::*;
use crate::{go, hub};
use dioxus::prelude::*;
use serde_json::{json, Value};

/// A step: one card, its title (done or to do, its number) on top, its rows under it
#[component]
fn Step(n: u32, #[props(into)] title: String, done: bool, #[props(default)] list: bool, children: Element) -> Element {
    let hid = use_id("step");
    rsx! {
        section { class: "card mb-4", "aria-labelledby": "{hid}",
            h2 { id: "{hid}", class: "flex items-center gap-2 rounded-t-xl border-b bg-zinc-50/70 px-4 py-2.5 text-sm font-semibold dark:bg-zinc-950/30",
                if done { Icon { name: "circle-check", class: "size-4 text-green-600 dark:text-green-500" } } else { Icon { name: "circle", class: "size-4 text-zinc-600 dark:text-zinc-400" } }
                span { class: "tabular-nums text-zinc-600 dark:text-zinc-400", "{n}." }
                "{title}"
                span { class: "sr-only", if done { ", done" } else { ", to do" } }
            }
            if list { ul { class: "divide-y", role: "list", {children} } } else { div { class: "divide-y", {children} } }
        }
    }
}

#[component]
pub fn Setup() -> Element {
    let h = hub();
    let data = use_poll::<Value>(|| Some("/api/hub/setup".into()), 2000);
    let mut checking = use_signal(|| false);
    let mut path = use_signal(String::new);
    let mut desk_msg = use_signal(String::new);
    let mut started = use_signal(|| false);
    let post = move |what: &'static str, body: Value| async move {
        let r = api::post(&format!("/api/hub/setup/{what}"), body).await;
        match &r {
            Ok(v) => if let Some(m) = v["message"].as_str() { toast(m.to_string()) },
            Err(e) => toast_err(e),
        }
        data.reload();
        r.is_ok()
    };
    let Some(v) = data.get() else { return rsx! { Page { PageHeader { title: "设置向导" } Busy { text: "检查中…" } } } };
    let d = &v["darling"];
    let ios = &v["ios"];
    let aot = &v["aot"];
    let ready = d["ready"] == true;
    let present = ios["present"].as_str().map(String::from);
    // pre-translating is part of setup, not a choice: it starts as soon as iOS and Darling are ready
    if ready && present.is_some() && aot["built"] != true && aot["building"] != true && aot["message"].as_str().is_none_or(|m| m.is_empty()) && !started() {
        started.set(true);
        spawn(async move { post("aot", json!({})).await; });
    }
    let checks = v["checks"].as_array().cloned();
    let host_ok = checks.as_ref().is_some_and(|c| c.iter().all(|c| c["level"] != "fail"));
    let devices = v["devices"].as_u64().unwrap_or(0) as usize;
    let fetch: Option<Fetch> = if ios["fetch"].is_null() { None } else { serde_json::from_value(ios["fetch"].clone()).ok() };
    let (build, version) = (ios["build"].as_str().unwrap_or("").to_string(), ios["version"].as_str().unwrap_or("").to_string());
    let (b1, b2, ver1) = (build.clone(), build.clone(), version.clone());
    let progress = &aot["progress"];
    let aot_detail = if aot["built"] == true { "完成".to_string() } else if aot["building"] == true {
        match (progress["chunks_done"].as_u64(), progress["chunks_total"].as_u64()) { (Some(d), Some(t)) if t > 0 => format!("{d} of {t} parts"), _ => "准备中…".into() }
    } else if let Some(m) = aot["message"].as_str().filter(|m| !m.is_empty()) { format!("Stopped: {m}") } else { "Waiting for iOS".into() };
    let desktop = v["desktop"].clone();
    let local = h.hub.read().as_ref().is_some_and(|s| s.local);
    rsx! {
        Page {
            PageHeader { title: "设置向导",
                CheckButton { label: "再次检查", busy: checking(), onclick: move |_| {
                    checking.set(true);
                    spawn(async move {
                        // long enough to be seen, until the server answered and the page read it again
                        let t = gloo_timers::future::TimeoutFuture::new(700);
                        post("recheck", json!({})).await;
                        t.await;
                        data.reload();
                        checking.set(false);
                    });
                } }
            }
            Step { n: 1, title: "此电脑", done: host_ok, list: true,
                match checks {
                    None => rsx! { li { class: "p-4", Busy { text: "检查中…" } } },
                    Some(cs) => rsx! {
                        for c in cs {
                            {
                                let level = c["level"].as_str().unwrap_or("").to_string();
                                let (icon, tone, word) = match level.as_str() { "ok" => ("circle-check", "success", "就绪"), "warn" => ("triangle-exclamation-point", "warning", "可选"), _ => ("circle-exclamation-point", "error", "需要") };
                                rsx! { Row { key: "{c[\"name\"].as_str().unwrap_or(\"\")}", item: true, icon, title: c["name"].as_str().unwrap_or("").to_string(), detail: c["detail"].as_str().unwrap_or("").to_string(),
                                    trailing: rsx! { Badge { tone, tip: c["fix"].as_str().unwrap_or("").to_string(), "{word}" } } } }
                            }
                        }
                    },
                }
            }
            Step { n: 2, title: "安装模拟器主机（Darling）", done: ready,
                Row { icon: "shield-check", title: "Darling", detail: d["detail"].as_str().unwrap_or("").to_string(), tip: d["tip"].as_str().unwrap_or("").to_string(),
                    trailing: (if d["installing"] == true { rsx! { Busy { text: "安装中…" } } } else if d["can_install"] == true && !ready { rsx! {
                        Tip { text: if local { "需要输入一次密码（pkexec）" } else { "仅此机器的浏览器" }, button { class: "btn", r#type: "button", "aria-disabled": "{!local}", onclick: move |_| if local { spawn(async move { post("darling", json!({})).await; }); }, Icon { name: "lock-keyhole" } if d["outdated"] == true { "更新" } else { "安装" } } }
                    } } else if !ready { rsx! {
                        Tip { text: d["tip"].as_str().unwrap_or("").to_string(), button { class: "btn outline sm", r#type: "button", "aria-label": "再次检查 Darling", onclick: move |_| { spawn(async move { post("recheck", json!({})).await; }); }, Icon { name: "refresh-cw" } "再次检查" } }
                    } } else { rsx! {} }),
                    below: (if d["installing"] == true { rsx! { span { class: "text-xs text-zinc-600 dark:text-zinc-400", "{d[\"line\"].as_str().unwrap_or(\"\")}" } } }
                        else if let Some(e) = d["error"].as_str() { rsx! { ErrorLine { text: format!("Didn't install: {e}") } } } else { rsx! {} })
                }
            }
            Step { n: 3, title: "获取 iOS", done: present.is_some(),
                Row { icon: "layers", title: format!("iOS {version}"), tip: if present.is_none() { "Straight from Apple; each computer gets its own copy" } else { "" },
                    detail: match &present { Some(b) => format!("Ready · Build {b}"), None => "8 GB download · 30 GB unpacked".into() },
                    trailing: (if present.is_none() && fetch.is_none() { rsx! {
                        button { class: "btn", r#type: "button", onclick: move |_| { let (b, l) = (b1.clone(), format!("iOS {ver1}")); spawn(async move { versions::fetch_build(b, l).await; data.reload(); }); }, Icon { name: "download" } if ios["partial"].is_null() { "下载" } else { "继续下载" } }
                    } } else { rsx! {} }),
                    below: (if let Some(f) = fetch { rsx! { versions::FetchProgress { f, title: format!("iOS {version}"), oncancel: move |_| { let b = b2.clone(); spawn(async move { versions::cancel_fetch(b).await; data.reload(); }); } } } }
                        else if present.is_none() { rsx! {
                            form { class: "flex flex-wrap items-center gap-2", onsubmit: move |e| { e.prevent_default(); let p = path(); spawn(async move { post("runtime", json!({"path": p})).await; }); },
                                input { class: "input sm min-w-0 flex-1", "aria-label": "运行时文件夹", autocomplete: "off", spellcheck: "false", placeholder: "/path/to/runtimes/ios-27.2-24B8117-arm64…", value: "{path}", oninput: move |e| path.set(e.value()) }
                                Tip { text: "A runtime already on disk, instead of downloading", button { class: "btn outline sm", r#type: "submit", disabled: path().trim().is_empty(), "使用此文件夹" } }
                            }
                        } } else { rsx! {} })
                }
            }
            Step { n: 4, title: "预翻译", done: aot["built"] == true,
                Row { icon: "zap", title: "更快启动", detail: aot_detail, tip: if aot["building"] == true { "Devices already work meanwhile, just slower" } else { "" },
                    trailing: (if aot["building"] == true { rsx! { Busy { text: "翻译中…" } } }
                        else if aot["built"] != true && aot["message"].as_str().is_some_and(|m| !m.is_empty()) { rsx! { button { class: "btn outline sm", r#type: "button", "aria-label": "再次预翻译", onclick: move |_| { spawn(async move { post("aot", json!({})).await; }); }, Icon { name: "refresh-cw" } "重试" } } }
                        else { rsx! {} })
                }
            }
            Step { n: 5, title: "你的第一台设备", done: devices > 0,
                Row { icon: "smartphone", title: "设备", detail: if devices > 0 { format!("{} made", fmt::plural(devices, "device")) } else { "None yet".into() },
                    trailing: (if devices > 0 { rsx! { button { class: "btn", r#type: "button", onclick: move |_| { spawn(async move { if post("done", json!({})).await { go(crate::Route::Devices {}) } }); }, Icon { name: "layout-grid" } "前往设备" } } }
                        else { rsx! { Tip { text: if present.is_none() || !ready { "先执行第 2 和第 3 步" } else { "" }, button { class: "btn", r#type: "button", "aria-haspopup": "dialog", disabled: present.is_none() || !ready, onclick: move |_| dialogs::open("add", None), Icon { name: "plus" } "添加设备" } } } })
                }
            }
            if desktop.is_object() {
                Step { n: 6, title: "在应用菜单中（可选）", done: desktop["state"] == "installed",
                    Row { icon: "app-window", title: "应用菜单", tip: desktop["path"].as_str().unwrap_or("").to_string(),
                        detail: match desktop["state"].as_str() { Some("installed") => "已添加", Some("foreign") => "Another entry is there", _ => "Not added" },
                        trailing: (match desktop["state"].as_str() {
                            Some("installed") => rsx! { button { class: "btn outline sm", r#type: "button", "aria-label": "从应用菜单移除", onclick: move |_| { desk_msg.set(String::new()); spawn(async move { if !post("desktop", json!({"on": false})).await { desk_msg.set("Didn't remove it".into()) } }); }, Icon { name: "trash" } "移除" } },
                            Some("absent") => rsx! { button { class: "btn sm", r#type: "button", "aria-label": "添加到应用菜单", onclick: move |_| { desk_msg.set(String::new()); spawn(async move { if !post("desktop", json!({"on": true})).await { desk_msg.set("Didn't add it".into()) } }); }, Icon { name: "plus" } "添加" } },
                            _ => rsx! {},
                        }),
                        below: (if desk_msg().is_empty() { rsx! {} } else { rsx! { ErrorLine { text: desk_msg() } } })
                    }
                }
            }
            if devices == 0 { button { class: "btn ghost", r#type: "button", onclick: move |_| { spawn(async move { if post("done", json!({})).await { go(crate::Route::Devices {}) } }); }, "暂时跳过设置" } }
        }
    }
}
