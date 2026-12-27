use std::fs;

fn main() {
    let cfg_path = r"C:\Users\Александр\Documents\AtlasClientRust\dist\atlas_config.json";
    let text = fs::read_to_string(cfg_path).expect("config");
    let text = text.trim_start_matches('\u{feff}');
    let v: serde_json::Value = serde_json::from_str(text).expect("json");
    let token = v.get("apiToken").and_then(|x| x.as_str()).unwrap_or("");
    let url = v
        .get("serverUrl")
        .and_then(|x| x.as_str())
        .unwrap_or("https://ctos-1.tail0b8358.ts.net");
    let body = serde_json::json!({"message": "Скажи привет одним словом", "images": []}).to_string();
    let agent = ureq::AgentBuilder::new().build();
    let resp = agent
        .post(&format!("{}/chat", url.trim_end_matches('/')))
        .set("Content-Type", "application/json")
        .set("Authorization", &format!("Bearer {}", token))
        .send_string(&body);
    match resp {
        Ok(r) => println!("OK {}: {}", r.status(), r.into_string().unwrap_or_default()),
        Err(e) => println!("ERR: {e:?}"),
    }
}
