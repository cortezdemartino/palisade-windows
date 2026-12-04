use super::{Admission, Backend, Executor, Operation, Outcome, Request, Scope, Source};
use crate::{
    cooperative::{
        LocalObservation, VerifiedBarrier,
        immediate::{Coordinator, State},
    },
    input::Action,
    stream::{ExecutionPermit, SessionGate},
};
use std::time::Instant;

impl<B: Backend> Executor<B> {
    pub(super) fn disposition(
        &mut self,
        scope: Scope,
        operation: Operation<'_>,
    ) -> Result<Outcome, &'static str> {
        self.arbitration_serial = self
            .arbitration_serial
            .checked_add(1)
            .ok_or("arbitration-exhausted")?;
        let request = Request {
            scope,
            serial: self.arbitration_serial,
        };
        let receipt = self.backend.arbitrate(request, operation)?;
        if receipt.request.scope != scope || receipt.request.serial != request.serial {
            return Err("arbitration-binding-mismatch");
        }
        Ok(receipt.outcome)
    }

    /// Bind a fresh registered executor after authority, consent, peer and lease.
    pub fn bind_immediate(
        &mut self,
        gate: &mut SessionGate,
        source: &Source,
        now: u64,
        instant: Instant,
    ) -> Result<Coordinator, &'static str> {
        if !self.enabled
            || self.stopped()
            || self.epoch.is_some()
            || self.cleanup_pending
            || self.immediate_scope.is_some()
        {
            return Err("cooperative-unavailable");
        }
        let authority = gate.input_authority(source, now, instant)?;
        if !gate.matches_input_executor(self.identity, self.registered_instance) {
            return Err("executor-binding-mismatch");
        }
        let coordinator = Coordinator::new(authority, self.identity);
        let scope = coordinator.scope();
        if self.disposition(scope, Operation::Quiesce)? != Outcome::Quiesced {
            return Err("cooperative-unavailable");
        }
        self.immediate_scope = Some(scope);
        self.last_source = Some(source.clone());
        Ok(coordinator)
    }

    pub(super) fn reconcile_immediate(&mut self, scope: Scope) -> Result<(), &'static str> {
        self.cleanup_pending = true;
        for action in self.ledger.clone().releases() {
            match self.disposition(scope, Operation::Reconcile(&action))? {
                Outcome::Released | Outcome::HandedOver | Outcome::NeverDelivered => (),
                Outcome::Pending => return Err("cleanup-pending"),
                _ => return Err("cleanup-uncertain"),
            }
            self.ledger.plan(&action)?;
            for owned in self.owners.values_mut() {
                if owned.owns(&action) {
                    owned.plan(&action)?;
                }
            }
            self.owners.retain(|_, owned| owned.held());
            self.synchronize_mirror()?;
        }
        self.confirm_mirror_settlement()?;
        self.cleanup_pending = false;
        Ok(())
    }

    fn check_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
        now: u64,
        instant: Instant,
    ) -> Result<(), &'static str> {
        let scope = coordinator.scope();
        if self.immediate_scope != Some(scope) || !gate.matches_input_instance(scope.instance) {
            return Err("executor-binding-mismatch");
        }
        if coordinator.terminal() {
            return Err("revoked");
        }
        let current = gate.input_authority(coordinator.source(), now, instant);
        if self.stopped()
            || current
                .and_then(|current| coordinator.check_authority(&current))
                .is_err()
        {
            let _ = self.stop_immediate(coordinator, gate);
            return Err("revoked");
        }
        Ok(())
    }

    pub fn observe_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
        event: LocalObservation,
        now: u64,
        instant: Instant,
    ) -> Result<(), &'static str> {
        self.check_immediate(coordinator, gate, now, instant)?;
        if let Err(error) = coordinator.observe(event) {
            coordinator.end(true);
            let _ = self.stop_immediate(coordinator, gate);
            return Err(error);
        }
        self.immediate_scope = Some(coordinator.scope());
        self.poll_immediate(coordinator, gate, now, instant)
    }

    pub fn poll_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
        now: u64,
        instant: Instant,
    ) -> Result<(), &'static str> {
        self.check_immediate(coordinator, gate, now, instant)?;
        let scope = coordinator.scope();
        let result = (|| {
            if matches!(
                coordinator.state(),
                State::LocalPriority | State::CleanupPending
            ) {
                coordinator.cleanup_pending();
                match self.disposition(scope, Operation::Quiesce)? {
                    Outcome::Quiesced => self.reconcile_immediate(scope)?,
                    Outcome::Pending => return Err("cleanup-pending"),
                    _ => return Err("cleanup-uncertain"),
                }
                coordinator.yielded();
            }
            if coordinator.may_probe() {
                let readiness = self.disposition(scope, Operation::Readiness)?;
                if self.stopped() {
                    return Err("revoked");
                }
                match readiness {
                    Outcome::Ready if coordinator.may_probe() => coordinator.ready(Instant::now()),
                    Outcome::Ready => (),
                    Outcome::Busy => (),
                    _ => return Err("readiness-uncertain"),
                }
            }
            Ok(())
        })();
        if result.is_err() && result != Err("cleanup-pending") {
            coordinator.end(true);
            let _ = self.stop_immediate(coordinator, gate);
        }
        result
    }

    pub fn barrier_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
        barrier: VerifiedBarrier,
        now: u64,
        instant: Instant,
    ) -> Result<(), &'static str> {
        self.check_immediate(coordinator, gate, now, instant)?;
        coordinator.check_barrier(&barrier, instant)?;
        let disposition = self.disposition(coordinator.scope(), Operation::Reopen);
        if self.stopped() {
            let _ = self.stop_immediate(coordinator, gate);
            return Err("revoked");
        }
        let result = match disposition {
            Ok(Outcome::Opened) => coordinator.opened(Instant::now()),
            Ok(Outcome::Busy) => {
                coordinator.yielded();
                return Err("yielded");
            }
            _ => Err("readiness-uncertain"),
        };
        if result.is_err() && result != Err("yielded") {
            coordinator.end(true);
            let _ = self.stop_immediate(coordinator, gate);
        }
        result
    }

    /// The epoch comes from authenticated ingress. The native permit retains
    /// the arrival time measured before queueing.
    /// The gate-issued permit still owns action, sequence, lease and peer checks.
    pub fn dispatch_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
        permit: ExecutionPermit,
        action: &Action,
        epoch: u32,
        mut clock: impl FnMut() -> Result<(u64, Instant), &'static str>,
    ) -> Result<(), &'static str> {
        let (now, instant) = match clock() {
            Ok(time) => time,
            Err(error) => {
                let _ = self.stop_immediate(coordinator, gate);
                return Err(error);
            }
        };
        self.check_immediate(coordinator, gate, now, instant)?;
        let ingress = permit.packet_ingress().ok_or("invalid-message")?;
        if ingress > instant {
            return Err("invalid-message");
        }
        if !permit.matches(action)
            || permit.executor_registration() != Some((self.identity, coordinator.scope().instance))
        {
            return Err("binding-mismatch");
        }
        gate.validate_permit(&permit, coordinator.scope().source, now, instant)?;
        coordinator.admit(epoch, ingress)?;
        let result = self.dispatch_checked(
            permit,
            gate,
            coordinator.source(),
            action,
            clock,
            Admission::Immediate {
                fence: coordinator.input_fence(),
                scope: coordinator.scope(),
                interrupted: false,
            },
        );
        if result.is_err() && result != Err("yielded") {
            coordinator.end(self.cleanup_pending);
        }
        result
    }

    pub fn stop_immediate(
        &mut self,
        coordinator: &mut Coordinator,
        gate: &mut SessionGate,
    ) -> Result<(), &'static str> {
        let scope = coordinator.scope();
        if self.immediate_scope != Some(scope) || !gate.matches_input_instance(scope.instance) {
            return Err("executor-binding-mismatch");
        }
        coordinator.end(false);
        if gate.matches_input_generation(scope.instance, scope.authority_epoch) {
            gate.suspend_input();
        }
        let result = self.release_owned(coordinator.source());
        if result.is_err() {
            coordinator.end(true);
        }
        result
    }
}
