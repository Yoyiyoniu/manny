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
    number(&mut agents);
    Registry { agents, warnings }
}

pub(super) fn number(agents: &mut [crate::agents::AgentDef]) {
    for (i, def) in agents.iter_mut().enumerate() {
        def.agent = Agent(u16::try_from(i).unwrap_or(u16::MAX));
    }
}
