//! Clan and offline mail persistence helpers.

use super::*;

impl SqliteStore {
    pub fn create_clan(&self, leader_id: i64, name: &str) -> Result<u8, String> {
        let nm = name.trim();
        if nm.len() < 3 || nm.len() > 24 {
            return Err("Clan name must be 3-24 characters.".into());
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
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, 4)",
                params![leader_id, cid],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
    }

    pub fn join_clan(&self, char_id: i64, name: &str) -> Result<u8, String> {
        let cid: Option<i64> = self
            .conn
            .query_row("SELECT id FROM clans WHERE name = ?1", params![name.trim()], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(cid) = cid else {
            return Err(format!("Clan '{name}' not found."));
        };
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, 0)",
                params![char_id, cid],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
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

    pub fn deposit_clan_vault(&self, clan_id: i64, amount: u32) -> Result<u32, String> {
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

    pub fn withdraw_clan_vault(&self, clan_id: i64, amount: u32) -> Result<u32, String> {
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

    pub fn upgrade_clan_jewel(&self, clan_id: i64, cost: u32) -> Result<(u32, u32), String> {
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
        self.conn
            .execute(
                "INSERT INTO mail (to_name, from_name, content, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![to, from_name, body, unix_now()],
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
