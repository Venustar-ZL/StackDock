use serde_json::{json, Value};
use stackdock_lib::{db::Database, secrets::InMemorySecretStore, state::AppState};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

// Stopping a service on Windows launches the current executable again to send Ctrl+C. The standard
// test harness would run every test in that copy, which stops a service again, and so on.
fn main() {
    #[cfg(windows)]
    stackdock_lib::console_ctrl::run_helper_if_requested();
    mcp_stdio_permissions_and_process_lifecycle();
    println!("mcp_stdio_permissions_and_process_lifecycle ... ok");
}

fn adapter(data: &Path) -> Child {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stackdock"));
    // Debug builds are console programs and would open a terminal window each time.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    cmd.env("STACKDOCK_DATA_DIR", data)
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

// Use the packaged entry point and real IPC, without launching a WebView,
// accessing the user's keychain or changing their configuration.
fn mcp_stdio_permissions_and_process_lifecycle() {
    // Socket paths are limited to about 100 bytes.
    #[cfg(unix)]
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    #[cfg(windows)]
    let dir = tempfile::Builder::new().prefix("数据 ").tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let state = AppState::with_parts(
        db.clone(),
        Arc::new(InMemorySecretStore::new()),
        dir.path().into(),
    );
    let rpc = |method: &str, params: Value| {
        let mut child = adapter(dir.path());
        let request = json!({"jsonrpc":"2.0","id":3,"method":method,"params":params});
        writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let response: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(response["id"], 3);
        response["result"].clone()
    };
    let call = |name: &str, args: Value| {
        let res = rpc("tools/call", json!({"name":name,"arguments":args}));
        let text = res["content"][0]["text"].as_str().unwrap();
        if res["isError"] == true {
            Err(text.to_owned())
        } else {
            Ok(serde_json::from_str::<Value>(text).unwrap())
        }
    };
    assert_eq!(
        rpc("initialize", json!({"protocolVersion":"2025-06-18"}))["protocolVersion"],
        "2025-06-18"
    );
    assert_eq!(
        rpc("tools/list", json!({}))["tools"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    assert!(call("list_projects", json!({})).is_err());
    state.mcp.configure(&state, true).unwrap();
    assert_eq!(call("list_projects", json!({})).unwrap(), json!([]));

    // Services are registered in the app; clients can neither add nor edit them.
    let project = db
        .create_project(
            serde_json::from_value(json!({"name":"验证","root_dir":dir.path()})).unwrap(),
        )
        .unwrap();
    let command = if cfg!(windows) {
        "echo \u{1b}[32mREADY\u{1b}[0m& ping -n 60 127.0.0.1 >NUL"
    } else {
        "printf '\\033[32mREADY\\033[0m\\n'; exec sleep 60"
    };
    let add = |name: &str, port: Option<u16>| {
        let input = json!({"project_id":project.id,"name":name,"kind":"custom",
            "root_dir":dir.path(),"expected_port":port,
            "command":command});
        db.create_service(serde_json::from_value(input).unwrap())
            .unwrap()
    };
    let demo = add("demo", None);
    let service = json!({"service_id":demo.id});
    let edit = json!({"service_id":demo.id,"command":"env"});
    assert!(call("update_service", edit).is_err());
    let listed = call("list_services", json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(listed[0].get("command").is_none() && listed[0].get("env_json").is_none());

    assert!(call("start_service", service.clone()).is_err());
    assert_eq!(
        call("get_status", service.clone()).unwrap()["status"],
        "stopped"
    );
    db.set_setting("mcp_control", "true").unwrap();
    let first = call("start_service", service.clone()).unwrap();
    assert!(first["pid"].is_number());
    assert!(call("start_service", service.clone()).is_err());
    let mut query = service.clone();
    query["query"] = json!("ready");
    let mut lines = vec![];
    for _ in 0..30 {
        lines = call("search_logs", query.clone())
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        if !lines.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(lines[0]["text"], "READY");
    let second = call("restart_service", service.clone()).unwrap();
    assert_ne!(first["pid"], second["pid"]);
    assert_eq!(call("stop_service", service).unwrap()["status"], "stopped");

    // While a start waits for a dependency whose port never opens, the same client still gets
    // answers.
    let database = add("database", Some(1));
    let mut flow = stackdock_lib::workflow::Workflow::default();
    flow.requires
        .insert(demo.id.clone(), vec![database.id.clone()]);
    flow.save(&db, &project.id).unwrap();
    let mut child = adapter(dir.path());
    let mut stdin = child.stdin.take().unwrap();
    let mut replies = BufReader::new(child.stdout.take().unwrap()).lines();
    let asked = Instant::now();
    for (id, name) in [(1, "start_service"), (2, "get_status")] {
        let params = json!({"name":name,"arguments":{"service_id":demo.id}});
        let request = json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":params});
        writeln!(stdin, "{request}").unwrap();
    }
    let reply: Value = serde_json::from_str(&replies.next().unwrap().unwrap()).unwrap();
    assert_eq!(reply["id"], 2);
    assert!(asked.elapsed() < Duration::from_secs(10));
    call("stop_service", json!({"service_id":database.id})).unwrap();
    let reply: Value = serde_json::from_str(&replies.next().unwrap().unwrap()).unwrap();
    assert_eq!(reply["id"], 1);

    // A burst of requests larger than the number of clients served at once.
    for id in 10..40 {
        let request = json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"list_services"}});
        writeln!(stdin, "{request}").unwrap();
    }
    let mut answered: Vec<i64> = (10..40)
        .map(|_| {
            let reply: Value = serde_json::from_str(&replies.next().unwrap().unwrap()).unwrap();
            assert!(reply["result"]["isError"].is_null(), "{reply}");
            reply["id"].as_i64().unwrap()
        })
        .collect();
    answered.sort_unstable();
    assert_eq!(answered, (10..40).collect::<Vec<_>>());

    // Turning it off disconnects a client that is still waiting, and it can be turned on again
    // right away.
    let params = json!({"name":"start_service","arguments":{"service_id":demo.id}});
    let request = json!({"jsonrpc":"2.0","id":50,"method":"tools/call","params":params});
    writeln!(stdin, "{request}").unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let asked = Instant::now();
    state.mcp.configure(&state, false).unwrap();
    let reply: Value = serde_json::from_str(&replies.next().unwrap().unwrap()).unwrap();
    assert_eq!(
        (&reply["id"], &reply["result"]["isError"]),
        (&json!(50), &json!(true))
    );
    assert!(asked.elapsed() < Duration::from_secs(5));
    assert!(call("list_projects", json!({})).is_err());
    state.mcp.configure(&state, true).unwrap();
    assert!(call("list_projects", json!({})).is_ok());
    drop(stdin);
    assert!(child.wait().unwrap().success());

    // Another instance cannot take over the same data directory.
    let other = AppState::with_parts(
        Arc::new(Database::open_in_memory().unwrap()),
        Arc::new(InMemorySecretStore::new()),
        dir.path().into(),
    );
    assert!(other.mcp.configure(&other, true).is_err());
    assert!(call("list_projects", json!({})).is_ok());

    // Turning it off works even when its directory is no longer private.
    #[cfg(unix)]
    std::fs::set_permissions(
        dir.path().join("ipc"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    state.mcp.configure(&state, false).unwrap();
    assert_eq!(db.get_setting("mcp_enabled", "missing"), "false");
    assert_eq!(db.get_setting("mcp_control", "missing"), "false");
    assert!(call("list_projects", json!({})).is_err());
    state.processes.stop_all_blocking();
}
