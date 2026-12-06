//! Integration tests for Milestone 3: `ModelManager` checksum verification,
//! `ClientController` denoiser status transitions, and loopback test lifecycle.

use std::path::PathBuf;

use mumina_audio::DenoiserStatus;
use mumina_client_core::{ClientController, DenoiserBackend, ModelManager};

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-dpdfnet-ctrl-{tag}-{}", std::process::id()))
}

#[test]
fn model_manager_verifies_checksum_and_deletes_model() {
    let dir = temp_dir("mgr");
    let _ = std::fs::remove_dir_all(&dir);

    let mgr = ModelManager::new(&dir);
    let initial = mgr.list_models();
    assert!(initial.len() >= 2);
    assert!(initial.iter().all(|m| !m.installed && !m.verified));

    // Write tampered weights -> installed = true, verified = false
    std::fs::create_dir_all(mgr.models_dir()).expect("create models dir");
    let (model_path, _) = mgr.resolve_model("dpdfnet2_48khz_hr");
    std::fs::write(&model_path, b"not-a-real-onnx-model").expect("write tampered");

    let tampered = mgr.list_models();
    let entry = tampered
        .iter()
        .find(|m| m.id == "dpdfnet2_48khz_hr")
        .expect("entry");
    assert!(entry.installed);
    assert!(!entry.verified);

    // If real model exists in /tmp/mumina-dpdfnet, copy and verify positive match too
    let real_src = PathBuf::from("/tmp/mumina-dpdfnet/dpdfnet2_48khz_hr.onnx");
    if real_src.is_file() {
        std::fs::copy(&real_src, &model_path).expect("copy real model");
        let valid = mgr.list_models();
        let valid_entry = valid
            .iter()
            .find(|m| m.id == "dpdfnet2_48khz_hr")
            .expect("entry");
        assert!(valid_entry.installed);
        assert!(valid_entry.verified);
    }

    let after_del = mgr.delete_model("dpdfnet2_48khz_hr").expect("delete");
    assert!(!after_del.installed);
    assert!(!after_del.verified);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn controller_tracks_denoiser_status_and_loopback_safely() {
    let dir = temp_dir("ctrl");
    let _ = std::fs::remove_dir_all(&dir);

    let controller = ClientController::open_in_dir(&dir).expect("open controller");
    let snap0 = controller.snapshot().await;
    assert!(matches!(
        snap0.denoiser_status,
        DenoiserStatus::ModelMissing { .. }
    ));
    assert!(!snap0.loopback_active);

    // Switching to Bypass reports Bypassed
    let mut settings = controller.settings().await;
    settings.denoiser_backend = DenoiserBackend::Bypass;
    let snap_bypass = controller
        .update_settings(settings.clone())
        .await
        .expect("update bypass");
    assert_eq!(snap_bypass.denoiser_status, DenoiserStatus::Bypassed);

    // Re-enable DPDFNet and install real model if available
    settings.denoiser_backend = DenoiserBackend::DpdfNet;
    settings.noise_suppression_enabled = true;
    let snap_missing = controller
        .update_settings(settings)
        .await
        .expect("re-enable dpdfnet");
    assert!(matches!(
        snap_missing.denoiser_status,
        DenoiserStatus::ModelMissing { .. }
    ));

    let real_src = PathBuf::from("/tmp/mumina-dpdfnet/dpdfnet2_48khz_hr.onnx");
    if real_src.is_file() {
        let models_dir = dir.join("models");
        std::fs::create_dir_all(&models_dir).expect("mkdir models");
        std::fs::copy(&real_src, models_dir.join("dpdfnet2_48khz_hr.onnx")).expect("copy model");
        let refreshed = controller.list_models().await;
        assert!(
            refreshed
                .iter()
                .any(|m| m.id == "dpdfnet2_48khz_hr" && m.verified)
        );
        let snap_active = controller.snapshot().await;
        assert_eq!(
            snap_active.denoiser_status,
            DenoiserStatus::DpdfNetActive {
                model: "dpdfnet2_48khz_hr".to_string()
            }
        );

        let snap_deleted = controller
            .delete_model("dpdfnet2_48khz_hr".to_string())
            .await
            .expect("delete model");
        assert!(matches!(
            snap_deleted.denoiser_status,
            DenoiserStatus::ModelMissing { .. }
        ));
    }

    // Loopback test either activates cleanly (audio hardware present) or returns explicit error (headless CI)
    match controller.set_loopback_test(true).await {
        Ok(snap_lb) => {
            assert!(snap_lb.loopback_active);
            let snap_off = controller
                .set_loopback_test(false)
                .await
                .expect("stop loopback");
            assert!(!snap_off.loopback_active);
        }
        Err(_) => {
            let snap_err = controller.snapshot().await;
            assert!(!snap_err.loopback_active);
            assert!(snap_err.audio_error.is_some());
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}
