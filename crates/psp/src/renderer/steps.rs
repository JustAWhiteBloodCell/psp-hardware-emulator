//! The draws of the host for one draw of the PSP. See docs/design.md#stencil-test

use super::{
    pipeline::{DepthRule, Key},
    rules::{Rules, SHAPE_ALPHA},
    switches,
};
use psp_core::graphics_engine::{
    renderer::Primitive,
    state::{Comparison, State},
};

pub struct Step {
    pub key: Key,
    pub rules: Rules,
}

/// Each pixel of a shape is in one step only. A step without an effect is not in the list.
pub fn steps(primitive: Primitive, state: &State) -> Vec<Step> {
    let writes = switches::writes(state);
    let depth = switches::depth(state);
    let culling = switches::culling(primitive, state);
    let step = |draws_failures, operation, writes, depth| Step {
        key: Key {
            writes,
            culling,
            depth,
            adds_colors: switches::adds_to_old_color(state),
        },
        rules: Rules::new(state, draws_failures, operation),
    };
    let mut steps = Vec::new();
    if switches::has_stencil_test(state) {
        let [stencil_failure, depth_failure, pass] = state.stencil_operations();
        let failure_writes = |operation| [false, false, false, writes[3] && changes(operation)];
        let each_depth = depth.map(|_| only_compare(Comparison::Always));
        let writes_failure = failure_writes(stencil_failure);
        steps.push(step(true, stencil_failure, writes_failure, each_depth));
        if let Some(rule) = depth {
            let fails = Some(only_compare(opposite(rule.comparison)));
            let writes_failure = failure_writes(depth_failure);
            steps.push(step(false, depth_failure, writes_failure, fails));
        }
        // This step must be the last one, because it changes the depth.
        steps.push(step(false, pass, writes, depth));
    } else {
        steps.push(step(false, SHAPE_ALPHA, writes, depth));
    }
    steps.retain(|step| has_effect(step.key));
    steps
}

/// All other numbers keep the stencil value.
fn changes(operation: u32) -> bool {
    (1..=5).contains(&operation)
}

fn has_effect(key: Key) -> bool {
    key.writes != [false; 4] || key.depth.is_some_and(|rule| rule.is_written)
}

fn only_compare(comparison: Comparison) -> DepthRule {
    DepthRule {
        comparison,
        is_written: false,
    }
}

fn opposite(comparison: Comparison) -> Comparison {
    match comparison {
        Comparison::Never => Comparison::Always,
        Comparison::Always => Comparison::Never,
        Comparison::Equal => Comparison::NotEqual,
        Comparison::NotEqual => Comparison::Equal,
        Comparison::Less => Comparison::GreaterOrEqual,
        Comparison::LessOrEqual => Comparison::Greater,
        Comparison::Greater => Comparison::LessOrEqual,
        Comparison::GreaterOrEqual => Comparison::Less,
    }
}
