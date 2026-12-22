//! The executable's --mcp mode is a stdio adapter, not another desktop instance.
//! Only the running app touches SQLite, launches children or owns the log buffers.
use crate::error::{AppError, AppResult};
use crate::state::{default_data_dir, AppState};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

mod tools;
#[cfg_attr(unix, path = "mcp/unix.rs")]
#[cfg_attr(windows, path = "mcp/windows.rs")]
mod transport;

const MAX_REQUEST: usize = 1024 * 1024;
const MAX_RESPONSE: u64 = 4 * 1024 * 1024;

fn already_running() -> io::Error {
    io::Error::new(io::ErrorKind::AddrInUse, "MCP is already running")
}

#[derive(Default)]
pub struct Server {
    task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
}

impl Server {
    pub fn enabled(&self) -> bool {
        self.task
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    pub fn configure(&self, state: &Arc<AppState>, enabled: bool) -> AppResult<()> {
        let mut task = self.task.lock().unwrap_or_else(|p| p.into_inner());
        if !enabled {
            // Stop serving before anything that can fail, so that "off" always takes effect.
            let server = task.take();
            if let Some(server) = &server {
                server.abort();
            }
            state.db.set_setting("mcp_control", "false")?;
            state.db.set_setting("mcp_enabled", "false")?;
            if server.is_some() {
                transport::cleanup(&state.data_dir);
            }
            return Ok(());
        }
        if task.is_some() {
            return Ok(());
        }
        let mut listener = {
            let runtime = tauri::async_runtime::handle();
            let _runtime = runtime.inner().enter();
            transport::Listener::bind(&state.data_dir)
                .map_err(|e| AppError::Internal(format!("MCP: {e}")))?
        };
        state.db.set_setting("mcp_enabled", "true")?;
        let weak = Arc::downgrade(state);
        *task = Some(tauri::async_runtime::spawn(async move {
            let slots = Arc::new(tokio::sync::Semaphore::new(8));
            // Dropped with this task, so turning MCP off also disconnects waiting clients.
            let mut clients = tokio::task::JoinSet::new();
            loop {
                while clients.try_join_next().is_some() {}
                let Ok(permit) = slots.clone().acquire_owned().await else {
                    break;
                };
                let stream = match listener.accept().await {
                    Ok(peer) => peer,
                    Err(err) => {
                        tracing::warn!("MCP accept: {err}");
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        continue;
                    }
                };
                let Some(state) = weak.upgrade() else { break };
                clients.spawn(async move {
                    let _permit = permit;
                    if let Err(err) = serve(stream, state).await {
                        tracing::debug!("MCP client disconnected: {err}");
                    }
                });
            }
        }));
        Ok(())
    }
}

async fn serve(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    state: Arc<AppState>,
) -> io::Result<()> {
    let mut data = Vec::new();
    let (reader, mut out) = tokio::io::split(stream);
    let mut input = BufReader::new(reader.take(MAX_REQUEST as u64 + 1));
    tokio::time::timeout(Duration::from_secs(5), input.read_until(b'\n', &mut data)).await??;
    if data.len() > MAX_REQUEST || data.last() != Some(&b'\n') {
        return Ok(());
    }
    let params: Value = serde_json::from_slice(&data)?;
    if !state.mcp.enabled() || crate::is_quitting() {
        return Ok(());
    }
    let reply = match tools::call(&state, &params).await {
        Ok(data) => json!({"content":[{"type":"text","text":data.to_string()}]}),
        Err(err) => tool_error(&err.to_string()),
    };
    let mut bytes = serde_json::to_vec(&reply)?;
    if bytes.len() as u64 >= MAX_RESPONSE {
        bytes = serde_json::to_vec(&tool_error("Result too large. Narrow your query."))?;
    }
    bytes.push(b'\n');
    tokio::time::timeout(Duration::from_secs(5), out.write_all(&bytes)).await??;
    Ok(())
}

fn tool_error(text: &str) -> Value {
    json!({"isError":true,"content":[{"type":"text","text":text}]})
}

fn forward(params: &Value) -> io::Result<Value> {
    let mut data = serde_json::to_vec(params)?;
    data.push(b'\n');
    let exchange = async {
        let mut stream = transport::connect(&default_data_dir()).await?;
        stream.write_all(&data).await?;
        let mut reply = Vec::new();
        let mut stream = BufReader::new(stream.take(MAX_RESPONSE + 1));
        stream.read_until(b'\n', &mut reply).await?;
        Ok(serde_json::from_slice(&reply)?)
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async { tokio::time::timeout(Duration::from_secs(120), exchange).await? })
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn request(msg: Value) -> Option<Value> {
    let id = msg["id"].clone();
    if msg["jsonrpc"] != "2.0" || !msg["method"].is_string() {
        return Some(error(id, -32600, "Invalid request"));
    }
    msg.get("id")?;
    let params = &msg["params"];
    let result = match msg["method"].as_str()? {
        "initialize" => {
            let version = params["protocolVersion"]
                .as_str()
                .filter(|v| {
                    matches!(
                        *v,
                        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                    )
                })
                .unwrap_or("2025-11-25");
            json!({"protocolVersion":version, "capabilities":{"tools":{}},
                "serverInfo":{"name":"stackdock","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":tools::list()}),
        "tools/call" if params["name"].is_string() => forward(params).unwrap_or_else(|e| {
            tool_error(&format!(
                "Start StackDock and enable MCP in Settings. Check status before retrying: {e}"
            ))
        }),
        "tools/call" => return Some(error(id, -32602, "Missing tool name")),
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn send(output: &Mutex<io::Stdout>, reply: &Value) -> io::Result<()> {
    let mut output = output.lock().unwrap_or_else(|p| p.into_inner());
    serde_json::to_writer(&mut *output, reply)?;
    output.write_all(b"\n")?;
    output.flush()
}

pub fn stdio() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let output = Arc::new(Mutex::new(io::stdout()));
    let mut calls: Vec<std::thread::JoinHandle<()>> = Vec::new();
    loop {
        let mut data = Vec::new();
        if input
            .by_ref()
            .take(MAX_REQUEST as u64 + 1)
            .read_until(b'\n', &mut data)?
            == 0
        {
            break;
        }
        if data.len() > MAX_REQUEST {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "MCP request exceeds 1 MiB",
            ));
        }
        let msg: Value = match serde_json::from_slice(&data) {
            Ok(msg) => msg,
            Err(_) => {
                send(&output, &error(Value::Null, -32700, "Parse error"))?;
                continue;
            }
        };
        if msg["method"] == "tools/call" {
            // Starting a service can take a while; its status and logs stay readable meanwhile.
            let output = Arc::clone(&output);
            calls.retain(|call| !call.is_finished());
            calls.push(std::thread::spawn(move || {
                if let Some(reply) = request(msg) {
                    let _ = send(&output, &reply);
                }
            }));
        } else if let Some(reply) = request(msg) {
            send(&output, &reply)?;
        }
    }
    for call in calls {
        let _ = call.join();
    }
    Ok(())
}
