//! Executable examples for proposed ADR 0003. Inputs stand for already verified
//! facts. No wire parser, clock source, attestation or cryptography lives here.

mod recovery;
mod witnesses;

use super::*;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Messaging,
    Admission(Device),
    Media,
}

impl Purpose {
    fn max_age(self) -> Duration {
        Duration::from_secs(match self {
            Self::Messaging => 30,
            Self::Admission(_) | Self::Media => 5,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Scope {
    channel: ChannelId,
    purpose: Purpose,
}

// Symbolic identifiers for distinct challenges within a single session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Challenge(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    scope: Scope,
    challenge: Challenge,
    dispatched: Duration,
}

#[derive(Default)]
struct Session {
    pending: Option<Request>,
    current: Option<Request>,
    last_tick: Duration,
}

impl Session {
    fn advance(&mut self, now: Duration) -> bool {
        if now < self.last_tick {
            *self = Self::default();
            return false;
        }
        self.last_tick = now;
        true
    }

    // One window per operation scope. Losing the session discards both the
    // outstanding challenge and the observation. No freshness is persisted.
    fn use_check(&mut self, scope: Scope, now: Duration) -> bool {
        if !self.advance(now) {
            return false;
        }
        let Some(check) = self.current else {
            return false;
        };
        if now
            .checked_sub(check.dispatched)
            .is_none_or(|age| age >= check.scope.purpose.max_age())
        {
            self.current = None;
            return false;
        }
        if check.scope != scope {
            return false;
        }
        if matches!(scope.purpose, Purpose::Admission(_)) {
            self.current = None;
        }
        true
    }
}

const START: Duration = Duration::from_secs(100);
const ROUND_TRIP: Duration = Duration::from_secs(1);
const TICK: Duration = Duration::from_nanos(1);
const POST: Scope = Scope {
    channel: FIRST,
    purpose: Purpose::Messaging,
};

fn session(scope: Scope) -> Session {
    let mut session = Session {
        pending: Some(Request {
            scope,
            challenge: Challenge(1),
            dispatched: START,
        }),
        ..Session::default()
    };
    session.observe(scope, Challenge(1), START + ROUND_TRIP);
    session
}

#[test]
fn isolation_expires_at_dispatch_plus_the_action_limit() {
    for (purpose, seconds) in [
        (Purpose::Messaging, 30),
        (Purpose::Admission(device(3, 4)), 5),
        (Purpose::Media, 5),
    ] {
        let scope = Scope { purpose, ..POST };
        // Use independent sessions so one-shot admission cannot mask expiry.
        let deadline = START + Duration::from_secs(seconds);
        assert!(session(scope).use_check(scope, deadline.checked_sub(TICK).unwrap()));
        assert!(!session(scope).use_check(scope, deadline));
        assert!(!session(scope).use_check(scope, deadline + ROUND_TRIP));
    }
}

#[test]
fn a_withheld_ban_and_a_known_ban_have_different_stop_times() {
    let mut guild = fixture();
    let before = guild.evaluate().unwrap();
    let sender = device(1, 1);
    guild.members.get_mut(&user(3)).unwrap().banned = true;
    let after = guild.evaluate().unwrap();
    let may_send = |client: &mut Session, policy: &Decision, now| {
        policy.can_post(sender) && client.use_check(POST, now)
    };
    let mut isolated = session(POST);
    let mut informed = session(POST);
    let learned_at = START + Duration::from_secs(2);
    assert!(may_send(&mut isolated, &before[&FIRST], learned_at));
    assert!(!may_send(&mut informed, &after[&FIRST], learned_at));
    // An isolated sender retrying queued work still has the old policy.
    assert!(!may_send(
        &mut isolated,
        &before[&FIRST],
        START + Duration::from_secs(30)
    ));
}

#[test]
fn replay_wrong_scope_timeout_and_outage_do_not_renew_a_window() {
    let mut client = session(POST);
    let refresh = START + Duration::from_secs(15);
    client.observe(POST, Challenge(1), refresh);
    assert!(!client.use_check(POST, START + Duration::from_secs(30)));
    for (scope, challenge, delay) in [
        (POST, Challenge(1), ROUND_TRIP),
        (
            Scope {
                channel: SECOND,
                ..POST
            },
            Challenge(2),
            ROUND_TRIP,
        ),
        (POST, Challenge(2), Duration::from_secs(2)),
    ] {
        let mut client = session(POST);
        client.pending = Some(Request {
            scope: POST,
            challenge: Challenge(2),
            dispatched: refresh,
        });
        client.observe(scope, challenge, refresh + delay);
        assert!(!client.use_check(POST, START + Duration::from_secs(30)));
    }

    let mut client = session(POST);
    client.pending = Some(Request {
        scope: POST,
        challenge: Challenge(3),
        dispatched: refresh,
    });
    assert!(!client.use_check(POST, START + Duration::from_secs(30)));
}

#[test]
fn a_fresh_response_can_renew_only_its_own_scope() {
    let mut client = session(POST);
    let refresh = START + Duration::from_secs(15);
    client.pending = Some(Request {
        scope: POST,
        challenge: Challenge(2),
        dispatched: refresh,
    });
    client.observe(POST, Challenge(2), refresh + ROUND_TRIP);
    let later = START + Duration::from_secs(32);
    assert!(client.use_check(POST, later));
    assert!(!client.use_check(
        Scope {
            channel: SECOND,
            ..POST
        },
        later
    ));
    assert!(!client.use_check(
        Scope {
            purpose: Purpose::Media,
            ..POST
        },
        later
    ));
    assert!(!client.use_check(POST, refresh + Duration::from_secs(30)));
}

#[test]
fn lost_session_and_clock_rollback_require_a_new_check() {
    let mut client = session(POST);
    let later = START + Duration::from_secs(10);
    assert!(client.use_check(POST, later));
    assert!(!client.use_check(POST, later.checked_sub(TICK).unwrap()));
    assert!(!client.use_check(POST, later + ROUND_TRIP));
    let mut restarted = Session::default();
    restarted.observe(POST, Challenge(1), START + ROUND_TRIP);
    assert!(!restarted.use_check(POST, START + ROUND_TRIP));
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CertifiedKey(u64);

#[derive(Clone, Copy, PartialEq, Eq)]
struct PeerBinding {
    channel: ChannelId,
    device: Device,
    key: CertifiedKey,
    challenge: Challenge,
}

#[test]
fn an_attested_profile_requires_exact_evidence_in_addition_to_admission() {
    let mut guild = fixture();
    let peer = device(3, 4);
    first(&mut guild).leaves.remove(&peer);
    let expected = PeerBinding {
        channel: FIRST,
        device: peer,
        key: CertifiedKey(1),
        challenge: Challenge(7),
    };
    let scope = Scope {
        channel: FIRST,
        purpose: Purpose::Admission(peer),
    };
    let mut client = session(scope);
    let mut eligible = |guild: &Guild, proof: Option<PeerBinding>, now| {
        let decision = &guild.evaluate().unwrap()[&FIRST];
        decision.membership.add.contains(&peer)
            && proof == Some(expected)
            && client.use_check(scope, now)
    };
    let now = START + ROUND_TRIP;
    for proof in [
        None,
        Some(PeerBinding {
            device: device(3, 3),
            ..expected
        }),
        Some(PeerBinding {
            key: CertifiedKey(2),
            ..expected
        }),
        Some(PeerBinding {
            channel: SECOND,
            ..expected
        }),
        Some(PeerBinding {
            challenge: Challenge(6),
            ..expected
        }),
    ] {
        assert!(!eligible(&guild, proof, now));
    }
    first(&mut guild).admitted.remove(&peer);
    assert!(!eligible(&guild, Some(expected), now));
    first(&mut guild).admitted.insert(peer);
    assert!(eligible(&guild, Some(expected), now));
    assert!(!eligible(&guild, Some(expected), now));
}
