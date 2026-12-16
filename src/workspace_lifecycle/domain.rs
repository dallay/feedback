//! Pure membership and retention decisions for the Workspace aggregate.

#[derive(Clone, Copy)]
pub(crate) enum Command<'a> {
    Rename(&'a str),
    Leave,
    RemoveMember(u64),
    TransferOwnership(u64),
    DeleteConfirmed,
}

pub(super) const RETENTION_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Owner,
    Member,
}

impl Role {
    pub(super) fn from_storage(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "member" => Some(Self::Member),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Change<'a> {
    Rename(&'a str),
    Remove(u64),
    Transfer(u64),
    Archive,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Denial {
    NotFound,
    InvalidInput,
    LastOwner,
    MembersRemain,
}

pub(super) struct MembershipState {
    pub(super) actor_id: u64,
    pub(super) actor_role: Role,
    pub(super) target_role: Option<Role>,
    pub(super) members: u64,
    pub(super) owners: u64,
}

impl MembershipState {
    pub(super) fn decide<'a>(&self, action: Command<'a>) -> Result<Change<'a>, Denial> {
        if matches!(action, Command::Leave) {
            return if self.actor_role == Role::Owner && self.owners == 1 {
                if self.members == 1 {
                    Ok(Change::Archive)
                } else {
                    Err(Denial::LastOwner)
                }
            } else {
                Ok(Change::Remove(self.actor_id))
            };
        }
        if self.actor_role != Role::Owner {
            return Err(Denial::NotFound);
        }
        match action {
            Command::Rename(name) => {
                let name = name.trim();
                if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
                    Err(Denial::InvalidInput)
                } else {
                    Ok(Change::Rename(name))
                }
            }
            Command::RemoveMember(target) if self.target_role == Some(Role::Member) => Ok(Change::Remove(target)),
            Command::TransferOwnership(target) if target != self.actor_id && self.target_role.is_some() => {
                Ok(Change::Transfer(target))
            }
            Command::DeleteConfirmed if self.members == 1 => Ok(Change::Delete),
            Command::DeleteConfirmed => Err(Denial::MembersRemain),
            _ => Err(Denial::NotFound),
        }
    }
}

pub(super) const fn expires_at(archived_at: i64) -> i64 {
    archived_at.saturating_add(RETENTION_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sole_owner_may_archive_or_delete() {
        let mut state = MembershipState {
            actor_id: 1,
            actor_role: Role::Owner,
            target_role: None,
            members: 2,
            owners: 1,
        };
        assert_eq!(state.decide(Command::Leave), Err(Denial::LastOwner));
        assert_eq!(state.decide(Command::DeleteConfirmed), Err(Denial::MembersRemain));
        state.members = 1;
        assert_eq!(state.decide(Command::Leave), Ok(Change::Archive));
        assert_eq!(state.decide(Command::DeleteConfirmed), Ok(Change::Delete));
        state.actor_role = Role::Member;
        assert_eq!(state.decide(Command::DeleteConfirmed), Err(Denial::NotFound));
    }
}
