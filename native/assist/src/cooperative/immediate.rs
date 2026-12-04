//! Native-only immediate takeover. The observer fences work; the backend
//! independently establishes the actual delivery and ownership disposition.
use super::{InputAuthority, InputFence, LocalHolds, LocalObservation, MAX_EPOCH, VerifiedBarrier};
use crate::{executor::ExecutorIdentity, input::Action};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    AwaitingBarrier,
    Ready,
    RemoteActive,
    LocalPriority,
    CleanupPending,
    Yielded,
    TerminalStopped,
    FailedUncertain,
}

/// A native binding, opaque outside this crate. No wire decoder can mint it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub(crate) instance: u64,
    pub(crate) authority_epoch: u64,
    pub(crate) executor: ExecutorIdentity,
    pub(crate) source: u32,
    pub(crate) epoch: u32,
    pub(crate) observation: u64,
}

/// Calls are synchronous and scoped. A successful result witnesses the actual
/// delivery boundary, including any child/mirror that can still write input.
pub enum Operation<'a> {
    /// Fence and drain old delivery for this observation generation.
    Quiesce,
    /// Confirm physical eligibility without opening delivery.
    Readiness,
    /// Recheck physical eligibility atomically with backend admission opening.
    Reopen,
    /// Serialize with host input and revocation. Evaluate allowed at delivery,
    /// and apply source-owner semantics to both DOWN and UP.
    Deliver {
        action: &'a Action,
        allowed: &'a dyn Fn() -> bool,
    },
    /// Reconcile only the remote owner. Safe even if physical provenance is lost.
    Reconcile(&'a Action),
    /// Fence terminally and wait until ordinary delivery is quiescent.
    Revoke,
    /// Attest terminal delivery and mirror settlement for this exact scope.
    Settle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Quiesced,
    Ready,
    Busy,
    Opened,
    Delivered,
    Released,
    HandedOver,
    NeverDelivered,
    Revoked,
    Settled,
    Pending,
    Uncertain,
}

#[derive(Clone, Copy)]
pub struct Request {
    pub scope: Scope,
    pub(crate) serial: u64,
}

#[derive(Clone, Copy)]
pub struct Receipt {
    pub request: Request,
    pub outcome: Outcome,
}

pub struct Coordinator {
    authority: InputAuthority,
    state: State,
    scope: Scope,
    fence: Arc<InputFence>,
    local: LocalHolds,
    ready_at: Option<Instant>,
}

impl Coordinator {
    pub(crate) fn new(authority: InputAuthority, executor: ExecutorIdentity) -> Self {
        // Pause at generation zero so the existing observer's first stamp is 1.
        let fence = Arc::new(InputFence {
            word: 1.into(),
            ..InputFence::default()
        });
        Self {
            scope: Scope {
                instance: authority.instance,
                authority_epoch: authority.input_epoch,
                executor,
                source: authority.source.generation,
                epoch: 0,
                observation: 0,
            },
            authority,
            state: State::Yielded,
            fence,
            local: LocalHolds::default(),
            ready_at: None,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn epoch(&self) -> u32 {
        self.scope.epoch
    }

    pub fn input_fence(&self) -> Arc<InputFence> {
        self.fence.clone()
    }

    pub(crate) fn scope(&self) -> Scope {
        self.scope
    }

    pub(crate) fn source(&self) -> &crate::executor::Source {
        &self.authority.source
    }

    pub(crate) fn check_authority(&self, current: &InputAuthority) -> Result<(), &'static str> {
        if self.terminal() || self.fence.is_terminal() || &self.authority != current {
            return Err("revoked");
        }
        Ok(())
    }

    pub(crate) fn observe(&mut self, observation: LocalObservation) -> Result<(), &'static str> {
        if self.terminal() {
            return Err("revoked");
        }
        if !Arc::ptr_eq(&self.fence, &observation.fence)
            || self.scope.observation.checked_add(1) != Some(observation.generation)
        {
            return Err("observation-invalid");
        }
        self.local.observe(observation.event)?;
        if !self.local.certain() {
            return Err("observation-uncertain");
        }
        if !matches!(
            self.state,
            State::LocalPriority | State::CleanupPending | State::Yielded
        ) {
            if self.scope.epoch == MAX_EPOCH {
                return Err("epoch-exhausted");
            }
            self.scope.epoch += 1;
        }
        self.state = State::LocalPriority;
        self.ready_at = None;
        self.scope.observation = observation.generation;
        Ok(())
    }

    pub(crate) fn cleanup_pending(&mut self) {
        self.state = State::CleanupPending;
    }

    pub(crate) fn yielded(&mut self) {
        self.state = State::Yielded;
    }

    pub(crate) fn may_probe(&self) -> bool {
        self.state == State::Yielded
            && !self.fence.is_terminal()
            && !self.local.held()
            && self.fence.generation() == self.scope.observation
    }

    pub(crate) fn ready(&mut self, instant: Instant) {
        self.state = State::AwaitingBarrier;
        self.ready_at = Some(instant);
    }

    pub(crate) fn check_barrier(
        &self,
        barrier: &VerifiedBarrier,
        instant: Instant,
    ) -> Result<(), &'static str> {
        if barrier.instance != self.scope.instance
            || barrier.input_epoch != self.scope.authority_epoch
            || barrier.session != self.authority.session
            || instant >= barrier.until
        {
            return Err("binding-mismatch");
        }
        if self.state != State::AwaitingBarrier
            || barrier.epoch != self.scope.epoch
            || self.ready_at.is_none_or(|ready| barrier.ingress < ready)
            || self.fence.generation() != self.scope.observation
        {
            return Err("stale-epoch");
        }
        Ok(())
    }

    pub(crate) fn opened(&mut self, instant: Instant) -> Result<(), &'static str> {
        self.fence.resume(self.scope.observation)?;
        // A packet queued before barrier acceptance is never new work.
        self.ready_at = Some(instant);
        self.state = State::Ready;
        Ok(())
    }

    pub(crate) fn admit(&mut self, epoch: u32, ingress: Instant) -> Result<(), &'static str> {
        if self.terminal() {
            return Err("revoked");
        }
        if !matches!(self.state, State::Ready | State::RemoteActive) {
            return Err("yielded");
        }
        if epoch != self.scope.epoch || self.ready_at.is_none_or(|ready| ingress < ready) {
            return Err("stale-epoch");
        }
        self.fence.check(self.scope.observation)?;
        self.state = State::RemoteActive;
        Ok(())
    }

    pub(crate) fn terminal(&self) -> bool {
        matches!(self.state, State::TerminalStopped | State::FailedUncertain)
    }

    pub(crate) fn end(&mut self, uncertain: bool) {
        self.fence.end();
        self.ready_at = None;
        if uncertain {
            self.state = State::FailedUncertain;
        } else if !self.terminal() {
            self.state = State::TerminalStopped;
        }
    }
}
