//! Count matching replies after independent validation of finality and authority.
use super::{Challenge, Duration, Request, Scope, Session, POST, ROUND_TRIP, START, TICK};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Witness(u8);

const PINNED: [Witness; 4] = [Witness(1), Witness(2), Witness(3), Witness(4)];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Configuration(u64);

/// Symbolic reference to the complete snapshot including all required heads.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FinalizedView(u64);

#[derive(Clone, Copy)]
struct Reply {
    witness: Witness,
    configuration: Configuration,
    view: FinalizedView,
    scope: Scope,
    challenge: Challenge,
}

fn matching(scope: Scope, challenge: Challenge) -> [Reply; 4] {
    PINNED.map(|witness| Reply {
        witness,
        configuration: Configuration(1),
        view: FinalizedView(1),
        scope,
        challenge,
    })
}

impl Session {
    pub(super) fn observe(&mut self, scope: Scope, challenge: Challenge, now: Duration) {
        self.finish_round(&matching(scope, challenge), now);
    }

    // The caller has validated authority, signatures, finality and continuity.
    // A single uncorroborated claim is distinct from proof of a fork.
    fn finish_round(&mut self, replies: &[Reply], now: Duration) {
        if !self.advance(now) {
            return;
        }
        let Some(sent) = self.pending.take() else {
            return;
        };
        if replies.len() > PINNED.len()
            || now
                .checked_sub(sent.dispatched)
                .is_none_or(|delay| delay >= Duration::from_secs(2))
        {
            return;
        }
        let quorum = replies.iter().any(|candidate| {
            let signers: BTreeSet<_> = replies
                .iter()
                .filter(|reply| {
                    PINNED.contains(&reply.witness)
                        && reply.configuration == Configuration(1)
                        && reply.view == candidate.view
                        && reply.scope == sent.scope
                        && reply.challenge == sent.challenge
                })
                .map(|reply| reply.witness)
                .collect();
            signers.len() >= 3
        });
        if quorum {
            self.current = Some(sent);
        }
    }
}

fn round(replies: &[Reply], delay: Duration) -> bool {
    let mut client = Session {
        pending: Some(Request {
            scope: POST,
            challenge: Challenge(1),
            dispatched: START,
        }),
        ..Session::default()
    };
    client.finish_round(replies, START + delay);
    client.use_check(POST, START + delay)
}

#[test]
fn every_three_witness_subset_can_renew_but_no_pair_can() {
    let all = matching(POST, Challenge(1));
    for mask in 0_u8..16 {
        let replies: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, &reply)| reply)
            .collect();
        assert_eq!(round(&replies, ROUND_TRIP), mask.count_ones() >= 3);
    }
}

#[test]
fn never_pool_duplicates_unpinned_signers_old_rounds_or_different_heads() {
    let [a, b, c, d] = matching(POST, Challenge(1));
    for other in [
        a,
        Reply {
            witness: Witness(5),
            ..c
        },
        Reply {
            challenge: Challenge(2),
            ..c
        },
        Reply {
            configuration: Configuration(2),
            ..c
        },
        Reply {
            view: FinalizedView(2),
            ..c
        },
    ] {
        assert!(!round(&[a, b, other], ROUND_TRIP));
        assert!(round(&[a, b, other, d], ROUND_TRIP));
    }
    let split = [
        a,
        b,
        Reply {
            view: FinalizedView(2),
            ..c
        },
        Reply {
            view: FinalizedView(2),
            ..d
        },
    ];
    assert!(!round(&split, ROUND_TRIP));
    let advanced = [
        a,
        Reply {
            view: FinalizedView(2),
            ..b
        },
        split[2],
        split[3],
    ];
    assert!(round(&advanced, ROUND_TRIP));
    assert!(!round(&[a, b, c, d, a], ROUND_TRIP));
}

#[test]
fn third_confirmation_must_arrive_within_the_original_round() {
    let replies = matching(POST, Challenge(1));
    let timeout = Duration::from_secs(2);
    assert!(round(&replies[..3], timeout.checked_sub(TICK).unwrap()));
    assert!(!round(&replies[..3], timeout));
    let mut client = super::session(POST);
    let refresh = START + Duration::from_secs(15);
    client.pending = Some(Request {
        scope: POST,
        challenge: Challenge(2),
        dispatched: refresh,
    });
    let next = matching(POST, Challenge(2));
    client.finish_round(&next[..2], refresh + ROUND_TRIP);
    assert!(client.use_check(POST, START + Duration::from_secs(29)));
    assert!(!client.use_check(POST, START + Duration::from_secs(30)));
}

#[test]
fn staggered_clients_stop_on_their_own_deadlines_during_a_partition() {
    // Synthetic clock trace, with one unavailable witness followed by two.
    // Every client has its own session and an independent dispatch time.
    use super::Purpose;
    for leaves in [2_u64, 20, 200] {
        for (purpose, interval, limit) in [(Purpose::Messaging, 15, 30), (Purpose::Media, 2, 5)] {
            let scope = Scope { purpose, ..POST };
            let mut clients = Vec::new();
            for i in 0..leaves {
                let dispatched = START + Duration::from_millis(i * 5);
                let challenge = Challenge(i + 1);
                let mut client = Session {
                    pending: Some(Request {
                        scope,
                        challenge,
                        dispatched,
                    }),
                    ..Session::default()
                };
                let delay = Duration::from_millis(50 + (i * 97) % 1_950);
                client.finish_round(&matching(scope, challenge)[..3], dispatched + delay);
                assert!(client.use_check(scope, dispatched + delay));
                clients.push((client, dispatched));
            }
            for (mut client, dispatched) in clients {
                let refresh = dispatched + Duration::from_secs(interval);
                let challenge = Challenge(leaves + 1);
                client.pending = Some(Request {
                    scope,
                    challenge,
                    dispatched: refresh,
                });
                client.finish_round(&matching(scope, challenge)[..2], refresh + ROUND_TRIP);
                let deadline = dispatched + Duration::from_secs(limit);
                assert!(client.use_check(scope, deadline.checked_sub(TICK).unwrap()));
                assert!(!client.use_check(scope, deadline));
            }
        }
    }
}
