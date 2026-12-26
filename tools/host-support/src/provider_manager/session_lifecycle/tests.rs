use super::{ProviderManager, RestoredModelSelection};
use crate::AcpProviderModel;

#[test]
fn restored_model_waits_for_matching_ready_catalog() {
    let mut manager = ProviderManager::new();
    manager.restored_model = Some(RestoredModelSelection::Waiting {
        vendor_id: "katanagent".into(),
        model_id: "saved".into(),
    });
    assert_eq!(
        manager.restored_model_ready("codex-cli", &[model("saved")]),
        None
    );
    assert_eq!(
        manager.restored_model_ready("katanagent", &[model("saved")]),
        Some(Ok("saved".into()))
    );
    assert_eq!(
        manager.restored_model_application(),
        Some(("katanagent".into(), "saved".into()))
    );
}

#[test]
fn missing_restored_model_does_not_fallback_to_provider_default() {
    let mut manager = ProviderManager::new();
    manager.restored_model = Some(RestoredModelSelection::Waiting {
        vendor_id: "codex-cli".into(),
        model_id: "saved".into(),
    });
    assert_eq!(
        manager.restored_model_ready("codex-cli", &[model("provider-default")]),
        Some(Err("restored model is unavailable: saved".into()))
    );
    assert!(manager.restored_model_is_pending());
    assert_eq!(
        manager.restored_model_ready("codex-cli", &[model("provider-default")]),
        Some(Err("restored model is unavailable: saved".into()))
    );
}

#[test]
fn explicit_selection_and_session_boundary_discard_restored_model() {
    let mut manager = ProviderManager::new();
    manager.restored_model = Some(RestoredModelSelection::Waiting {
        vendor_id: "codex-cli".into(),
        model_id: "saved".into(),
    });
    manager.clear_restored_model();
    assert!(!manager.restored_model_is_pending());
    manager.restored_model = Some(RestoredModelSelection::Waiting {
        vendor_id: "codex-cli".into(),
        model_id: "saved".into(),
    });
    manager.discard_slots();
    assert!(!manager.restored_model_is_pending());
}

#[test]
fn failed_restored_model_application_stays_blocked_across_ready_events() {
    let mut manager = ProviderManager::new();
    manager.restored_model = Some(RestoredModelSelection::Applying {
        vendor_id: "codex-cli".into(),
        model_id: "saved".into(),
        config_id: "model".into(),
    });
    manager.block_restored_model("restored model could not be applied: saved".into());
    assert_eq!(
        manager.restored_model_ready("codex-cli", &[model("provider-default")]),
        Some(Err("restored model could not be applied: saved".into()))
    );
    assert!(manager.restored_model_is_pending());
}

fn model(id: &str) -> AcpProviderModel {
    AcpProviderModel {
        config_id: "model".into(),
        id: id.into(),
        name: id.into(),
        selected: true,
    }
}
