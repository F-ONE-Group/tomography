//! `serve`: the board as a local page, scanning again whenever it asks.
//!
//! Only ever binds to loopback. Requests whose Host or Origin isn't local are refused, so a web
//! page open in the same browser can't drive the scanner.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};
use tomography::lang::scan;
use tomography::map::parse_map;
use tomography::project::THEME_NAME;
use tomography::reflect::reflect;

use super::assets::APP;

const MAX_BODY: u64 = 4 * 1024 * 1024;

pub struct Served {
    /// One map file, or a folder of them.
    pub maps: PathBuf,
    pub root: PathBuf,
    /// The project's own colours and fonts, if it has any.
    pub theme: PathBuf,
    /// Facts documents other tools wrote, for files in languages Tomography doesn't read.
    pub facts: Vec<PathBuf>,
}

/// The maps a server offers, by name: one file, or every map in a folder. Read each time, so a new map shows up.
fn find_maps(path: &Path) -> BTreeMap<String, PathBuf> {
    let files: Vec<PathBuf> = if path.is_dir() {
        std::fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|file| file.extension().is_some_and(|ext| ext == "yaml")).collect()
    } else {
        vec![path.to_path_buf()]
    };
    files.into_iter().filter_map(|file| Some((file.file_stem()?.to_string_lossy().into_owned(), file))).collect()
}

type Answer = (u16, Value);

fn api_reflect(body: &Value, served: &Served) -> Answer {
    let name = body["map"].as_str().unwrap_or("");
    let Some(file) = find_maps(&served.maps).remove(name) else { return (404, json!({"error": format!("No map named {name}")})) };
    let shown = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) => return (500, json!({"error": format!("Can't read {shown}: {error}")})),
    };
    let mut arch = match parse_map(&text) {
        Ok(arch) => arch,
        Err(error) => return (422, json!({"error": format!("{shown} is invalid: {}", error.problems.join("; "))})),
    };
    let typed = body["root"].as_str().unwrap_or("").trim();
    if typed.is_empty() {
        return (400, json!({"error": "Provide a path to a codebase"}));
    }
    let root = PathBuf::from(typed);
    if !root.is_dir() {
        return (400, json!({"error": format!("Not a directory: {typed}")}));
    }
    let mut facts = match scan(&root) {
        Ok(facts) => facts,
        Err(error) => return (500, json!({"error": error.to_string()})),
    };
    match super::add_facts(&mut arch, &mut facts, &served.facts) {
        Ok(()) => (200, reflect(&arch, &facts, Some(&root)).document),
        Err(problem) => (422, json!({"error": problem})),
    }
}

fn is_local(request: &Request) -> bool {
    let header = |name: &str| request.headers().iter().find(|header| header.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|header| header.value.as_str().to_string());
    let local = |host: &str| matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1");
    let host = header("Host").unwrap_or_default();
    let name = host.rsplit_once(':').filter(|(_, port)| port.chars().all(|digit| digit.is_ascii_digit())).map_or(host.as_str(), |(name, _)| name);
    if !local(name) {
        return false;
    }
    match header("Origin") {
        None => true,
        Some(origin) => {
            let rest = origin.split_once("://").map_or(origin.as_str(), |(_, rest)| rest);
            let host = rest.split('/').next().unwrap_or("");
            local(host.rsplit_once(':').filter(|(_, port)| port.chars().all(|digit| digit.is_ascii_digit())).map_or(host, |(name, _)| name))
        }
    }
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn respond(request: Request, status: u16, kind: &str, body: Vec<u8>) {
    let header = Header::from_bytes("Content-Type", kind).expect("a fixed header");
    let _ = request.respond(Response::from_data(body).with_status_code(status).with_header(header));
}

fn respond_json(request: Request, (status, payload): Answer) {
    respond(request, status, "application/json", payload.to_string().into_bytes());
}

fn handle(mut request: Request, served: &Served) {
    if !is_local(&request) {
        return respond_json(request, (403, json!({"error": "Only local requests are accepted"})));
    }
    let path = request.url().split('?').next().unwrap_or("/").to_string();
    match (request.method().clone(), path.as_str()) {
        (Method::Get, "/api/maps") => {
            let maps: Vec<String> = find_maps(&served.maps).into_keys().collect();
            respond_json(request, (200, json!({"maps": maps, "root": served.root.to_string_lossy()})))
        }
        (Method::Post, "/api/reflect") => {
            let mut text = String::new();
            if request.body_length().is_some_and(|length| length as u64 > MAX_BODY) || request.as_reader().take(MAX_BODY).read_to_string(&mut text).is_err() {
                return respond_json(request, (413, json!({"error": "Request too large"})));
            }
            let answer = match serde_json::from_str::<Value>(if text.is_empty() { "{}" } else { &text }) {
                Ok(body) if body.is_object() => api_reflect(&body, served),
                Ok(_) => (400, json!({"error": "Expected a JSON object"})),
                Err(error) => (400, json!({"error": format!("Invalid JSON: {error}")})),
            };
            respond_json(request, answer)
        }
        (_, api) if api.starts_with("/api/") => respond_json(request, (404, json!({"error": "Unknown endpoint"}))),
        // A project without a theme of its own gets an empty one, so the page's link to it never fails.
        (Method::Get, "/theme.css") => respond(request, 200, "text/css; charset=utf-8", std::fs::read(&served.theme).unwrap_or_default()),
        (Method::Get, _) => {
            let wanted = path.trim_start_matches('/');
            let (name, body) = APP.iter().find(|(name, _)| *name == wanted).or_else(|| APP.iter().find(|(name, _)| *name == "index.html")).copied().unwrap_or(("", &[]));
            if name.is_empty() {
                return respond_json(request, (404, json!({"error": "This build has no board in it: build the board, then the program again"})));
            }
            respond(request, 200, content_type(name), body.to_vec())
        }
        _ => respond_json(request, (405, json!({"error": "Unsupported method"}))),
    }
}

pub fn run(maps: PathBuf, root: PathBuf, facts: Vec<PathBuf>, port: u16) -> i32 {
    let theme = if maps.is_dir() { maps.join(THEME_NAME) } else { maps.parent().unwrap_or(Path::new("")).join(THEME_NAME) };
    let served = Arc::new(Served { maps, root, theme, facts });
    let server = match Server::http(("127.0.0.1", port)) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("serve: can't listen on port {port}: {error}");
            return 2;
        }
    };
    let port = server.server_addr().to_ip().map_or(port, |address| address.port());
    // The editor's extension reads the address from this line.
    println!("tomography running at http://127.0.0.1:{port}");
    for request in server.incoming_requests() {
        let served = Arc::clone(&served);
        std::thread::spawn(move || handle(request, &served));
    }
    0
}
