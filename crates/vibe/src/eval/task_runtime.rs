//! Admitted task-program context. Scheduler execution never creates a Host or budget.
use super::*;

impl<'a, H: Host> Engine<'a, H> {
    pub(crate) fn charge_task_source(&mut self, bytes: u64, span: Span) -> Result<(), Diagnostic> {
        self.budget.charge(bytes, span)
    }

    /// A task program can request only grants already present on its admitted caller.
    pub(crate) fn eval_task_program(
        &mut self,
        program: &Program,
        env: &mut Env,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let grants = self.granted_refs();
        for request in &program.requires {
            if !grants.iter().any(|grant| *grant == request.id)
                && !(crate::catalog::is_known(&request.id)
                    && crate::catalog::granted_covers(&grants, &request.id))
            {
                return Err(Diagnostic::new(
                    DiagCode::E400,
                    span,
                    "task program requests a capability not granted by its caller",
                ));
            }
            // The pinned Engine grant list contains IDs, not adopted constraint
            // entailment. Never drop a parent's context/resource restrictions or
            // interpret authored child arguments as proof of attenuation.
            let constraint_error = || {
                Diagnostic::new(DiagCode::E400, span,
                "task capability constraints require owning host evaluation; this local profile admits only provably unconstrained declarations")
            };
            if !request.args.is_empty() {
                return Err(constraint_error());
            }
            let Some(parent) = self.program.as_ref() else {
                return Err(constraint_error());
            };
            let unconstrained_parent = parent.requires.iter().any(|grant| {
                grant.args.is_empty()
                    && (grant.id == request.id
                        || (crate::catalog::is_known(&request.id)
                            && crate::catalog::granted_covers(&[grant.id.as_str()], &request.id)))
            });
            if !unconstrained_parent {
                return Err(constraint_error());
            }
        }
        let previous_aliases = (!program.imports.is_empty()).then(|| env.aliases.clone());
        let previous_enums = program
            .items
            .iter()
            .any(|i| matches!(i, Item::Enum(_)))
            .then(|| env.enums.clone());
        let previous_fields = program
            .items
            .iter()
            .any(|i| matches!(i, Item::Field(_)))
            .then(|| env.fields.clone());
        let previous_materials = program
            .items
            .iter()
            .any(|i| matches!(i, Item::Material(_)))
            .then(|| env.materials.clone());
        let previous_laws = program
            .items
            .iter()
            .any(|i| matches!(i, Item::Law(_)))
            .then(|| env.laws.clone());
        if let Err(diag) = populate_import_aliases(env, &program.imports) {
            if let Some(prev) = previous_aliases {
                env.aliases = prev;
            }
            return Err(diag);
        }
        let pinned_registry_gen = self.extension_registry.as_registry().generation();
        let pinned_policy_gen = self
            .sentinel_gate
            .as_ref()
            .map(|g| g.current_policy_generation());
        let previous_grants = self.granted.clone();
        let previous_program = self.program.replace(std::sync::Arc::new(program.clone()));
        let result = self.eval_program(program, env);
        self.program = previous_program;
        self.granted = previous_grants;
        if let Some(prev) = previous_aliases {
            env.aliases = prev;
        }
        if let Some(prev) = previous_enums {
            env.enums = prev;
        }
        if let Some(prev) = previous_fields {
            env.fields = prev;
        }
        if let Some(prev) = previous_materials {
            env.materials = prev;
        }
        if let Some(prev) = previous_laws {
            env.laws = prev;
        }
        if self.extension_registry.as_registry().generation() != pinned_registry_gen {
            return Err(crate::extension_registry::trap_to_diagnostic(
                vibescript_abi::VibeTrap::StaleRegistryGeneration,
                "task.program",
                span,
            ));
        }
        if self
            .sentinel_gate
            .as_ref()
            .map(|g| g.current_policy_generation())
            != pinned_policy_gen
        {
            return Err(crate::extension_registry::trap_to_diagnostic(
                vibescript_abi::VibeTrap::MidExecutionPolicyRevoked,
                "task.program",
                span,
            ));
        }
        result
    }
}
