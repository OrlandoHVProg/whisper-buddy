use super::capture::Capture;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

const API: &str = "https://api.github.com/repos/OrlandoHVProg/whisper-buddy/releases/latest";
const RELEASES: &str = "https://github.com/OrlandoHVProg/whisper-buddy/releases";
const ARCHIVE: &str = "WhisperBuddy.app.tar.gz";
const MAX_ARCHIVE: u64 = 128 * 1024 * 1024;
type Failure = &'static str;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    version: String,
    installable: bool,
}

fn stable(tag: &str) -> Option<Version> {
    let v = tag
        .strip_prefix('v')
        .unwrap_or(tag)
        .parse::<Version>()
        .ok()?;
    (v.pre.is_empty() && v.build.is_empty()).then_some(v)
}

fn newer(
    release: Release,
    current: &Version,
    community: bool,
) -> Result<Option<Available>, Failure> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version = stable(&release.tag_name).ok_or("release")?;
    if &version <= current {
        return Ok(None);
    }
    let uploaded = |name: &str, max| {
        release
            .assets
            .iter()
            .any(|a| a.name == name && a.state == "uploaded" && (1..=max).contains(&a.size))
    };
    let installable = community
        && release.tag_name == format!("v{version}")
        && uploaded("latest.json", 64 * 1024)
        && uploaded(ARCHIVE, MAX_ARCHIVE);
    Ok(Some(Available {
        version: version.to_string(),
        installable,
    }))
}

// Never replace a custom-signed app or the private build with its Keychain helper.
fn eligible_bundle(exe: &Path) -> bool {
    let Some(contents) = exe.parent().and_then(Path::parent) else {
        return false;
    };
    let Some(app) = contents.parent() else {
        return false;
    };
    exe.ends_with("Contents/MacOS/whisperbuddy")
        && app.extension().is_some_and(|ext| ext == "app")
        && !app.starts_with("/Volumes")
        && !app
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation")
        && !contents.join("Helpers").exists()
}

fn community_build() -> bool {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if !eligible_bundle(&exe) {
        return false;
    }
    std::process::Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=4"])
        .arg(exe.ancestors().nth(3).unwrap())
        .output()
        .is_ok_and(|out| {
            out.status.success()
                && String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .any(|line| line == "Signature=adhoc")
        })
}

async fn latest() -> Result<Release, Failure> {
    let mut res = reqwest::Client::builder()
        .user_agent("WhisperBuddy-Release-Check")
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "network")?
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "network")?;
    if matches!(res.status().as_u16(), 403 | 429) {
        return Err("limited");
    }
    if !res.status().is_success() {
        return Err("network");
    }
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| "network")? {
        if data.len() + chunk.len() > 1024 * 1024 {
            return Err("release");
        }
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| "release")
}

#[tauri::command]
pub async fn wb_check_updates(app: AppHandle) -> Result<Option<Available>, Failure> {
    let release = latest().await?;
    let current = &app.package_info().version;
    let community = stable(&release.tag_name).is_some_and(|v| v > *current) && community_build();
    newer(release, current, community)
}

#[tauri::command]
pub async fn wb_install_update(app: AppHandle, version: String) -> Result<(), Failure> {
    static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _install = INSTALL.try_lock().map_err(|_| "busy")?;
    let capture = app.state::<Capture>();
    capture.with_idle_audio(|| Ok(()))?;
    let offer = newer(
        latest().await?,
        &app.package_info().version,
        community_build(),
    )?;
    if offer
        != Some(Available {
            version: version.clone(),
            installable: true,
        })
    {
        return Err("changed");
    }
    // Never use an endpoint, URL, command or path supplied by the webview.
    let root = format!("{RELEASES}/download/v{version}");
    let manifest = format!("{root}/latest.json")
        .parse()
        .map_err(|_| "release")?;
    let updater = app
        .updater_builder()
        .endpoints(vec![manifest])
        .map_err(|_| "release")?
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|_| "release")?;
    let update = tokio::time::timeout(Duration::from_secs(15), updater.check())
        .await
        .map_err(|_| "network")?
        .map_err(|_| "release")?
        .ok_or("changed")?;
    if update.version != version || update.download_url.as_str() != format!("{root}/{ARCHIVE}") {
        return Err("changed");
    }
    // The plugin authenticates both the archive and its version before returning any bytes.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "verification")?;
    tauri::async_runtime::spawn_blocking(move || {
        let capture = app.state::<Capture>();
        capture.with_idle_audio(|| {
            update.install(bytes).map_err(|_| "install")?;
            app.request_restart();
            Ok(())
        })
    })
    .await
    .map_err(|_| "install")?
}

fn open(url: &str) -> Result<(), Failure> {
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| ())
        .ok_or("open")
}

#[tauri::command]
pub fn wb_open_whisperdev() -> Result<(), Failure> {
    open("https://whisperdev.es/")
}

#[tauri::command]
pub fn wb_open_releases() -> Result<(), Failure> {
    open(&format!("{RELEASES}/latest"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            prerelease: false,
            draft: false,
            assets: [ARCHIVE, "latest.json"]
                .map(|name| Asset {
                    name: name.into(),
                    state: "uploaded".into(),
                    size: 1300,
                })
                .into(),
        }
    }

    #[test]
    fn stable_tags_only_and_no_downgrade() {
        let v = Version::new(0, 1, 49);
        for tag in ["v0.1.49", "0.1.48", "v0.1.9"] {
            assert_eq!(newer(release(tag), &v, true), Ok(None));
        }
        for tag in ["v0.1.50-rc.1", "v1.0.0+build", "nightly", "../x", "v1.2"] {
            assert!(newer(release(tag), &v, true).is_err());
        }
        let mut r = release("v1.0.0");
        r.draft = true;
        assert_eq!(newer(r, &v, true), Ok(None));
        let mut r = release("v1.0.0");
        r.prerelease = true;
        assert_eq!(newer(r, &v, true), Ok(None));
        assert_eq!(
            newer(release("v0.1.100"), &v, true).unwrap().unwrap(),
            Available {
                version: "0.1.100".into(),
                installable: true
            }
        );
    }

    #[test]
    fn private_and_incomplete_builds_offer_only_release_notes() {
        let v = Version::new(0, 1, 48);
        let info = Some(Available {
            version: "0.1.49".into(),
            installable: false,
        });
        assert_eq!(newer(release("v0.1.49"), &v, false).unwrap(), info);
        for index in 0..2 {
            let mut r = release("v0.1.49");
            r.assets[index].state = "new".into();
            assert_eq!(newer(r, &v, true).unwrap(), info);
            let mut r = release("v0.1.49");
            r.assets[index].size = MAX_ARCHIVE + 1;
            assert_eq!(newer(r, &v, true).unwrap(), info);
        }
        let mut r = release("v0.1.49");
        r.assets.clear();
        assert_eq!(newer(r, &v, true).unwrap(), info);
    }

    #[test]
    fn requires_installed_app_layout() {
        for path in [
            "/tmp/whisperbuddy",
            "/Volumes/a/B.app/Contents/MacOS/whisperbuddy",
            "/tmp/AppTranslocation/B.app/Contents/MacOS/whisperbuddy",
        ] {
            assert!(!eligible_bundle(Path::new(path)));
        }
        assert!(eligible_bundle(Path::new(
            "/Applications/Example.app/Contents/MacOS/whisperbuddy"
        )));
    }

    #[tokio::test]
    #[ignore = "queries the public GitHub release endpoint"]
    async fn github_public_release() {
        let release = latest().await.unwrap();
        assert!(!release.draft && !release.prerelease);
        assert!(stable(&release.tag_name).is_some());
        println!("GitHub stable tag {}", release.tag_name);
    }
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
#[ignore = "requires the signed release produced by scripts/prepare-whisperbuddy-update.py"]
async fn signed_release_roundtrip() {
    use serde_json::Value;
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        process::Command,
    };
    use tauri::test::{mock_builder, mock_context, noop_assets};

    let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let version = config["version"].as_str().unwrap();
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/bundle");
    let staged = bundle.join("updater").join(version);
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(staged.join("latest.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], version);
    let platform = &mut manifest["platforms"]["darwin-aarch64"];
    assert_eq!(
        platform["url"],
        format!("{RELEASES}/download/v{version}/{ARCHIVE}")
    );
    let archive = fs::read(staged.join(ARCHIVE)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    platform["url"] = format!("{url}/{ARCHIVE}").into();
    let json = serde_json::to_vec(&manifest).unwrap();
    let server = std::thread::spawn(move || {
        for (path, body) in [("latest.json", json), (ARCHIVE, archive)] {
            let (mut client, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let n = client.read(&mut request).unwrap();
            assert!(String::from_utf8_lossy(&request[..n]).starts_with(&format!("GET /{path} ")));
            write!(
                client,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .unwrap();
            client.write_all(&body).unwrap();
        }
    });
    let mut context = mock_context(noop_assets());
    let mut settings = config["plugins"]["updater"].clone();
    assert_eq!(settings["requireSignedVersion"], true);
    // Only the loopback fixture runs over HTTP. Production uses a fixed HTTPS endpoint.
    settings["dangerousInsecureTransportProtocol"] = true.into();
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".into(), settings);
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let target = scratch.path().join("WhisperBuddy.app");
    let exe = target.join("Contents/MacOS/whisperbuddy");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"old version").unwrap();
    let updater = app
        .updater_builder()
        .executable_path(&exe)
        .endpoints(vec![format!("{url}/latest.json").parse().unwrap()])
        .unwrap()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap();
    let mut update = updater.check().await.unwrap().unwrap();
    assert_eq!(update.version, version);
    let mut downloaded = update.download(|_, _| {}, || {}).await.unwrap();
    server.join().unwrap();
    downloaded[0] ^= 1;
    assert!(update.install(&downloaded).is_err());
    downloaded[0] ^= 1;
    update.version = "999.0.0".into();
    assert!(update.install(&downloaded).is_err());
    assert_eq!(fs::read(&exe).unwrap(), b"old version");
    update.version = version.into();
    update.install(downloaded).unwrap();
    assert_eq!(
        fs::read(&exe).unwrap(),
        fs::read(bundle.join("macos/WhisperBuddy.app/Contents/MacOS/whisperbuddy")).unwrap()
    );
    assert!(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&target)
        .status()
        .unwrap()
        .success());
}
