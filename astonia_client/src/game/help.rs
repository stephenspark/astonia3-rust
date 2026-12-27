//! In-game help topics and controls reference data.

pub const HELP_TOPIC_TITLES: [&str; 23] = [
    "Accounts",
    "Alias",
    "Banking / Base-Mod",
    "Chat & Clans",
    "Colors",
    "Commands",
    "Dying",
    "Enhancing",
    "Fighting",
    "Gold",
    "Items",
    "Karma",
    "Leaving / Light / Look",
    "Mirrors",
    "Directions / Neg. Exp",
    "PK / Pents",
    "Quests / Questions",
    "Reading",
    "Saves / Scamming",
    "Shops / Skills / Spells",
    "Staffers",
    "Talking / Teleport",
    "Walking",
];

pub const HELP_CONTROLS: [(&str, &str); 12] = [
    ("LMB / RMB", "Walk, Use / Look"),
    ("Shift+LMB", "Take / Drop / Use"),
    ("Ctrl+LMB", "Attack / Give"),
    ("E / G / M", "Interact / Loot / Map"),
    ("I / K / C", "Bag / Skills / Actions"),
    ("1-4 / F1-F4", "Bag Quickslots"),
    ("F5-F7", "FX / Interp / FPS"),
    ("Tab / Space", "Target / Attack Lock"),
    ("Enter / Esc", "Chat Focus / Close UI"),
    ("F8 / F9 / Alt", "Walls / View / Labels"),
    ("F11 / F12", "Fullscreen / Menu"),
    ("/sortbag", "Sort Bag (/autoloot)"),
];

pub fn help_page_sections(nr: i32) -> &'static [(&'static str, &'static str)] {
    match nr {
        2 => &[
            (
                "Accounts",
                "It is your responsibility to store your account in a safe place. If someone steals or messes with your account, you're still responsible. If you lose your password, it can only be sent to your account's e-mail address.",
            ),
            (
                "Account Payments",
                "If you are having trouble with account payments, please contact the game administrator.",
            ),
            (
                "Account Sharing",
                "When you share accounts with another player, you risk losing your characters and equipment, or having your account locked. Be wise, don't share!",
            ),
        ],
        3 => &[
            (
                "Alias Commands",
                "Store up to 32 repeated phrases as aliases with:\n/alias <name> <phrase>",
            ),
            (
                "Example",
                "To say \"Let's go penting today!\" whenever you type p1:\n/alias p1 Let's go penting today!",
            ),
            (
                "Delete an Alias",
                "Type /alias to list your aliases, then type /alias <name> to remove one.",
            ),
        ],
        4 => &[
            (
                "Banking",
                "Money and items can be stored in the Imperial Bank at any town. SHIFT + LEFT CLICK on the bank cabinet to open your Depot item locker. Only gold coins can be deposited.",
            ),
            (
                "Base / Mod Values",
                "Attributes and skills show two numbers: base (raised directly) and modified (base plus attribute/item bonuses). Items cannot raise any skill or spell more than 50% above its base value.",
            ),
        ],
        5 => &[
            (
                "Chat & Party",
                "Type and press ENTER to speak nearby, /shout <msg> globally, /tell <player> <msg> privately, or /p <msg> in party chat.",
            ),
            (
                "Party Co-op",
                "Use /party invite <player>, /party accept, /party leave, or /party to share bonus EXP and quest kills with nearby allies.",
            ),
            (
                "Clans & Vault",
                "Use /clan create <name>, /clan join <name>, /clan deposit <n>, /clan withdraw <n>, /clan upgrade (forges Clan Jewels for +stats), and /clan say <msg>.",
            ),
        ],
        6 => &[
            (
                "Matte Colors",
                "Type /col1 to open the Color Toolbox. The three circles select shirt, pants/skirt, and hair/cap colors. Adjust the RGB bars, then click Exit.",
            ),
            (
                "Glossy Colors",
                "Add 31 to the red (R) value (base 1-31) using chat commands:\n/col1 <R> <G> <B>  shirt color\n/col2 <R> <G> <B>  pants / cape\n/col3 <R> <G> <B>  hair / cap",
            ),
        ],
        7 => &[
            (
                "Core Commands",
                "/help, /stats, /pos, /who, /quests, /rates, /teleport, /depot, /bank, /deposit <n>, /withdraw <n>, /pay <player> <amt>",
            ),
            (
                "Classes, Crafting & Arena",
                "/seyan (Lv.10+ hybrid class), /prof train <name>, /brew healing|mana|combo|elixir, /enhance, /arena [lvl], /duel <player|accept|forfeit>",
            ),
            (
                "Companion",
                "/companion warrior|mage|seyan|aggressive|defensive|passive|dismiss (persists across logins).",
            ),
        ],
        8 => &[
            (
                "Dying",
                "When you die, you return to your last blue rest square. If you had no Save, your items stay on your corpse for 30 minutes before disappearing.",
            ),
            (
                "Corpse Access",
                "Allow another player to retrieve items from your corpse with:\n/allow <player name>\nQuest items and keys can only be retrieved by you.",
            ),
        ],
        9 => &[
            (
                "Enhancing Equipment",
                "Silver and gold nuggets from mines enhance gear. Silver must be applied first (+1 to all stats), then gold (+1 more). Further upgrades require orbs or welds.",
            ),
            (
                "Formula & Level",
                "Needed nuggets: (highest stat + 1) x 100.\nSilvering or gilding increases an item's level requirement (e.g. Lv.20 becomes Lv.30).",
            ),
        ],
        10 => &[(
            "Fighting",
            "Hover over the character you want to attack and press CTRL + LEFT CLICK.",
        )],
        11 => &[(
            "Gold",
            "Gold and silver are the currency units. Click your gold counter and drag upward to pick up the desired amount, then CTRL + LEFT CLICK on another player to give it.",
        )],
        12 => &[
            (
                "Items",
                "SHIFT + LEFT CLICK picks up or uses items on the ground and loots corpses. LEFT CLICK uses items in your bag. Drag an item onto someone with CTRL + LEFT CLICK to give it.",
            ),
            (
                "Restrictions",
                "Some items have level, skill, or class restrictions (e.g., mages cannot wield swords). RIGHT CLICK any item to inspect its stats and requirements.",
            ),
        ],
        13 => &[(
            "Karma",
            "Karma measures rule compliance. All players begin at 0; punishments lower karma (e.g., Level 1 punishment drops karma to -1).",
        )],
        14 => &[
            (
                "Leaving the Game",
                "Press F12 and click Logout (Return to Login) or Quit Game. Press Esc to close any open menu or drawer.",
            ),
            (
                "Light",
                "Equip a torch and LEFT CLICK it to light your way in dark dungeons. Carry extras.",
            ),
            (
                "Looking",
                "CTRL + RIGHT CLICK inspects a character. SHIFT + RIGHT CLICK inspects ground items. RIGHT CLICK inspects bag, equipment, or shop items.",
            ),
        ],
        15 => &[(
            "Mirrors",
            "Each area can host up to 26 mirrors (M1 to M26). CTRL + RIGHT CLICK yourself to see your current mirror. Use a Teleport Station to switch mirrors and meet friends.",
        )],
        16 => &[
            (
                "Navigational Directions",
                "Compass directions match the screen: North is up, East is right, South is down, West is left.",
            ),
            (
                "Negative Experience",
                "Dying costs experience points. Repeated deaths create Negative Experience, which must be worked off before leveling resumes.",
            ),
        ],
        17 => &[
            (
                "Arena & Duels",
                "Visit Aston's Arenamaster/Arenamanager and say \"fight\" or run /arena [lvl] for PvE trials that drop Bronze/Silver/Gold Chips. Use /duel <player> for safe PvP sparring.",
            ),
            (
                "Pentagram Quest",
                "Open to Lv.10+ players southeast of Aston's blue squares. Touch pentagrams while fighting demons to solve the floor for XP and Gold — progress displays live on your HUD.",
            ),
        ],
        18 => &[
            (
                "Quests",
                "Start by finding Lydia in the grey building across from Cameron's fortress. Say \"hi\" or \"<name> repeat\" to NPCs to receive quests and clues.",
            ),
            (
                "Questions",
                "Admin/Staff names appear in ALL CAPS (e.g. \"COLOMAN\"). Ask them if you get stuck in-game.",
            ),
        ],
        19 => &[(
            "Reading",
            "Use SHIFT + LEFT CLICK to read books, and SHIFT + RIGHT CLICK to read signs.",
        )],
        20 => &[
            (
                "Saves",
                "Each level grants a Save (up to 10 stored). If you die with a Save, you keep your equipment and avoid Negative Experience.",
            ),
            (
                "Scamming",
                "Never share your password or drop items on the ground to trade. Always trade using an NPC Trader near town banks. Hold onto valuable welds until you know their worth.",
            ),
        ],
        21 => &[
            (
                "Shops",
                "Right-click or interact with a merchant to open their shop. LEFT CLICK a shop slot to buy, LEFT CLICK a shop slot while holding an item to sell it, or SHIFT + LEFT CLICK bag items to fast-sell.",
            ),
            (
                "Skills & Stats",
                "Blue tracks mean you have enough XP to raise a stat (click any skill row). Red tracks show progress toward the next raise.",
            ),
            (
                "Spells",
                "Press ALT + 1..9 (or click the Spell Bar) to cast spells. Mages can cast Heal/Bless on allies, and Warriors trigger Warcry with ALT + 8.",
            ),
        ],
        22 => &[(
            "Staffers",
            "Staffers help keep the game running smoothly and answer player questions. Real admins have ALL CAPS names.",
        )],
        23 => &[
            (
                "Talking",
                "Press ENTER to focus chat, type to speak nearby, /shout <msg> globally, /tell <player> <msg> privately, or PAGE UP / PAGE DOWN to scroll chat.",
            ),
            (
                "Teleport Stations",
                "SHIFT + LEFT CLICK a Teleport Station to open the map and travel to any unlocked station.",
            ),
        ],
        24 => &[("Walking", "Move your cursor to your destination and LEFT CLICK to walk.")],
        _ => &[],
    }
}
