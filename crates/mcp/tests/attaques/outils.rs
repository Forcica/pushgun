use crate::scene::*;
use coeur::types::Id;
use mcp::Niveau;
use serde_json::Value;
use steam::simule::Reglages as Simulation;

pub(super) fn seul(id: &Id) -> &[Id] {
    std::slice::from_ref(id)
}

pub(super) fn simulee(simulation: Simulation) -> Scene {
    let b = Banc::installe();
    b.regler(simulation);
    Scene::avec(b, Niveau::Demander, COURTS, false)
}

pub(super) fn direct(c: &mut Client, outil: &str, arguments: Value) -> Value {
    let vue = c.bon(outil, arguments);
    assert_ne!(vue["status"], "waiting_for_user", "{vue}");
    c.fin(vue["task_id"].as_str().unwrap())
}
