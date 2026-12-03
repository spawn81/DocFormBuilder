//! Server di sviluppo: espone sul localhost gli stessi comandi dell'app Tauri,
//! così l'interfaccia si prova nel browser con il motore vero.
//! Uso: dev_server <file.pdf> [porta]
use docbuilder_pdf::export::ExportRequest;
use docbuilder_pdf::session::Session;
use docbuilder_pdf::textedit::Edit;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use tiny_http::{Header, Method, Response, Server};

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn handle(
    session: &Mutex<Session>,
    default_path: &str,
    url: &str,
    body: &Value,
) -> Result<(Vec<u8>, &'static str), String> {
    let json = |v: Vec<u8>| Ok((v, "application/json"));
    match url {
        "/api/open" => {
            let mut s = session.lock().unwrap();
            let merge = body["mergeBorders"].as_bool().unwrap_or(true);
            *s = Session::open(Path::new(default_path), merge)?;
            json(serde_json::to_vec(&s.info()).unwrap())
        }
        "/api/new" => {
            let w = body["width"].as_f64().ok_or("width")?;
            let h = body["height"].as_f64().ok_or("height")?;
            let n = body["pages"].as_u64().ok_or("pages")? as usize;
            let mut s = session.lock().unwrap();
            *s = Session::new_blank(&vec![(w, h); n])?;
            json(serde_json::to_vec(&s.info()).unwrap())
        }
        "/api/bytes" => Ok((
            session.lock().unwrap().bytes.as_ref().clone(),
            "application/pdf",
        )),
        "/api/runs" => {
            let page = body["page"].as_u64().ok_or("page")? as u32;
            json(serde_json::to_vec(&session.lock().unwrap().runs(page)?).unwrap())
        }
        "/api/paths" => {
            let page = body["page"].as_u64().ok_or("page")? as u32;
            json(serde_json::to_vec(&session.lock().unwrap().paths(page)?).unwrap())
        }
        "/api/check" => {
            let edit: Edit =
                serde_json::from_value(body["edit"].clone()).map_err(|e| e.to_string())?;
            let doc = session.lock().unwrap().snapshot();
            json(serde_json::to_vec(&Session::check_text_edit(doc, &edit)).unwrap())
        }
        "/api/preview" | "/api/export" => {
            let r: ExportRequest =
                serde_json::from_value(body["request"].clone()).map_err(|e| e.to_string())?;
            let doc = session.lock().unwrap().snapshot();
            let (bytes, report) = Session::export(doc, &r)?;
            if url == "/api/export" {
                return json(
                    serde_json::to_vec(&json!({ "size": bytes.len(), "textResults": report }))
                        .unwrap(),
                );
            }
            Ok((bytes, "application/pdf"))
        }
        _ => Err("percorso sconosciuto".into()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("percorso del PDF").clone();
    let port = args.get(2).map(String::as_str).unwrap_or("8787");
    let session = Mutex::new(Session::open(Path::new(&path), true).expect("PDF valido"));
    let server = Server::http(format!("127.0.0.1:{port}")).unwrap();
    eprintln!("dev_server su http://127.0.0.1:{port} con {path}");
    for mut req in server.incoming_requests() {
        let cors = [
            header("Access-Control-Allow-Origin", "*"),
            header("Access-Control-Allow-Headers", "content-type"),
            header("Access-Control-Allow-Methods", "GET, POST, OPTIONS"),
        ];
        if *req.method() == Method::Options {
            let mut r = Response::empty(204);
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
            continue;
        }
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let json_body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let url = req.url().to_string();
        let mut resp = match handle(&session, &path, &url, &json_body) {
            Ok((bytes, ct)) => Response::from_data(bytes).with_header(header("Content-Type", ct)),
            Err(e) => Response::from_data(e.into_bytes()).with_status_code(400),
        };
        for h in cors {
            resp.add_header(h);
        }
        let _ = req.respond(resp);
    }
}
