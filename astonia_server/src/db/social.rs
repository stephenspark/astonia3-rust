//! Clan and offline mail persistence helpers with strict membership/rank authorization.

use super::*;
use crate::security::{MAX_MAIL_BODY_LEN, MAX_MAIL_INBOX};

/// Minimum clan rank required to invite members, withdraw from the vault, or forge Clan Jewels.
pub const CLAN_RANK_OFFICER: i32 = 2;
/// Founder/leader clan rank.
pub const CLAN_RANK_LEADER: i32 = 4;

impl SqliteStore {
    fn is_clan_officer(&self, char_id: i64, clan_id: i64) -> Result<bool, String> {
        let leader_id: Option<i64> = self
            .conn
            .query_row("SELECT leader_id FROM clans WHERE id = ?1", params![clan_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if leader_id == Some(char_id) {
            return Ok(true);
        }
        let rank: Option<i32> = self
            .conn
            .query_row(
                "SELECT rank FROM clan_members WHERE char_id = ?1 AND clan_id = ?2",
                params![char_id, clan_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(rank.unwrap_or(0) >= CLAN_RANK_OFFICER)
    }

    pub fn create_clan(&self, leader_id: i64, name: &str) -> Result<u8, String> {
        let nm = name.trim();
        if nm.len() < 3
            || nm.len() > 24
            || !nm.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_')
        {
            return Err("Clan name must be 3-24 safe ASCII characters.".into());
        }
        if self.get_char_clan_id(leader_id)? != 0 {
            return Err("Leave your current clan before founding a new one.".into());
        }
        self.conn
            .execute(
                "INSERT INTO clans (name, leader_id, created_at) VALUES (?1, ?2, ?3)",
                params![nm, leader_id, unix_now()],
            )
            .map_err(|e| format!("Could not create clan '{nm}': {e}"))?;
        let cid = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, ?3)",
                params![leader_id, cid, CLAN_RANK_LEADER],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
    }

    pub fn invite_to_clan(
        &self,
        actor_id: i64,
        clan_id: i64,
        target_name: &str,
    ) -> Result<String, String> {
        if !self.is_clan_officer(actor_id, clan_id)? {
            return Err("Only clan leaders or officers can invite new members.".into());
        }
        let target: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT id, name FROM characters WHERE name = ?1",
                params![target_name.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((target_id, canonical_name)) = target else {
            return Err(format!("Character '{}' not found.", target_name.trim()));
        };
        if self.get_char_clan_id(target_id)? != 0 {
            return Err(format!("{canonical_name} is already in a clan."));
        }
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_invites (clan_id, char_id, invited_by, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![clan_id, target_id, actor_id, unix_now()],
            )
            .map_err(|e| e.to_string())?;
        Ok(canonical_name)
    }

    pub fn join_clan(&self, char_id: i64, name: &str) -> Result<u8, String> {
        if self.get_char_clan_id(char_id)? != 0 {
            return Err("Leave your current clan before joining another.".into());
        }
        let cid: Option<i64> = self
            .conn
            .query_row("SELECT id FROM clans WHERE name = ?1", params![name.trim()], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(cid) = cid else {
            return Err(format!("Clan '{name}' not found."));
        };
        let invited: Option<i64> = self
            .conn
            .query_row(
                "SELECT clan_id FROM clan_invites WHERE clan_id = ?1 AND char_id = ?2",
                params![cid, char_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if invited.is_none() {
            return Err(format!(
                "You need an invitation from an officer of '{}' before joining.",
                name.trim()
            ));
        }
        self.conn
            .execute(
                "DELETE FROM clan_invites WHERE clan_id = ?1 AND char_id = ?2",
                params![cid, char_id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, 0)",
                params![char_id, cid],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
    }

    pub fn set_clan_member_rank(
        &self,
        actor_id: i64,
        clan_id: i64,
        target_name: &str,
        new_rank: i32,
    ) -> Result<String, String> {
        let leader_id: Option<i64> = self
            .conn
            .query_row("SELECT leader_id FROM clans WHERE id = ?1", params![clan_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if leader_id != Some(actor_id) {
            return Err("Only the clan leader can change member ranks.".into());
        }
        let target: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT c.id, c.name FROM clan_members m
                 JOIN characters c ON c.id = m.char_id
                 WHERE m.clan_id = ?1 AND c.name = ?2",
                params![clan_id, target_name.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((target_id, canonical)) = target else {
            return Err(format!("'{}' is not in your clan.", target_name.trim()));
        };
        if target_id == actor_id {
            return Err("You cannot change your own leader rank.".into());
        }
        let clamped = new_rank.clamp(0, CLAN_RANK_LEADER - 1);
        self.conn
            .execute(
                "UPDATE clan_members SET rank = ?1 WHERE char_id = ?2 AND clan_id = ?3",
                params![clamped, target_id, clan_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(canonical)
    }

    pub fn kick_clan_member(
        &self,
        actor_id: i64,
        clan_id: i64,
        target_name: &str,
    ) -> Result<(i64, String), String> {
        if !self.is_clan_officer(actor_id, clan_id)? {
            return Err("Only clan leaders or officers can kick members.".into());
        }
        let leader_id: Option<i64> = self
            .conn
            .query_row("SELECT leader_id FROM clans WHERE id = ?1", params![clan_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let target: Option<(i64, String, i32)> = self
            .conn
            .query_row(
                "SELECT c.id, c.name, m.rank FROM clan_members m
                 JOIN characters c ON c.id = m.char_id
                 WHERE m.clan_id = ?1 AND c.name = ?2",
                params![clan_id, target_name.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((target_id, canonical, target_rank)) = target else {
            return Err(format!("'{}' is not in your clan.", target_name.trim()));
        };
        if Some(target_id) == leader_id
            || (leader_id != Some(actor_id) && target_rank >= CLAN_RANK_OFFICER)
        {
            return Err("You lack permission to kick that member.".into());
        }
        self.conn
            .execute(
                "DELETE FROM clan_members WHERE char_id = ?1 AND clan_id = ?2",
                params![target_id, clan_id],
            )
            .map_err(|e| e.to_string())?;
        Ok((target_id, canonical))
    }

    pub fn leave_clan(&self, char_id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM clan_members WHERE char_id = ?1", params![char_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_char_clan_id(&self, char_id: i64) -> Result<u8, String> {
        let cid: Option<i64> = self
            .conn
            .query_row(
                "SELECT clan_id FROM clan_members WHERE char_id = ?1",
                params![char_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(cid.map(|v| v.clamp(0, 250) as u8).unwrap_or(0))
    }

    pub fn get_clan_info(&self, clan_id: i64) -> Result<Option<ClanInfo>, String> {
        let row: Option<(i64, String, i64, i64, i64)> = self
            .conn
            .query_row(
                "SELECT id, name, leader_id, vault_gold, jewels FROM clans WHERE id = ?1",
                params![clan_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((id, name, leader_id, vault_gold, jewels)) = row else {
            return Ok(None);
        };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.name, m.rank FROM clan_members m
                 JOIN characters c ON c.id = m.char_id
                 WHERE m.clan_id = ?1 ORDER BY m.rank DESC, c.name ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut members = Vec::new();
        for m in rows {
            members.push(m.map_err(|e| e.to_string())?);
        }
        Ok(Some(ClanInfo {
            id,
            name,
            leader_id,
            vault_gold: vault_gold.max(0) as u32,
            jewels: jewels.clamp(0, 10) as u32,
            members,
        }))
    }

    pub fn deposit_clan_vault(
        &self,
        actor_id: i64,
        clan_id: i64,
        amount: u32,
    ) -> Result<u32, String> {
        let in_clan = self.get_char_clan_id(actor_id)? as i64 == clan_id;
        if !in_clan {
            return Err("You are not a member of that clan.".into());
        }
        self.conn
            .execute(
                "UPDATE clans SET vault_gold = vault_gold + ?1 WHERE id = ?2",
                params![amount as i64, clan_id],
            )
            .map_err(|e| e.to_string())?;
        let bal: i64 = self
            .conn
            .query_row("SELECT vault_gold FROM clans WHERE id = ?1", params![clan_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(bal.max(0) as u32)
    }

    pub fn withdraw_clan_vault(
        &self,
        actor_id: i64,
        clan_id: i64,
        amount: u32,
    ) -> Result<u32, String> {
        if !self.is_clan_officer(actor_id, clan_id)? {
            return Err("Only clan leaders or officers can withdraw from the Clan Vault.".into());
        }
        let cur: i64 = self
            .conn
            .query_row("SELECT vault_gold FROM clans WHERE id = ?1", params![clan_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if (cur.max(0) as u32) < amount {
            return Err(format!("Clan vault only holds {} Gold.", cur.max(0)));
        }
        let next = (cur - amount as i64).max(0);
        self.conn
            .execute("UPDATE clans SET vault_gold = ?1 WHERE id = ?2", params![next, clan_id])
            .map_err(|e| e.to_string())?;
        Ok(next as u32)
    }

    pub fn upgrade_clan_jewel(
        &self,
        actor_id: i64,
        clan_id: i64,
        cost: u32,
    ) -> Result<(u32, u32), String> {
        if !self.is_clan_officer(actor_id, clan_id)? {
            return Err("Only clan leaders or officers can forge Clan Jewels.".into());
        }
        let (vault, jewels): (i64, i64) = self
            .conn
            .query_row(
                "SELECT vault_gold, jewels FROM clans WHERE id = ?1",
                params![clan_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        if jewels >= 10 {
            return Err("Your clan already has the maximum 10 Clan Jewels (+10 bonus).".into());
        }
        if (vault.max(0) as u32) < cost {
            return Err(format!(
                "Forging a Clan Jewel requires {cost} Gold in the Clan Vault (have {}).",
                vault.max(0)
            ));
        }
        let new_vault = (vault - cost as i64).max(0);
        let new_jewels = jewels + 1;
        self.conn
            .execute(
                "UPDATE clans SET vault_gold = ?1, jewels = ?2 WHERE id = ?3",
                params![new_vault, new_jewels, clan_id],
            )
            .map_err(|e| e.to_string())?;
        Ok((new_jewels as u32, new_vault as u32))
    }

    pub fn send_mail(&self, from_name: &str, to_name: &str, content: &str) -> Result<(), String> {
        let to = to_name.trim();
        let body = content.trim();
        if to.is_empty() || body.is_empty() {
            return Err("Recipient and message cannot be empty.".into());
        }
        if body.len() > MAX_MAIL_BODY_LEN {
            return Err(format!("Mail message cannot exceed {MAX_MAIL_BODY_LEN} characters."));
        }
        let recipient: Option<String> = self
            .conn
            .query_row("SELECT name FROM characters WHERE name = ?1", params![to], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(canonical_to) = recipient else {
            return Err(format!("Recipient '{to}' does not exist."));
        };
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM mail WHERE to_name = ?1", params![canonical_to], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        if count as usize >= MAX_MAIL_INBOX {
            return Err(format!("{canonical_to}'s mailbox is full ({MAX_MAIL_INBOX} max)."));
        }
        self.conn
            .execute(
                "INSERT INTO mail (to_name, from_name, content, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![canonical_to, from_name, body, unix_now()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_mail(&self, to_name: &str) -> Result<Vec<MailEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, from_name, content, created_at FROM mail
                 WHERE to_name = ?1 ORDER BY id DESC LIMIT 20",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![to_name.trim()], |r| {
                Ok(MailEntry {
                    id: r.get(0)?,
                    sender: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn clear_mail(&self, to_name: &str) -> Result<usize, String> {
        self.conn
            .execute("DELETE FROM mail WHERE to_name = ?1", params![to_name.trim()])
            .map_err(|e| e.to_string())
    }
}
