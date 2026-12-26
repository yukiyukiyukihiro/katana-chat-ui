use super::model_options;
use crate::KatanAgentOllamaModel;

#[test]
fn direct_catalog_models_do_not_select_a_model_implicitly() {
    let models = model_options(vec![KatanAgentOllamaModel {
        id: "llama3".into(),
        name: "Llama 3".into(),
    }]);
    assert_eq!(models[0].id, "llama3");
    assert!(!models[0].selected);
}
