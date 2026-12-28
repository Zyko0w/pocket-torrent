//! Pont JNI. Une seule fonction, `call(commande, json, octets) -> octets`, pour que la frontière
//! entre Kotlin et Rust reste minuscule. Le premier octet de la réponse donne son type.

// Partagés tels quels avec la version Windows.
#[path = "../../../src-tauri/src/danger.rs"]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod danger;
#[path = "../../../src-tauri/src/dns.rs"]
#[allow(clippy::unwrap_used, clippy::expect_used, dead_code)]
mod dns;
pub mod engine;

use std::sync::{OnceLock, atomic::Ordering};

use anyhow::{Context, Result, anyhow, bail};
use engine::{Engine, Options};
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JByteArray, JClass, JString},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

const JSON: u8 = 0;
const ERROR: u8 = 2;
/// Un .torrent dépasse rarement 1 Mo ; au-delà de 20, ce n'en est pas un.
const MAX_FILE: usize = 20 << 20;

static BRIDGE: OnceLock<Bridge> = OnceLock::new();

struct Bridge {
    runtime: Runtime,
    engine: Engine,
}

fn arg<T: DeserializeOwned>(v: &Value, name: &str) -> Result<T> {
    serde_json::from_value(v.get(name).cloned().unwrap_or(Value::Null)).with_context(|| format!("argument {name}"))
}

async fn dispatch(e: &Engine, cmd: &str, v: Value, blob: Vec<u8>) -> Result<Value> {
    let hash = || arg::<String>(&v, "hash");
    match cmd {
        "list" => return Ok(serde_json::to_value(e.list())?),
        "details" => return Ok(serde_json::to_value(e.details(&hash()?)?)?),
        "file" => return Ok(json!(e.file(&hash()?, arg(&v, "index")?)?)),
        "seen" => return Ok(json!(e.seen.load(Ordering::Relaxed))),
        "preview" => {
            if blob.len() > MAX_FILE {
                bail!("Ce fichier est trop gros pour être un torrent.");
            }
            return Ok(serde_json::to_value(e.preview(&arg::<String>(&v, "link")?, blob.into()).await?)?);
        }
        "add" => e.add(&hash()?, arg(&v, "only")?, &arg::<String>(&v, "link")?).await?,
        "pause" => e.pause(&hash()?, arg(&v, "on")?).await?,
        "remove" => e.remove(&hash()?, arg(&v, "files")?).await?,
        "choose" => e.choose(&hash()?, arg(&v, "files")?).await?,
        "sequential" => e.sequential(&hash()?, arg(&v, "on")?)?,
        "recheck" => e.recheck(&hash()?).await?,
        "configure" => e.configure(arg(&v, "options")?, arg(&v, "renew")?).await?,
        "stop" => e.stop().await,
        _ => bail!("commande inconnue : {cmd}"),
    }
    Ok(Value::Null)
}

fn pack(r: Result<Value>) -> Vec<u8> {
    let (kind, body) = match r {
        Ok(v) => (JSON, v.to_string()),
        Err(e) => (ERROR, format!("{e:#}")),
    };
    let mut out = Vec::with_capacity(body.len() + 1);
    out.push(kind);
    out.extend(body.into_bytes());
    out
}

fn start(data: String, downloads: String, options: &str) -> Result<Value> {
    if BRIDGE.get().is_none() {
        let options: Options = serde_json::from_str(options)?;
        // Deux fils suffisent au débit d'un téléphone et laissent les autres cœurs dormir.
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(8)
            .enable_all()
            .build()?;
        let engine = runtime.block_on(Engine::start(data.into(), downloads.into(), options))?;
        let _ = BRIDGE.set(Bridge { runtime, engine });
    }
    Ok(Value::Null)
}

fn call(cmd: &str, args: &[u8], blob: Vec<u8>) -> Result<Value> {
    let b = BRIDGE.get().ok_or_else(|| anyhow!("Le moteur n'est pas démarré."))?;
    b.runtime.block_on(dispatch(&b.engine, cmd, serde_json::from_slice(args)?, blob))
}

/// `Core.start(données, téléchargements, options)`, une fois par processus.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_pocket_torrent_Core_start<'l>(
    mut env: EnvUnowned<'l>,
    _: JClass<'l>,
    data: JString<'l>,
    downloads: JString<'l>,
    options: JString<'l>,
) -> JByteArray<'l> {
    env.with_env(|env| -> jni::errors::Result<_> {
        let (data, downloads) = (data.try_to_string(env)?, downloads.try_to_string(env)?);
        let options = options.try_to_string(env)?;
        env.byte_array_from_slice(&pack(start(data, downloads, &options)))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Core.call(commande, json, octets)` : bloque le fil appelant, jamais celui de l'interface.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_pocket_torrent_Core_call<'l>(
    mut env: EnvUnowned<'l>,
    _: JClass<'l>,
    cmd: JString<'l>,
    args: JByteArray<'l>,
    blob: JByteArray<'l>,
) -> JByteArray<'l> {
    env.with_env(|env| -> jni::errors::Result<_> {
        let cmd = cmd.try_to_string(env)?;
        let args = env.convert_byte_array(args)?;
        let blob = env.convert_byte_array(blob)?;
        env.byte_array_from_slice(&pack(call(&cmd, &args, blob)))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
