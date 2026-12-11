//! Connect an agent: the owner's consent to an MCP client that signs in with OAuth (claude.ai, ChatGPT ...; core
//! share/mcphttp/oauth.rs). The client, where it returns to and what it asks for; the owner picks what it may do
//! (devices only, optionally one device, or everything), for how long, and allows or denies. The answer sends this
//! tab back to the client.
use crate::api;
use crate::hub;
use crate::ui::*;
use dioxus::prelude::*;
use serde_json::{json, Value};

#[component]
pub fn Consent(id: String) -> Element {
    let h = hub();
    let id2 = id.clone();
    let req = use_resource(move || {
        let id = id2.clone();
        async move { api::get_json(&format!("/oauth/request/{id}")).await }
    });
    let mut scope = use_signal(|| None::<String>);
    let mut dev = use_signal(String::new);
    let mut ttl = use_signal(|| "604800".to_string());
    let mut busy = use_signal(|| false);
    let mut err = use_signal(String::new);
    let answer = move |approve: bool| {
        let id = id.clone();
        spawn(async move {
            busy.set(true);
            let sc = scope().unwrap_or_else(|| "mcp:devices".into());
            let body = json!({"id": id, "scope": sc, "phone": if sc == "mcp:devices" && !dev().is_empty() { Value::String(dev()) } else { Value::Null }, "ttl_s": ttl().parse::<u64>().unwrap_or(604800)});
            match api::post(if approve { "/oauth/approve" } else { "/oauth/deny" }, body).await {
                Ok(v) => {
                    if let Some(to) = v["redirect"].as_str() {
                        let _ = api::window().location().set_href(to);
                    }
                }
                Err(e) => {
                    err.set(e.message.clone());
                    busy.set(false);
                }
            }
        });
    };
    let answer2 = answer.clone();
    let phones = h.phones.read().clone();
    let r = req.read();
    let body = match &*r {
        None => rsx! { PageHeader { title: "连接代理" } Busy { text: "读取中…" } },
        Some(Err(e)) => rsx! {
            PageHeader { title: "连接代理" }
            ErrorLine { text: if e.status == 404 { "此请求已过期或已响应".to_string() } else { e.message.clone() } }
        },
        Some(Ok(v)) => {
            let client = v["client"].as_str().unwrap_or("MCP 客户端").to_string();
            let asked = v["scope"].as_str().unwrap_or("mcp:devices").to_string();
            let sc = scope().unwrap_or_else(|| asked.clone());
            let mut items = vec![PickItem::new("", "每台设备")];
            items.extend(phones.iter().map(|p| PickItem::new(p.id.clone(), p.name.clone())));
            rsx! {
                PageHeader { title: "Connect {client}" }
                Section { title: "请求",
                    Facts { class: "px-4 py-3",
                        KV { k: "客户端", v: client.clone() }
                        KV { k: "返回到", v: v["redirect"].as_str().unwrap_or("").to_string(), mono: true }
                        KV { k: "Asks for", v: if asked == "mcp" { "全部" } else { "Devices only" } }
                    }
                }
                Section { title: "访问",
                    FormRow { label: "Scope", tip: "Devices only: device and app tools, no builds, debugger, sharing or this computer's files. Everything: every tool, as you.",
                        Seg { items: seg_items(&[("mcp:devices", "Devices only"), ("mcp", "全部")]), value: sc.clone(), label: "Scope", disabled: busy(), onchange: move |v| scope.set(Some(v)) }
                    }
                    if sc == "mcp:devices" {
                        FormRow { label: "设备", for_id: "oauth-dev",
                            Pick { id: "oauth-dev", items, value: dev(), disabled: busy(), class: "min-w-44", onchange: move |v| dev.set(v) }
                        }
                    }
                    FormRow { label: "到期", for_id: "oauth-ttl",
                        Pick { id: "oauth-ttl", items: [("86400", "1 天后"), ("604800", "1 周后"), ("2592000", "30 天后")].iter().map(|(v, l)| PickItem::new(*v, *l)).collect(), value: ttl(), disabled: busy(), class: "min-w-44", onchange: move |v| ttl.set(v) }
                    }
                    if !err().is_empty() { div { class: "px-4 py-3", ErrorLine { text: err() } } }
                    CardFooter {
                        button { class: "btn outline", r#type: "button", disabled: busy(), onclick: move |_| answer2(false), "拒绝" }
                        button { class: "btn", r#type: "button", disabled: busy(), "aria-busy": "{busy()}", onclick: move |_| answer(true), Icon { name: "check" } "Allow {client}" }
                    }
                }
            }
        }
    };
    rsx! {
        document::Title { "Connect an agent · x86Sim" }
        Page { {body} }
    }
}

/// The owner's sign-in where a page has no token (a link without one, an agent's consent opened on another computer):
/// the owner token, then this page again with it (the server keeps it in a cookie)
#[component]
pub fn SignIn() -> Element {
    let mut tok = use_signal(String::new);
    let fid = use_id("signin");
    rsx! {
        form { class: "mt-4 flex flex-wrap items-center justify-center gap-2",
            onsubmit: move |e| {
                e.prevent_default();
                let t = tok().trim().to_string();
                if t.is_empty() {
                    return;
                }
                let w = api::window();
                let hash = w.location().hash().unwrap_or_default();
                let _ = w.location().set_href(&format!("/?t={}{hash}", api::enc(&t)));
            },
            label { class: "sr-only", r#for: "{fid}", "所有者令牌" }
            input { id: "{fid}", class: "input w-64", r#type: "password", autocomplete: "当前密码", placeholder: "所有者令牌", value: "{tok}", oninput: move |e| tok.set(e.value()) }
            button { class: "btn", r#type: "submit", Icon { name: "log-in" } "登录" }
        }
    }
}
