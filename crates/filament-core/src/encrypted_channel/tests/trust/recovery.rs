//! Preconditions for the proposed owner-loss path. Each approval represents
//! verified input under the prior policy. No key material or signing code.
use super::{device, fixture, Device, Guild, UserId};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Root(u8);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    user: UserId,
    root: Root,
}

// Identifies one complete, unexpired, scope-bound recovery request. Changing
// the guild, ownership term, predecessor or successor gives a different ID.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Intent(u64);

#[derive(Clone, Copy)]
struct Approval {
    signer: Device,
    root: Root,
    intent: Intent,
}

impl Approval {
    fn identity(self) -> Identity {
        Identity {
            user: self.signer.user,
            root: self.root,
        }
    }

    fn eligible(self, guild: &Guild, expected: Intent) -> bool {
        self.intent == expected
            && guild.members.get(&self.signer.user).is_some_and(|member| {
                !member.banned && member.current_devices.contains(&self.signer.id)
            })
    }
}

struct PriorPolicy {
    trustees: [Identity; 3],
    owner: Identity,
}

impl PriorPolicy {
    // This checks only the approval set. A fresh, finalized governance
    // transition and subsequent MLS reconciliation are separate gates.
    fn approves(
        &self,
        guild: &Guild,
        expected: Intent,
        successor: Identity,
        acceptance: Option<Approval>,
        votes: &[Approval],
    ) -> bool {
        let Some(acceptance) = acceptance else {
            return false;
        };
        let mut users = BTreeSet::from([self.owner.user]);
        let mut roots = BTreeSet::from([self.owner.root]);
        if self.owner.user != guild.owner
            || guild.validate().is_err()
            || !(2..=3).contains(&votes.len())
            || !acceptance.eligible(guild, expected)
            || acceptance.identity() != successor
            || self
                .trustees
                .iter()
                .chain([&successor])
                .any(|person| !users.insert(person.user) || !roots.insert(person.root))
        {
            return false;
        }
        let mut approved = BTreeSet::new();
        votes.iter().all(|vote| {
            self.trustees.contains(&vote.identity())
                && vote.eligible(guild, expected)
                && approved.insert(vote.signer.user)
        })
    }
}

struct Example {
    guild: Guild,
    policy: PriorPolicy,
    votes: [Approval; 3],
    successor: Approval,
}

fn example() -> Example {
    let mut guild = fixture();
    let [a, b, c, successor] = [2_u8, 3, 4, 5].map(|id| {
        let signer = device(id.into(), u128::from(id) + 10);
        guild
            .members
            .entry(signer.user)
            .or_default()
            .current_devices
            .insert(signer.id);
        Approval {
            signer,
            root: Root(id),
            intent: Intent(1),
        }
    });
    let votes = [a, b, c];
    let policy = PriorPolicy {
        trustees: votes.map(Approval::identity),
        owner: Identity {
            user: guild.owner,
            root: Root(1),
        },
    };
    Example {
        guild,
        policy,
        votes,
        successor,
    }
}

#[test]
fn two_distinct_preselected_admins_and_separate_acceptance_are_required() {
    let Example {
        guild,
        policy,
        votes: [a, b, c],
        successor,
    } = example();
    let approves = |votes: &[Approval], acceptance| {
        policy.approves(&guild, Intent(1), successor.identity(), acceptance, votes)
    };
    for pair in [[a, b], [a, c], [b, c]] {
        assert!(approves(&pair, Some(successor)));
        assert!(!approves(&pair, None));
        assert!(!approves(&pair, Some(a)));
    }
    assert!(!approves(&[a], Some(successor)));
    assert!(!approves(&[a, a], Some(successor)));
    assert!(!approves(&[a, successor], Some(successor)));
    assert!(!policy.approves(&guild, Intent(1), a.identity(), Some(a), &[b, c]));
}

#[test]
fn sibling_devices_changed_roots_and_mixed_requests_cannot_complete_recovery() {
    let Example {
        mut guild,
        policy,
        votes: [a, b, c],
        successor,
    } = example();
    let accepts = |guild: &Guild, vote| {
        policy.approves(
            guild,
            Intent(1),
            successor.identity(),
            Some(successor),
            &[b, vote],
        )
    };
    assert!(accepts(&guild, a));
    assert!(!accepts(
        &guild,
        Approval {
            signer: device(3, 4),
            ..b
        }
    ));
    assert!(!accepts(&guild, Approval { root: Root(6), ..a }));
    assert!(!accepts(
        &guild,
        Approval {
            intent: Intent(2),
            ..a
        }
    ));
    guild
        .members
        .get_mut(&a.signer.user)
        .unwrap()
        .current_devices
        .clear();
    assert!(!accepts(&guild, a));
    assert!(accepts(&guild, c));
    guild.owner = a.signer.user;
    assert!(!accepts(&guild, c));
}
