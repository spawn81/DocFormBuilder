//! Server di sviluppo: espone sul localhost gli stessi comandi dell'app Tauri,
//! così l'interfaccia si prova nel browser con il motore vero.
//! Uso: dev_server <file.pdf> [porta]
use docbuilder_pdf::export::ExportRequest;
use docbuilder_pdf::session::Session;
use docbuilder_pdf::textedit::Edit;
use serde_json::{Value, json};
use std::path::Path;
use tiny_http::{Header, Method, Response, Server};

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("percorso del PDF");
    let port = args.get(2).map(String::as_str).unwrap_or("8787");
    let session = Session::open(Path::new(path)).expect("PDF valido");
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
        let result: Result<(Vec<u8>, &str), String> = (|| match url.as_str() {
            "/api/open" => Ok((
                serde_json::to_vec(&session.info()).unwrap(),
                "application/json",
            )),
            "/api/bytes" => Ok((session.bytes.as_ref().clone(), "application/pdf")),
            "/api/runs" => {
                let page = json_body["page"].as_u64().ok_or("page")? as u32;
                Ok((
                    serde_json::to_vec(&session.runs(page)?).unwrap(),
                    "application/json",
                ))
            }
            "/api/check" => {
                let edit: Edit =
                    serde_json::from_value(json_body["edit"].clone()).map_err(|e| e.to_string())?;
                Ok((
                    serde_json::to_vec(&Session::check_text_edit(session.snapshot(), &edit))
                        .unwrap(),
                    "application/json",
                ))
            }
            "/api/preview" | "/api/export" => {
                let r: ExportRequest = serde_json::from_value(json_body["request"].clone())
                    .map_err(|e| e.to_string())?;
                let (bytes, report) = Session::export(session.snapshot(), &r)?;
                if url == "/api/export" {
                    return Ok((
                        serde_json::to_vec(&json!({ "size": bytes.len(), "textResults": report }))
                            .unwrap(),
                        "application/json",
                    ));
                }
                Ok((bytes, "application/pdf"))
            }
            _ => Err("percorso sconosciuto".into()),
        })();
        let resp = match result {
            Ok((bytes, ct)) => Response::from_data(bytes).with_header(header("Content-Type", ct)),
            Err(e) => Response::from_data(e.into_bytes()).with_status_code(400),
        };
        let mut resp = resp;
        for h in cors {
            resp.add_header(h);
        }
        let _ = req.respond(resp);
    }
}
