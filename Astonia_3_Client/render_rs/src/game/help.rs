//! In-game help pages (do_display_help).
//! Direct ABI-compatible port of do_display_help in Astonia_3_Client/moac/game.c.

use crate::display::text::dd_drawtext_break;
use crate::gui::state::GUI_COLORS;
use std::ffi::c_char;

#[inline]
fn draw(x: i32, y: i32, breakx: i32, color: u16, flags: i32, text: &'static [u8]) -> i32 {
    dd_drawtext_break(x, y, breakx, color, flags, text.as_ptr() as *const c_char)
}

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
    ("LMB", "Walk / Use Bag"),
    ("RMB", "Look Ground / Item"),
    ("Shift+LMB", "Take / Drop / Use"),
    ("Shift+RMB", "Look World Item"),
    ("Ctrl+LMB", "Attack / Give"),
    ("Ctrl+RMB", "Look Character"),
    ("F1 - F4", "Bag Quickslots"),
    ("F5 / F6 / F7", "Fast / Walk / Stealth"),
    ("Tab", "Repeat Last Tell"),
    ("PgUp / PgDn", "Scroll Chat"),
    ("F8 / Alt", "Walls / Plates"),
    ("F11 / F12", "Help / Menu"),
];

pub fn help_page_sections(nr: i32) -> &'static [(&'static str, &'static str)] {
    match nr {
        2 => &[
            ("Accounts", "It is your responsibility to store your account in a safe place. If someone steals or messes with your account, you're still responsible. If you lose your password, it can only be sent to your account's e-mail address."),
            ("Account Payments", "If you are having trouble with account payments, please contact the game administrator."),
            ("Account Sharing", "When you share accounts with another player, you risk losing your characters and equipment, or having your account locked. Be wise, don't share!"),
        ],
        3 => &[
            ("Alias Commands", "Store up to 32 repeated phrases as aliases with:\n/alias <name> <phrase>"),
            ("Example", "To say \"Let's go penting today!\" whenever you type p1:\n/alias p1 Let's go penting today!"),
            ("Delete an Alias", "Type /alias to list your aliases, then type /alias <name> to remove one."),
        ],
        4 => &[
            ("Banking", "Money and items can be stored in the Imperial Bank at any town. SHIFT + LEFT CLICK on the bank cabinet to open your Depot item locker. Only gold coins can be deposited."),
            ("Base / Mod Values", "Attributes and skills show two numbers: base (raised directly) and modified (base plus attribute/item bonuses). Items cannot raise any skill or spell more than 50% above its base value."),
        ],
        5 => &[
            ("Chat and Channels", "Type and press ENTER to speak nearby. Use /c2 <msg> for the global Gossip channel, /tell <player> <msg> for private messages, and PAGE UP / PAGE DOWN to scroll chat."),
            ("Channel Commands", "Use /channels to list channels, /join <number> to join, and /leave <number> to leave."),
            ("Clans", "Type /clan to view the list of clans in the game."),
        ],
        6 => &[
            ("Matte Colors", "Type /col1 to open the Color Toolbox. The three circles select shirt, pants/skirt, and hair/cap colors. Adjust the RGB bars, then click Exit."),
            ("Glossy Colors", "Add 31 to the red (R) value (base 1-31) using chat commands:\n/col1 <R> <G> <B>  shirt color\n/col2 <R> <G> <B>  pants / cape\n/col3 <R> <G> <B>  hair / cap"),
        ],
        7 => &[
            ("Commands", "Type /help for all available commands, and /status for optional gameplay toggles."),
            ("Complaints / Harassment", "Use /complain <player> <reason> to report harassment (sends the last 80 chat lines). Use /ignore <name> to mute a player."),
        ],
        8 => &[
            ("Dying", "When you die, you return to your last blue rest square. If you had no Save, your items stay on your corpse for 30 minutes before disappearing."),
            ("Corpse Access", "Allow another player to retrieve items from your corpse with:\n/allow <player name>\nQuest items and keys can only be retrieved by you."),
        ],
        9 => &[
            ("Enhancing Equipment", "Silver and gold nuggets from mines enhance gear. Silver must be applied first (+1 to all stats), then gold (+1 more). Further upgrades require orbs or welds."),
            ("Formula & Level", "Needed nuggets: (highest stat + 1) x 100.\nSilvering or gilding increases an item's level requirement (e.g. Lv.20 becomes Lv.30)."),
        ],
        10 => &[
            ("Fighting", "Hover over the character you want to attack and press CTRL + LEFT CLICK."),
        ],
        11 => &[
            ("Gold", "Gold and silver are the currency units. Click your gold counter and drag upward to pick up the desired amount, then CTRL + LEFT CLICK on another player to give it."),
        ],
        12 => &[
            ("Items", "SHIFT + LEFT CLICK picks up or uses items on the ground and loots corpses. LEFT CLICK uses items in your bag. Drag an item onto someone with CTRL + LEFT CLICK to give it."),
            ("Restrictions", "Some items have level, skill, or class restrictions (e.g., mages cannot wield swords). RIGHT CLICK any item to inspect its stats and requirements."),
        ],
        13 => &[
            ("Karma", "Karma measures rule compliance. All players begin at 0; punishments lower karma (e.g., Level 1 punishment drops karma to -1)."),
        ],
        14 => &[
            ("Leaving the Game", "Stand on a blue rest tile and press F12 to log out safely. Logging out elsewhere leaves your character vulnerable for 5 minutes."),
            ("Light", "Equip a torch and LEFT CLICK it to light your way in dark dungeons. Carry extras."),
            ("Looking", "CTRL + RIGHT CLICK inspects a character. SHIFT + RIGHT CLICK inspects ground items. RIGHT CLICK inspects bag, equipment, or shop items."),
        ],
        15 => &[
            ("Mirrors", "Each area can host up to 26 mirrors (M1 to M26). CTRL + RIGHT CLICK yourself to see your current mirror. Use a Teleport Station to switch mirrors and meet friends."),
        ],
        16 => &[
            ("Navigational Directions", "Compass directions match the screen: North is up, East is right, South is down, West is left."),
            ("Negative Experience", "Dying costs experience points. Repeated deaths create Negative Experience, which must be worked off before leveling resumes."),
        ],
        17 => &[
            ("Player Killing (PK)", "Level 10+ players can toggle PK with /playerkiller and target PKers with /hate <name>. PK status can only be turned off 4 weeks after your last kill."),
            ("Pentagram Quest", "Open to Lv.10+ players southeast of Aston's blue squares. SHIFT + RIGHT CLICK doors to check level ranges. Touch pentagrams while fighting demons to solve the floor for XP."),
        ],
        18 => &[
            ("Quests", "Start by finding Lydia in the grey building across from Cameron's fortress. Say \"hi\" or \"<name> repeat\" to NPCs to receive quests and clues."),
            ("Questions", "Admin/Staff names appear in ALL CAPS (e.g. \"COLOMAN\"). Ask them if you get stuck in-game."),
        ],
        19 => &[
            ("Reading", "Use SHIFT + LEFT CLICK to read books, and SHIFT + RIGHT CLICK to read signs."),
        ],
        20 => &[
            ("Saves", "Each level grants a Save (up to 10 stored). If you die with a Save, you keep your equipment and avoid Negative Experience."),
            ("Scamming", "Never share your password or drop items on the ground to trade. Always trade using an NPC Trader near town banks. Hold onto valuable welds until you know their worth."),
        ],
        21 => &[
            ("Shops", "Say \"trade <merchant>\" to open a shop. RIGHT CLICK to inspect, LEFT CLICK shop items to buy, or LEFT CLICK bag items to sell."),
            ("Skills & Stats", "Blue tracks mean you have enough XP to raise a stat (click the emerald/diamond pip). Red tracks show progress toward the next raise."),
            ("Spells", "Hold ALT and press the spell hotkey number shown on screen. Mages can cast Bless on allies with CTRL + 6. Warriors trigger Warcry with ALT + 8."),
        ],
        22 => &[
            ("Staffers", "Staffers help keep the game running smoothly and answer player questions. Real admins have ALL CAPS names."),
        ],
        23 => &[
            ("Talking", "Type normally to speak nearby, /c2 <msg> for global Gossip, and PAGE UP / PAGE DOWN to scroll chat."),
            ("Teleport Stations", "SHIFT + LEFT CLICK a Teleport Station to open the map and travel to any station you have previously visited on foot."),
        ],
        24 => &[
            ("Walking", "Move your cursor to your destination and LEFT CLICK to walk."),
        ],
        _ => &[],
    }
}

#[allow(unused_assignments, unused_variables)]
pub fn do_display_help(nr: i32) -> i32 {
    let mut y: i32 = 45;
    let mut oldy: i32 = 45;

    match nr {
        1 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Help Index\0");
            y += 15;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Fast Help\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Walk: LEFT-CLICK\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Look on Ground:  RIGHT-CLICK\0");
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Take/Drop/Use: SHIFT LEFT-CLICK\0",
            );
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Look at Item: SHIFT RIGHT-CLICK\0",
            );
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Attack/Give: CTRL LEFT-CLICK\0");
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Look at Character: CTRL RIGHT-CLICK\0",
            );
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Use Item in Inventory: LEFT-CLICK or F1...F4\0",
            );
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Fast/Normal/Stealth: F5/F6/F7\0");
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Scroll Chat Window: PAGE-UP/PAGE-DOWN\0",
            );
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Repeat last Tell: TAB\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Close Help: F11\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Show Walls: F8\0");
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Quit Game: F12 - preferably on blue square\0",
            );
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Assign Wheel Button: Use Wheel\0",
            );
            y += 10;
            oldy = y;
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* A\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* A\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* B\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* C\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* C\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* C\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* D\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* E\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* F\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* G\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* I\0");
            y = draw(10, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* K\0");
            y = oldy;
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* L\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* M\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* N\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* P\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* Q\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* R\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* S\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* S\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* S\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* T\0");
            y = draw(110, y, 202, unsafe { GUI_COLORS.lightblue }, 0, b"* W\0");
        }
        2 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Accounts\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"It is your responsibility to store your account in a safe place. If someone steals or messes with your account, you're still responsible. If you manage to lose your account, it is lost. If you lose your password, the only thing we can do is send it to your account's e-mail address. If that e-mail address turns out to be wrong or doesn't exist, there is nothing more we can do for you.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Account Payments\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"If you are having trouble with your account payments, or if you have questions concerning account payments, please write cash@astonia.com.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Account Sharing\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"When you share accounts with another player, you are risking the security of your game characters and their equipment.  In most cases of account sharing, characters are stripped of their equipment and their game gold by the one(s) that the account is being shared with.  Characters can end up locked or banned from the game, or with negative leveling experience.  Be wise, don't share!\0");
            y += 10;
        }
        3 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Alias commands\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Text phrases that you use repeatedly can be stored as Alias commands and retrieved with a few characters. You can store up to 32 alias commands. To store an alias command, you first have to pick a phrase to store, then give that phrase a name. The alias command for storing text is: /alias <alias phrase name> <phrase>\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"For example, to get the phrase, \"Let's go penting today!\", whenever you type p1, you'd type: /alias p1 Let's go penting today!\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To delete an alias, first type: /alias to bring up your list of aliases.  Choose which alias you want to delete, then type:  /alias <name of alias>.\0");
            y += 10;
        }
        4 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Banking\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Money and items can be stored in the Imperial Bank.  You have one account per character, and you can access your account at any bank.  SHIFT + LEFT CLICK on the cabinet in the bank to access your Depot (item storage locker).  Only gold coins can be deposited in your account or depot - silver coins cannot be deposited.  Talk to the banker to get more information about banking.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Base/Mod Values\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"All your attributes and skills show two values:  the first one is the base value (it shows how much you have raised it); the second is the modified (mod) value.  It consists of the base value, plus bonuses from your base attributes and special items.  No skill or spell values can be raised through items by more than 50% of its base value.\0");
            y += 10;
        }
        5 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Chat and Channels\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Everything you hear and say is displayed in the chat window at the bottom of your screen.  To talk to a character standing next to you, just type what you'd like to say and hit ENTER.  To say something in the general chat channel (the \"Gossip\" channel) which will be heard by all other players, type:  /c2 <your message> and hit ENTER.  Use the PAGE UP and PAGE DOWN keys on your keyboard to scroll the chat window up and down.  To see a list of channels in the game, type:  /channels.  To join a channel, type:  /join <channel number>.  To leave a channel, type:  /leave <channel number>.  Spamming, offensive language, and disruptive chatter is not allowed.  To send a message to a particular player, type:  /tell <player name> and then your message.  Nobody else will hear what you said.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Clans\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"There is detailed information about clans in the Game Manual at www.astonia.com. To see a list of clans in the game, type: /clan.\0");
            y += 10;
        }
        6 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Colors\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"All characters enter the game with a set of default colors for their clothing and hair, but you can change the color of your character's shirt, pants/skirt, and hair/cap if you choose.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Matte Colors.  Use the Color Toolbox in the game to choose matte colors.  Type:  /col1  to bring up the Color Toolbox.  From left to right, the three circles at the bottom represent shirt color, pants/skirt color, and hair/cap color.  Click on a circle, then move the color bars to find a color that you like.  The model in the box displays your color choices.  Click the Exit button to exit the Color Toolbox.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Glossy Colors.  To make glossy colors, you use a command typed into the chat area instead of using the Color Toolbox.  Like mixing paints, the number values you choose (between 1-31) for the red (R), green (G), and blue (B) amounts determine how much of each is mixed in.  Adding an extra 31 to the red (R) value makes the color combination you have chosen a glossy color.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"When typing the command, you first start by hitting the spacebar on your keyboard once, then  typing one of these commands:  \0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"/col1 <R><G><B> shirt color\0");
            y += 5;
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"/col2 <R><G><B> pants/skirt/cape color\0",
            );
            y += 5;
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"/col3 <R><G><B> hair/cap color\0",
            );
            y += 10;
        }
        7 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Commands\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Type: /help to see a list of all available commands.  You can type:  /status  to see a list of optional toggle commands that may aid your character's performance.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Complains/Harassment\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"If another player harasses you,  type:  /complain <player><reason>  This command sends a screenshot of your chat window to Game Management.  Replace <player> with the name of the player bothering you.  The <reason> portion of the command is for you to enter your own comments regarding the situation. Please be aware that only the last 80 lines of text are sent and that each server-change (teleport) erases this buffer.  You can also type:  /ignore <name>  to ignore the things that player is saying to you.\0");
            y += 10;
        }
        8 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Dying\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"When you die, you will suddenly find yourself on a blue square - the last blue square that you stepped on.  You may see a message displayed on your screen telling you the name and level of the enemy that killed you.  If you were not saved, then your corpse will be at the place where you died and all of your items from your Equipment area and your Inventory will still be on your corpse. You have 30 minutes to make it back to your corpse to get these items. After 30 minutes, your corpse disappears, along with your items.\0");
            y += 10;
            y = draw(
                10,
                y,
                202,
                unsafe { GUI_COLORS.gray },
                0,
                b"Allowing Access to Your Corpse:\0",
            );
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"You can allow another player to retrieve your items from your corpse by typing: /allow <player name> Quest items and keys can only be retrieved from a corpse by the one who has died, even if you /allow someone to access to your corpse.\0");
            y += 10;
        }
        9 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Enhancing Equipment\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Enhancing equipment is silver plating and/or gold plating a piece of equipment to make it stronger and more valuable.  To silver/gold plate an item, you will need silver/gold nuggets from the mines.  You must silver plate an item before you can gold plate it.  Silver adds +1 to all the stat(s) of an item;  for example, if you have a +2 parry sword, after silvering it you will have a +3 parry sword.  Gold plating then adds another +1 to all stat(s).  Once you have gold plated an item, you can only enhance it further by using orbs and/or welds.  To figure how much silver/gold you need for enhancing an item, the formula is:  (highest stat on item + 1) x 100 = amount of silver/gold needed. Silvering/guilding will add a level to weapons/armors: lvl 20 sword will become lvl 30 sword after silvering etc.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Silvering/guilding an item will also increase its level requirement.  For example, a level 20 sword will then become a level 30 sword.\0");
            y += 10;
        }
        10 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Fighting\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To attack somebody, place your cursor over the character you'd like to attack, and then hit CTRL + LEFT CLICK.\0");
            y += 10;
        }
        11 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Gold\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Gold and silver are the monetary units used in the game.  To give money to another person, place your cursor over your gold (bottom of your screen), LEFT CLICK, and slowly drag your mouse upwards until you have the amount on your cursor that you want.  Then, let your cursor rest on the person you wish to give the money to, and hit CTRL + LEFT CLICK.\0");
            y += 10;
        }
        12 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Items\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To use or pick up items around you, put your cursor over the item and hit SHIFT + LEFT CLICK.  To use an item in your Inventory, LEFT CLICK on it.  To give an item to another character, take the item by using SHIFT + LEFT CLICK, then pull it over the other character and hit CTRL + LEFT CLICK.  To loot the corpses of slain enemies, place your cursor over the body and hit SHIFT + LEFT CLICK.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Some items have level restrictions and/or skill restrictions.  Some items can only be worn by mages, warriors, or seyans.  For example, a mage cannot use a sword and a warrior cannot use a staff.  If you cannot equip an item it may be because your class of character cannot wear that particular item, or because of level/skill restrictions on that item.  RIGHT click on the item to read more about it.\0");
            y += 10;
        }
        13 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Karma\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Karma is a measurement of how well a player has obeyed game rules. When you receive a Punishment, you lose karma. All players enter the game with 0 karma. If you receive a Level 1 punishment, for example, your karma will drop to -1. Please review the Laws, Rules, and Regulations section in the Game Manual to familiarize yourself with the punishment system.\0");
            y += 10;
        }
        14 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Leaving the game\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To leave the game, step on one of the blue tile rest areas and hit F12. You can also hit F12 when not on a blue tile, but your character will stay in that same spot for five minutes and risks being attacked.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Light\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Torches provide the main source of light in the game.  To use a torch, equip it, then LEFT CLICK on it to light it.  It is a good idea to carry extras with you at all times.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Looking at characters/items\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To look at a character, place your cursor over him and hit CTRL + RIGHT CLICK.  To look at an item around you, place your cursor over the item and hit  SHIFT + RIGHT CLICK.  To look at an item in your Equipment/Inventory areas or in a shop window, (place your cursor over the item and) RIGHT CLICK.\0");
            y += 10;
        }
        15 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Mirrors\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Each area can have up to 26 mirrors (servers), to allow more players to be online at once.  Your mirror number determines which mirror you use.  You can see which mirror you are currently on by \"looking\" at yourself (place your cursor over yourself and hit CTRL + RIGHT CLICK).  If you would like to meet a player on a different mirror, go to a teleport station, click on the corresponding mirror number (M1 to M26) and teleport to the area that the other player is in.  You have to teleport, even if the other player is in the same area.\0");
            y += 10;
        }
        16 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Navigational Directions\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Compass directions (North, East, South, West) are the same in the game as in real life.  North, for example, would be 'up' (the top of your screen).  East would be to the direct right of your screen.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Negative Experience\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"When you die, you lose experience points. Too many deaths can result in Negative Experience. Once this Negative Experience is made up, then experience points obtained will once again count towards leveling.\0");
            y += 10;
        }
        17 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Player Killing\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"A PKer (Player Killer) is one that has chosen to kill other PKers - which also means that he can be killed by other PKers too.  If you are killed, the items in your Equipment area and your Inventory can be taken by the one who killed you.  You must be level 10 or higher and have a paid account to become a PKer.  To enable your PK status, type:  /playerkiller.  To attack someone who is a playerkiller and within your level range, type:  /hate <name> To disable your PK status, you must wait four (4) weeks since you last killed someone, then type:  /playerkiller\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"The Pentagram Quest\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"The Pentagram Quest is a game that all players (from about level 10 and up) can play together.  It's an ongoing game that takes place in \"the pents\" - a large, cavernous area partitioned off according to player levels.  The walls and floors of this area are covered with \"stars\" (pentagrams) and the object of the game is to touch as many pentagrams as possible as you fight off the evil demons that inhabit the area.  Once a randomly chosen number of pentagrams have been touched, the pents are \"solved\", and you receive experience points for the pentagrams you touched. The entrances to the Pentagram Quest  are southeast of blue squares in Aston - be sure to SHIFT + RIGHT CLICK on the doors to determine which level area is right for you!\0");
            y += 10;
        }
        18 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Quests\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Your first quest will be to find Lydia, the daughter of Gwendylon the mage.  She will ask you to find a potion which was stolen the night before.  Lydia lives in the grey building across from the fortress (the place where you first arrived in the game).\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"NPCs (Non-Player Characters) give the quests in the game.  Even if you talked to an NPC before, talk to him again; he may tell you something new or give you another quest.  Say \"hi\" or <name> \"repeat\" to get an NPC to talk to you.   Be sure to step all the way into a room or area as you quest; monsters, chests, and doors may be hidden in the shadows.  Carry a torch to light your way, and always check the bodies of slain enemies (SHIFT + LEFT CLICK).\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Questions\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"If you have a question while in the game, you can always ask a Staffer. Staffers and other admin can be recognized by their name being in capital letters (i.e. \"COLOMAN\" is a member of Admin, \"Coloman\" is not).  For any other game related questions, please write to game@astonia.com.\0");
            y += 10;
        }
        19 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Reading books, signs, etc.\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To read books, use SHIFT + LEFT CLICK.  To read signs, use SHIFT + RIGHT CLICK.\0");
            y += 10;
        }
        20 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Saves\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"With each new level you obtain as you play, you also receive a Save. A Save is a gift from Ishtar: if you die, your items stay with you instead of having them left on your corpse, and you will not get negative experience. The maximum number of Saves that a player can have at any time is 10.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Scamming\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Most cases of scamming happen when players share passwords.  NEVER give your password to another player for any reason!  Make your passwords hard to guess by using a combination of numbers and letters.  Change your password often; go to www.astonia.com, then click on Account Management to change your password.  Always use an NPC Trader when trading with another player.  The NPC Trader can be found in most towns in or near the banks - he is a non-playing character that will handle the trade for both parties.  If a player does not want to use an NPC Trader for trading with you, then do not trade with him - he could potentially steal your items.  Do not put your items on the ground when trading with another player or you risk losing them.  Be wary of loaning your equipment to others - unfortunately, many never see their items again.  Players are able to perform welding in the game, but welds are very valuable and should not be traded away too early.  Hold on to your welds until you learn more about the game!\0");
            y += 10;
        }
        21 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Shops\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To open a shop window with a merchant, type:  trade <merchant name>  When trading with a merchant, the items for sale are shown at the bottom-left of your screen (the view of your skills/stats is temporarily replaced by the shop window).  To read about the items, RIGHT CLICK on them.  To buy something, LEFT CLICK on it.  To sell an item from your inventory, LEFT CLICK on it.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Skills/Stats\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"In your stats/skills window (bottom-left of your screen) you see red/blue lines below your skills. Blue indicates that you have enough experience points to raise the skill; red indicates that you don't have enough experience points. To raise a skill, CLICK on the blue orb next to the skill.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Spells\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To use a spell, hit ALT and the corresponding number of the spell that appears on your screen.  Mages - to cast the Bless spell on another player, rest your cursor on him and hit CTRL 6.  The Bless spell raises base attributes (Wisdom, Intuition, Agility, Strength) by 1/4 modified bless value (rounded down), but by no more than 50%.  Warriors - hit ALT 8 to use Warcry.\0");
            y += 10;
        }
        22 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Staffers\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Staffers are members of Game Management that help keep the in-game playing field running smoothly.  Staffers and other admin can be recognized by their name being in capital letters (i.e. \"COLOMAN\" is a member of Admin, \"Coloman\" is not).  Staffers help keep the peace, answer questions, and can give out karma (if needed) to unruly players.\0");
            y += 10;
        }
        23 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Talking\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"Everything you hear and say is displayed in the chat window at the bottom of your screen.  To talk to a character standing next to you, just type what you'd like to say and hit ENTER.  To say something in the general chat channel (the \"Gossip\" channel) which will be heard by all other players, type:  /c2 <your message> and hit ENTER.  Use the PAGE-UP and PAGE-DOWN keys on your keyboard to scroll the chat window up and down.\0");
            y += 10;
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Transport System\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"You will find Teleport Stations, relics of the ancient culture, all over the world.  SHIFT + LEFT CLICK on the Teleport Station to see a map of all Teleport Stations.  CLICK on the destination of your choice.  You will only be able to teleport to a destination that you have reached at least once before by foot.  Touch any new Teleport Station on your way so that you can teleport there in times to come.\0");
            y += 10;
        }
        24 => {
            y = draw(10, y, 202, unsafe { GUI_COLORS.white }, 0, b"Walking\0");
            y += 5;
            y = draw(10, y, 202, unsafe { GUI_COLORS.gray }, 0, b"To walk, move your cursor to the place where you'd like to go, then LEFT CLICK on your destination.\0");
            y += 10;
        }
        _ => {}
    }

    y
}
