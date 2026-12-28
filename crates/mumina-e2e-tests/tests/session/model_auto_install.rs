//! Headless tests for the opt-in DPDFNet model auto-installer. None of these reach the network:
//! downloads are disabled via `auto_install_models = false`, and bundled weights are local files.

use std::path::PathBuf;
use std::time::Duration;

use mumina_client_core::{ClientController, ModelAutoInstallState};

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("mumina-auto-install-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

async fn controller_without_downloads(dir: &std::path::Path) -> ClientController {
    let controller = ClientController::open_in_dir(dir).expect("open controller");
    let mut settings = controller.settings().await;
    settings.auto_install_models = false;
    controller
        .update_settings(settings)
        .await
        .expect("disable downloads");
    controller
}

#[tokio::test]
async fn auto_install_is_inert_until_host_opts_in() {
    let dir = temp_dir("inert");
    let controller = ClientController::open_in_dir(&dir).expect("open controller");
    let snap = controller.snapshot().await;
    assert_eq!(snap.model_auto_install, ModelAutoInstallState::Idle);
    assert!(snap.settings.auto_install_models);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn auto_install_without_bundle_or_downloads_stays_idle() {
    let dir = temp_dir("idle");
    let controller = controller_without_downloads(&dir).await;
    controller
        .enable_model_auto_install(Some(dir.join("no-such-bundle")))
        .await;
    let snap = controller.snapshot().await;
    assert_eq!(snap.model_auto_install, ModelAutoInstallState::Idle);
    assert!(
        snap.models
            .iter()
            .all(|m| m.id != snap.settings.dpdfnet_model || !m.installed)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn tampered_bundled_weights_are_rejected_and_reported() {
    let dir = temp_dir("tampered");
    let bundle = dir.join("bundle");
    std::fs::create_dir_all(&bundle).expect("create bundle dir");
    std::fs::write(bundle.join("dpdfnet2_48khz_hr.onnx"), b"tampered weights")
        .expect("write fake bundle");

    let controller = controller_without_downloads(&dir).await;
    tokio::time::timeout(
        Duration::from_secs(10),
        controller.enable_model_auto_install(Some(bundle)),
    )
    .await
    .expect("auto install finishes");

    let snap = controller.snapshot().await;
    match &snap.model_auto_install {
        ModelAutoInstallState::Failed { model_id, reason } => {
            assert_eq!(model_id, "dpdfnet2_48khz_hr");
            assert!(reason.contains("SHA-256 mismatch"), "{reason}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    let installed = snap
        .models
        .iter()
        .find(|m| m.id == "dpdfnet2_48khz_hr")
        .expect("manifest entry");
    assert!(
        !installed.installed,
        "tampered weights must not be installed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn real_bundled_weights_install_when_available() {
    // Uses the same optional local cache as the Milestone 3 tests; skipped when absent.
    let real_src = PathBuf::from("/tmp/mumina-dpdfnet/dpdfnet2_48khz_hr.onnx");
    if !real_src.is_file() {
        return;
    }
    let dir = temp_dir("real");
    let bundle = dir.join("bundle");
    std::fs::create_dir_all(&bundle).expect("create bundle dir");
    std::fs::copy(&real_src, bundle.join("dpdfnet2_48khz_hr.onnx")).expect("copy model");

    let controller = controller_without_downloads(&dir).await;
    controller.enable_model_auto_install(Some(bundle)).await;
    let snap = controller.snapshot().await;
    assert_eq!(snap.model_auto_install, ModelAutoInstallState::Idle);
    let entry = snap
        .models
        .iter()
        .find(|m| m.id == "dpdfnet2_48khz_hr")
        .expect("manifest entry");
    assert!(entry.installed && entry.verified);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn changing_models_during_install_checks_the_latest_selection() {
    use mumina_client_core::ControllerEvent;

    let dir = temp_dir("switch");
    let bundle = dir.join("bundle");
    std::fs::create_dir_all(&bundle).unwrap();
    // Both checks must reject the local files, with the final status belonging
    // to the second selection. No network or real weights are required.
    let second = "dpdfnet8_48khz_hr";
    for model in ["dpdfnet2_48khz_hr", second] {
        std::fs::write(bundle.join(format!("{model}.onnx")), b"invalid").unwrap();
    }
    let ctrl = controller_without_downloads(&dir).await;
    let mut events = ctrl.subscribe_events();
    tokio::time::timeout(Duration::from_secs(10), async {
        let switch = async {
            loop {
                if let ControllerEvent::StateChanged(snap) = events.recv().await.unwrap()
                    && matches!(
                        snap.model_auto_install,
                        ModelAutoInstallState::Installing { .. }
                    )
                {
                    break;
                }
            }
            ctrl.edit_settings(|s| s.dpdfnet_model = second.into())
                .await
                .unwrap();
            loop {
                if let ControllerEvent::StateChanged(snap) = events.recv().await.unwrap()
                    && let ModelAutoInstallState::Failed { model_id, .. } = &snap.model_auto_install
                    && model_id == second
                {
                    break;
                }
            }
        };
        tokio::join!(biased; switch, ctrl.enable_model_auto_install(Some(bundle)));
    })
    .await
    .expect("latest model checked");
    // Background settings and model-check work can still be writing here, so
    // cleanup is best-effort like the other tests in this file.
    drop(ctrl);
    let _ = std::fs::remove_dir_all(&dir);
}
