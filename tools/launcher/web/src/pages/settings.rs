//! Settings: the hub (appearance, open on start), the Apple Account, updates, limits, remote access (tunnels), this
//! computer (GPU helpers, disk use). The Apple ID and password go to this machine's own server only (core share/hub/account.rs):
//! the section shows only in this machine's browser.
use crate::api;
use crate::fmt;
use crate::hub;
use crate::poll::use_poll;
use crate::ui::*;
use dioxus::prelude::*;
use serde_json::{json, Value};

fn acct_icon(expired: bool) -> &'static str {
    if expired { "user-round" } else { "user-round-check" }
}

pub async fn save_hub(b: Value) {
    if let Err(e) = api::post("/api/hub/settings", b).await {
        toast_err(e);
    }
}

#[component]
pub fn Settings() -> Element {
    let h = hub();
    let data = use_poll::<Value>(|| Some("/api/hub/settings".into()), 2000);
    let save = move |b: Value| { spawn(async move { save_hub(b).await; data.reload(); }); };
    let upd = move |what: &'static str| { spawn(async move {
        if let Err(e) = api::post(&format!("/api/hub/update/{what}"), json!({})).await { toast_err(e) }
        data.reload();
    }); };
    let Some(v) = data.get() else { return rsx! { Page { PageHeader { title: "设置" } Busy { text: "读取中…" } } } };
    let hs = &v["hub"];
    let u = &v["update"];
    // the Apple Account: this machine's browser, or the owner on their tailnet
    let account = h.hub.read().as_ref().is_some_and(|s| s.account || s.local);
    let sizes = v["sizes"].as_array().cloned().unwrap_or_default();
    let max = sizes.iter().filter_map(|s| s["bytes"].as_f64()).fold(1.0, f64::max);
    let free_gb = v["disk"]["free_gb"].as_f64().unwrap_or(0.0);
    let free = if free_gb >= 1000.0 { format!("{:.1} TB", free_gb / 1000.0) } else { format!("{} GB", free_gb.round()) };
    let gpu = v["gpu_helpers"].as_u64().unwrap_or(0);
    let phase = u["phase"].as_str().unwrap_or("").to_string();
    let tag = u["release"]["tag"].as_str().unwrap_or("").to_string();
    let version = u["version"].as_str().unwrap_or("").to_string();
    let supported = u["supported"] == true;
    let vline = match phase.as_str() {
        "checking" => "检查中…".to_string(),
        "up-to-date" => format!("{version} · Up to date"),
        "available" => format!("{tag} available"),
        "downloading" => format!("下载中 {tag}…"),
        "ready" => format!("{tag} ready · Restart to use"),
        _ => version.clone(),
    };
    let measuring = v["measuring"] == true;
    rsx! {
        Page {
            PageHeader { title: "设置" }
            Section { title: "中心",
                FormRow { label: "外观", tip: "跟随系统的浅色或深色设置",
                    Seg { items: seg_items(&[("system", "系统"), ("dark", "深色"), ("light", "浅色")]), value: hs["appearance"].as_str().unwrap_or("system").to_string(), label: "外观", onchange: move |a: String| save(json!({"appearance": a})) }
                }
                FormRow { label: "设备启动时打开", for_id: "set-open", Switch { id: "set-open", checked: hs["open_on_start"] == true, onchange: move |b: bool| save(json!({"open_on_start": b})) } }
            }
            if account { AccountSection {} } else {
                Section { title: "Apple 账户", div { class: "px-4 py-3 text-sm text-zinc-600 dark:text-zinc-400", Tip { text: "Apple ID 登录信息保留在运行 x86Sim 的机器和你的 tailnet 上", "仅此机器的浏览器或你的 tailnet" } } }
            }
            Section { title: "更新",
                FormRow { label: "检查更新", tip: if supported { "At start and every 6 hours" } else { "AppImage only" }, for_id: "set-upd",
                    if !supported { Badge { tone: "secondary", "AppImage only" } }
                    Switch { id: "set-upd", checked: hs["check_updates"] == true, disabled: !supported, onchange: move |b: bool| save(json!({"check_updates": b})) }
                }
                if supported {
                    FormRow { label: "渠道", tip: "Pre-release adds test builds, which may break things",
                        Seg { items: seg_items(&[("stable", "稳定版"), ("pre", "预发布")]), value: u["channel"].as_str().unwrap_or("stable").to_string(), label: "渠道", onchange: move |c: String| save(json!({"channel": c})) }
                    }
                }
                FormRow { label: "版本",
                    span { class: "text-sm text-zinc-600 dark:text-zinc-400", role: "status", "{vline}" }
                    if supported {
                        if phase == "available" { Tip { text: "Replaces this AppImage; devices and data stay", button { class: "btn sm", r#type: "button", onclick: move |_| upd("download"), Icon { name: "download" } "Update to {tag}" } } }
                        else if phase == "ready" { Tip { text: "Restarts x86Sim; running devices keep running", button { class: "btn sm", r#type: "button", onclick: move |_| upd("restart"), Icon { name: "refresh-cw" } "Restart for {tag}" } } }
                        else { Tip { text: "Look for a newer release now", button { class: "btn outline sm", r#type: "button", "aria-label": "立即检查更新", disabled: phase == "checking" || phase == "downloading", onclick: move |_| upd("check"), Icon { name: "refresh-cw" } "立即检查" } } }
                    }
                }
                if phase == "downloading" { div { class: "px-4 pb-3", Bar { value: u["progress"].as_f64(), label: "下载中 {tag}" } } }
                if let Some(e) = u["error"].as_str() { div { class: "px-4 pb-3", ErrorLine { text: e.to_string() } } }
            }
            crate::pages::limits::LimitsSection {}
            crate::pages::share::RemoteAccess {}
            Section { title: "此电脑",
                FormRow { label: "GPU 助手", tip: "Metal on Vulkan (mtlvk); one may serve several devices",
                    span { class: "text-sm text-zinc-600 dark:text-zinc-400", if gpu > 0 { "{gpu} running" } else { "未运行" } }
                }
                FormRow { label: "磁盘使用", tip: v["disk"]["path"].as_str().unwrap_or("").to_string(),
                    span { class: "text-sm tabular-nums text-zinc-600 dark:text-zinc-400", "{free} free" }
                    Tip { text: "每个缓存和设备的大小",
                        button { class: "btn outline sm", r#type: "button", "aria-label": "测量磁盘使用", disabled: measuring, onclick: move |_| { spawn(async move { let _ = api::post("/api/hub/measure", json!({})).await; data.reload(); }); }, Icon { name: "hard-drive" } if measuring { "测量中…" } else { "测量" } }
                    }
                }
                if !sizes.is_empty() {
                    ul { class: "flex flex-col gap-2 px-4 py-3", "aria-label": "磁盘使用",
                        for s in sizes {
                            {
                                let b = s["bytes"].as_f64().unwrap_or(0.0);
                                let w = format!("{:.1}%", (b / max * 100.0).max(1.0));
                                rsx! {
                                    li { key: "{s[\"path\"].as_str().unwrap_or(\"\")}",
                                        Tip { text: s["path"].as_str().unwrap_or("").to_string(), class: "block",
                                            div { class: "grid grid-cols-[minmax(0,1fr)_auto] items-center gap-3 text-xs sm:grid-cols-[minmax(0,10rem)_6.5rem_1fr_4.5rem]",
                                                span { class: "truncate font-medium", "{s[\"name\"].as_str().unwrap_or(\"\")}" }
                                                span { class: "hidden truncate text-zinc-600 sm:block dark:text-zinc-400", "{s[\"what\"].as_str().unwrap_or(\"\")}" }
                                                span { class: "hidden h-1.5 rounded-full bg-zinc-100 sm:block dark:bg-zinc-800", "aria-hidden": "true", span { class: "block h-1.5 rounded-full bg-zinc-900 dark:bg-zinc-50", width: "{w}" } }
                                                span { class: "text-right tabular-nums text-zinc-600 dark:text-zinc-400", "{fmt::gb(b)}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Settings › Apple Account: sign in (Apple ID, password, the two-factor code), the session's state, sign out
#[component]
pub fn AccountSection() -> Element {
    let data = use_poll::<Value>(|| Some("/api/hub/account".into()), 1500);
    let mut id = use_signal(|| None::<String>);
    let mut pw = use_signal(String::new);
    // renewal: keep the password in the keyring (None: as it is now); the form also shows to turn it on
    let mut remember = use_signal(|| None::<bool>);
    let mut want_form = use_signal(|| false);
    // Check pressed: busy at once (the server's own "checking" comes with the next poll), at least a moment
    let mut clicked = use_signal(|| false);
    let mut code = use_signal(String::new);
    let post = move |what: &'static str, body: Value| { spawn(async move {
        match api::post(&format!("/api/hub/account/{what}"), body).await {
            Ok(v) => data.set(v),
            Err(e) => toast_err(e),
        }
    }); };
    // a sign-in that ends well closes itself on the server: say so here
    let mut was_running = use_signal(|| false);
    let v = data.get();
    use_effect(move || {
        let v = data.data.read();
        let running = v.as_ref().is_some_and(|v| v["run"].is_object() && v["run"]["done"].is_null());
        if *was_running.peek() && v.as_ref().is_some_and(|v| v["run"].is_null()) {
            toast_kind("已登录 Apple 账户", "success");
        }
        if *was_running.peek() != running {
            was_running.set(running);
        }
    });
    let Some(v) = v else { return rsx! { Section { title: "Apple 账户", div { class: "p-4", Busy { text: "正在检查 Apple 账户…" } } } } };
    let st = &v["status"];
    let s = if st.is_object() && st["error"].is_null() { Some(st.clone()) } else { None };
    let signed_in = s.as_ref().is_some_and(|s| s["signed_in"] == true);
    let expired = s.as_ref().is_some_and(|s| s["session_ok"] == false);
    let signing_ok = s.as_ref().is_some_and(|s| s["signing_ok"] == true);
    let run = v["run"].clone();
    let busy_run = run.is_object() && run["done"].is_null();
    let renews = s.as_ref().is_some_and(|s| s["renews"] == true);
    let keyring = st["keyring"] == true;
    let renew_error = s.as_ref().and_then(|s| s["renew_error"].as_str()).filter(|e| !e.is_empty()).map(String::from);
    let renew_on = remember().unwrap_or(renews);
    let show_form = (!signed_in || expired || (s.is_some() && !signing_ok) || want_form()) && !busy_run;
    let apple_id = id().unwrap_or_else(|| v["apple_id"].as_str().unwrap_or("").to_string());
    let a2 = apple_id.clone();
    let mut login = move |only: bool| {
        let a = a2.trim().to_string();
        if a.is_empty() || pw().is_empty() { return; }
        let p = pw();
        pw.set(String::new());
        post("login", json!({"apple_id": a, "password": p, "signing": true, "signing_only": only, "remember": remember().unwrap_or(renews)}));
        want_form.set(false);
    };
    let mut l2 = login.clone();
    let prompt = run["waiting"]["code"].clone();
    let choice = run["waiting"]["choice"].clone();
    let len = prompt["length"].as_u64().filter(|n| *n > 0).unwrap_or(6);
    let sent = prompt["sent"].as_str().unwrap_or("").to_string();
    let what = match sent.as_str() { "sms" => format!("Code texted to {}", prompt["sms_to"].as_str().unwrap_or("")), "xtool" => "xtool 登录的验证码".into(), _ => "来自你的 Apple 设备的验证码".into() };
    let phones = prompt["phones"].as_array().cloned().unwrap_or_default();
    let mut verify = move || {
        let c = code().trim().to_string();
        if !c.is_empty() {
            code.set(String::new());
            post("code", json!({"code": c}));
        }
    };
    let mut v2 = verify;
    // what the sign-in is doing, for a screen reader (the visible line changes in place)
    let announce = if prompt.is_object() {
        if prompt["retry"] == true { "验证码错误。".to_string() + &what } else { what.clone() }
    } else if choice.is_object() {
        choice["title"].as_str().unwrap_or("").to_string()
    } else if let Some(e) = run["error"].as_str() {
        e.to_string()
    } else if run.is_object() {
        run["last"].as_str().unwrap_or("正在连接 Apple…").to_string()
    } else {
        String::new()
    };
    let retry = prompt["retry"] == true;
    rsx! {
        Section { title: "Apple 账户",
            actions: rsx! {
                if !signed_in && !run.is_object() && st["error"].is_null() && !st.is_null() {
                    Badge { tone: "secondary", "未登录" }
                }
                Tip { text: "Ask Apple whether the session still works",
                    CheckButton { label: "检查", class: "btn outline sm", aria_label: "Check the Apple Account", busy: clicked() || v["checking"] == true,
                        onclick: move |_| {
                            clicked.set(true);
                            post("check", json!({}));
                            spawn(async move { gloo_timers::future::TimeoutFuture::new(1500).await; clicked.set(false); });
                        }
                    }
                }
            },
            SrOnly { text: announce, live: true }
            if let Some(e) = st["error"].as_str() { div { class: "px-4 py-3", ErrorLine { text: e.to_string() } } }
            if let Some(s) = s.clone().filter(|_| signed_in) {
                Row { icon: acct_icon(s["expired"] == true), title: s["apple_id"].as_str().unwrap_or("").to_string(),
                    detail: format!("Signed in {}{}", s["signed_in_on"].as_str().unwrap_or(""), if expired && s["expired"] != true { " · Not working" } else { "" }),
                    tip: if s["store"] == "keyring" { "保存在 Secret Service 钥匙串中" } else { "Kept in a 0600 file in ~/.config/x86sim" },
                    trailing: rsx! {
                        if s["expired"] == true { Badge { tone: "warning", "已过期" } }
                        Tip { text: "Forgets the session; xtool's sign-in stays", button { class: "btn outline sm", r#type: "button", onclick: move |_| post("logout", json!({})), "退出登录" } }
                    }
                }
                Row { icon: "download", title: "开发者下载",
                    trailing: rsx! { Badge { tone: if s["downloads"] == "ok" { "success" } else { "warning" }, tip: if s["downloads"] == "ok" { String::new() } else { s["downloads"].as_str().unwrap_or("").to_string() }, if s["downloads"] == "ok" { "就绪" } else if s["expired"] == true { "已过期" } else { "检查" } } }
                }
                Row { icon: "hammer", title: "Signing (xtool)", detail: s["signing_line"].as_str().unwrap_or("").to_string(), tip: s["signing"].as_str().unwrap_or("").to_string(),
                    trailing: rsx! { Badge { tone: if signing_ok { "success" } else { "warning" }, if signing_ok { "就绪" } else { "已关闭" } } }
                }
                Row { icon: "clock", title: "续期",
                    tip: if renews { "密码保存在 Secret Service 钥匙串中：当 Apple 结束会话（大约每天）时，中心会再次登录。此设备的信任到期后需要再次输入双重认证代码" } else { "Apple ends sign-ins after about a day · On its own: keeps the password in the Secret Service keyring and signs in again" },
                    detail: match (renews, s["trusted_until"].as_str().filter(|t| !t.is_empty())) {
                        (true, Some(t)) => format!("On its own · No code until {t}"),
                        (true, None) => "On its own · Needs a sign-in with a code".into(),
                        (false, Some(t)) => format!("By hand · No code until {t}"),
                        (false, None) => "By hand · Password and code".into(),
                    },
                    trailing: rsx! {
                        Tip { text: if keyring { "" } else { "需要 Secret Service 钥匙串" },
                            Switch { checked: renews || want_form(), label: "续期", disabled: !keyring,
                                onchange: move |on: bool| if on { remember.set(Some(true)); want_form.set(true) } else { remember.set(Some(false)); want_form.set(false); post("renew", json!({"on": false})) } }
                        }
                    },
                    below: (if let Some(e) = renew_error.clone() { rsx! { ErrorLine { text: format!("Renewal: {e}") } } } else { rsx! {} })
                }
            } else if st.is_null() { div { class: "px-4 py-3", Busy { text: "正在检查 Apple 账户…" } } }
            if run.is_object() {
                Row { icon: "log-in", title: "登录中", detail: run["last"].as_str().unwrap_or("正在连接 Apple…").to_string(),
                    trailing: (if !run["done"].is_null() { rsx! { button { class: "btn outline xs", r#type: "button", "aria-label": "Close the sign-in", onclick: move |_| post("dismiss", json!({})), "关闭" } } } else { rsx! {} }),
                    below: (if prompt.is_object() {
                        rsx! {
                            div { class: "flex flex-col gap-2.5 rounded-lg border bg-zinc-50/80 p-3 dark:bg-zinc-950/50",
                                if retry { span { id: "验证码错误", class: "text-xs font-medium text-red-700 dark:text-red-400", "验证码错误" } }
                                label { id: "什么是验证码", r#for: "acct-code", class: "text-xs font-medium text-zinc-700 dark:text-zinc-300", "{what}" }
                                div { class: "flex flex-wrap items-center gap-2",
                                    input { id: "acct-code", class: "input w-44 text-center font-mono text-base tracking-[0.4em]", inputmode: "numeric", autocomplete: "一次性验证码", maxlength: "{len}", placeholder: "{\"0\".repeat(len as usize)}", autofocus: true,
                                        "aria-invalid": "{retry}", "aria-describedby": if retry { Some("验证码错误") } else { None },
                                        value: "{code}",
                                        oninput: move |e| { let c: String = e.value().chars().filter(|c| c.is_ascii_digit()).collect(); let full = c.len() as u64 == len; code.set(c); if full { v2() } },
                                        onkeydown: move |e| if e.key() == Key::Enter { verify() } }
                                    button { class: "btn sm", r#type: "button", disabled: code().trim().is_empty(), onclick: move |_| { let c = code().trim().to_string(); code.set(String::new()); post("code", json!({"code": c})); }, "验证" }
                                }
                                if sent != "xtool" && !phones.is_empty() {
                                    div { class: "flex flex-wrap items-center gap-2 text-xs text-zinc-600 dark:text-zinc-400", role: "group", "aria-label": "将验证码发送到", "发送验证码到"
                                        for ph in phones { { let pid = ph["id"].as_u64().unwrap_or(0); let num = ph["number"].as_str().unwrap_or("").to_string(); rsx! { button { key: "{pid}", class: "btn outline xs", r#type: "button", "aria-label": "将验证码发送到 {num}", onclick: move |_| post("code", json!({"sms": pid})), "{num}" } } } }
                                    }
                                }
                            }
                        }
                    } else if choice.is_object() {
                        rsx! {
                            div { class: "flex flex-col gap-2 rounded-lg border bg-zinc-50/80 p-3 dark:bg-zinc-950/50",
                                span { class: "text-xs font-medium text-zinc-700 dark:text-zinc-300", "{choice[\"title\"].as_str().unwrap_or(\"\")}" }
                                div { class: "flex flex-wrap gap-2", role: "group", "aria-label": "{choice[\"title\"].as_str().unwrap_or(\"\")}",
                                    for (i, o) in choice["options"].as_array().cloned().unwrap_or_default().into_iter().enumerate() { button { key: "{i}", class: "btn outline sm", r#type: "button", onclick: move |_| post("choice", json!({"i": i})), "{o.as_str().unwrap_or(\"\")}" } }
                                }
                            }
                        }
                    } else if run["done"].is_null() { rsx! { Bar { value: None, label: "登录中" } } }
                    else if let Some(e) = run["error"].as_str() { rsx! { ErrorLine { text: e.to_string() } } }
                    else { rsx! {} })
                }
            }
            // the device-signing sign-in (xtool) always comes with it
            if show_form {
                form { id: "acct-form", "aria-label": "Apple 账户登录", class: "divide-y", autocomplete: "on", onsubmit: move |e| { e.prevent_default(); login(false) },
                    div { class: "grid grid-cols-1 gap-4 p-4 sm:grid-cols-2",
                        FormField { label: "Apple ID", tip: "任意免费 Apple ID", for_id: "acct-id",
                            input { id: "acct-id", class: "input", r#type: "email", name: "username", spellcheck: "false", required: true, autocomplete: "username", placeholder: "you@example.com", value: "{apple_id}", oninput: move |e| id.set(Some(e.value())) }
                        }
                        FormField { label: "密码", tip: "Sent only to this machine's x86Sim, which turns it into Apple's SRP proof; never stored or logged", for_id: "acct-pw",
                            input { id: "acct-pw", class: "input", r#type: "password", required: true, name: "password", autocomplete: "当前密码", value: "{pw}", oninput: move |e| pw.set(e.value()) }
                        }
                    }
                    FormRow { label: "自动续期", for_id: "acct-renew",
                        tip: if keyring { "Keeps the password in the Secret Service keyring and signs in again when Apple ends the session (about daily) · Off: the password is never stored" } else { "需要 Secret Service 钥匙串（密码不会写入文件）" },
                        if !st.is_null() && !keyring { Badge { tone: "secondary", "需要钥匙串" } }
                        Switch { id: "acct-renew", checked: renew_on, disabled: !keyring, onchange: move |b| remember.set(Some(b)) }
                    }
                    CardFooter {
                        if signed_in && !expired { button { class: "btn outline sm", r#type: "button", disabled: pw().is_empty() || apple_id.trim().is_empty(), onclick: move |_| l2(true), "仅登录 xtool" } }
                        button { class: "btn sm", r#type: "submit", disabled: pw().is_empty() || apple_id.trim().is_empty(), Icon { name: "log-in" } if expired { "重新登录" } else { "登录" } }
                    }
                }
            }
        }
    }
}
