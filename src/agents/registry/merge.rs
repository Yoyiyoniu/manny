use super::Registry;
use crate::model::Agent;

pub(super) fn apply(defs: Vec<crate::agents::AgentDef>, warnings: Vec<String>) -> Registry {
    let mut agents: Vec<crate::agents::AgentDef> = vec![];
    for def in defs {
        if def.disabled {
            agents.retain(|d| d.id != def.id);
            continue;
        }
        match agents.iter_mut().find(|d| d.id == def.id) {
            Some(slot) => *slot = def,
            None => agents.push(def),
        }
    }
    let mut custom = 0u16;
    for def in &mut agents {
        if matches!(def.agent, Agent::Custom(_)) {
            def.agent = Agent::Custom(custom);
            custom += 1;
        }
    }
    Registry { agents, warnings }
}
