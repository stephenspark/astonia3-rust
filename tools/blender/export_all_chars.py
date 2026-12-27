#!/usr/bin/env python3
"""
Batch Dark-Fantasy Real-Time 3D Character GLB Exporter for Astonia 3.

Exports ALL distinct player, companion, NPC, beast, undead, demon, golem, and boss
archetypes across all 36 zones in ONE fast headless Blender 5.3 invocation into:
  assets/models/chars/<archetype>/model.glb

Usage:
  blender --background --python tools/blender/export_all_chars.py
  blender --background --python tools/blender/export_all_chars.py -- --only 86,76,85,4,13,19
"""

import argparse
import os
import sys
import time

import bpy

MODELS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "models")
if MODELS_DIR not in sys.path:
    sys.path.insert(0, MODELS_DIR)

from kit_common import export_rigged_glb
from humanoid_kit import build_humanoid
from beast_kit import build_arachnid, build_quadruped
from monster_kit import build_dragon, build_floating_orb, build_monster_biped
import skeleton as skel_mod


# ============================================================================
# Master Archetype Roster (covers 100% of Players, Companions & all 36 Zones!)
# ============================================================================
HUMANOID_ROSTER = {
    # =========================================================================
    # Players & Companions (faithful Astonia silhouettes + live Color Picker!)
    #   c1 (_dye1) = Inner tunic / Mage vest
    #   c2 (_dye2) = Trousers / Mage outer robe
    #   c3 (_dye3) = Hair
    # =========================================================================
    86: dict(
        name="Warrior Player", outfit="warrior_armor", headgear="hair", cape=False,
        weapon_r="none", shield="none",
        primary=(0.16, 0.44, 0.20), secondary=(0.14, 0.18, 0.46), metal=(0.74, 0.78, 0.84),
        accent=(0.80, 0.62, 0.24), hair=(0.56, 0.18, 0.14),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="martial",
    ),
    87: dict(
        name="Warrior Greatsword", outfit="warrior_armor", headgear="hair", cape=False,
        weapon_r="greatsword", shield="none",
        primary=(0.16, 0.44, 0.20), secondary=(0.14, 0.18, 0.46), metal=(0.74, 0.78, 0.84),
        accent=(0.80, 0.62, 0.24), hair=(0.56, 0.18, 0.14),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="martial",
    ),
    88: dict(
        name="Warrior Torch", outfit="warrior_armor", headgear="hair", cape=False,
        weapon_r="torch", shield="none",
        primary=(0.16, 0.44, 0.20), secondary=(0.14, 0.18, 0.46), metal=(0.74, 0.78, 0.84),
        accent=(0.80, 0.62, 0.24), hair=(0.56, 0.18, 0.14), glow=(1.0, 0.62, 0.16),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="martial",
    ),
    76: dict(
        name="Mage Player", outfit="mage_robe", headgear="hair", cape=False,
        weapon_r="none", weapon_l="none", shield="none",
        primary=(0.16, 0.48, 0.20), secondary=(0.12, 0.18, 0.56), accent=(0.82, 0.64, 0.22),
        hair=(0.58, 0.16, 0.14), glow=(0.28, 0.76, 1.0),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="caster",
    ),
    77: dict(
        name="Mage Staff Player", outfit="mage_robe", headgear="hair", cape=False,
        weapon_r="tri_staff", shield="orb",
        primary=(0.16, 0.48, 0.20), secondary=(0.12, 0.18, 0.56), accent=(0.82, 0.64, 0.22),
        hair=(0.58, 0.16, 0.14), glow=(0.30, 0.80, 1.0),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="caster",
    ),
    85: dict(
        name="Seyan'Du Player", outfit="warrior_armor", headgear="hair", cape=True,
        weapon_r="none", shield="none", accessories=("shoulder_sash",),
        primary=(0.18, 0.44, 0.22), secondary=(0.14, 0.18, 0.48), metal=(0.76, 0.78, 0.86),
        cloak=(0.16, 0.36, 0.20), accent=(0.86, 0.66, 0.22), hair=(0.60, 0.18, 0.16),
        glow=(0.90, 0.32, 0.62),
        dye_map={"primary": 1, "secondary": 2, "hair": 3, "cloak": 1}, style="martial",
    ),

    # =========================================================================
    # Cameron & Aston Guards / Knights / Warriors (honoring real .pak sprites!)
    # =========================================================================
    5: dict(
        name="City Guard", outfit="plate", headgear="knight_helm", cape=False,
        weapon_r="halberd", shield="none",
        primary=(0.76, 0.79, 0.84), metal=(0.84, 0.87, 0.92), accent=(0.56, 0.58, 0.64),
        style="martial",
    ),
    6: dict(
        name="Yoakin / Dorugin", build="huge", scale=1.10, outfit="yoakin_bulky", headgear="bald_lean",
        cape=False, weapon_r="none", shield="none",
        skin=(0.30, 0.20, 0.14), secondary=(0.16, 0.14, 0.13), metal=(0.62, 0.65, 0.70),
        accent=(0.64, 0.50, 0.24), style="martial",
    ),
    15: dict(
        name="Mad Knight", scale=1.06, outfit="brigandine", headgear="long_hair", cape=False,
        weapon_r="greatsword", shield="none",
        primary=(0.58, 0.50, 0.44), secondary=(0.30, 0.20, 0.15), metal=(0.64, 0.62, 0.60),
        hair=(0.18, 0.12, 0.09), accent=(0.62, 0.48, 0.26), style="martial",
    ),
    17: dict(
        name="Seymour / Carlos / Super Max", outfit="seymour_tunic", headgear="long_hair", cape=False,
        weapon_r="none", shield="none",
        secondary=(0.26, 0.18, 0.12), tertiary=(0.64, 0.52, 0.36), hair=(0.66, 0.56, 0.38),
        accent=(0.62, 0.48, 0.24), style="civilian",
    ),
    49: dict(
        name="Guildsman / Asturin / Reskin", outfit="guild_surcoat", headgear="hair", cape=False,
        weapon_r="none", shield="none",
        primary=(0.18, 0.44, 0.20), secondary=(0.16, 0.20, 0.50), metal=(0.66, 0.68, 0.72),
        hair=(0.58, 0.20, 0.14),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="civilian",
    ),
    50: dict(
        name="Imperial Seyan", scale=1.06, outfit="plate", headgear="knight_helm", cape=True,
        weapon_r="none", weapon_l="sword", shield="none",
        primary=(0.74, 0.77, 0.82), metal=(0.80, 0.83, 0.88), cloak=(0.16, 0.42, 0.18),
        secondary=(0.16, 0.20, 0.48), accent=(0.82, 0.64, 0.22),
        dye_map={"cloak": 1, "secondary": 2}, style="martial",
    ),
    52: dict(
        name="Logain / Battle Veteran", scale=1.04, outfit="plate", headgear="open_helm", cape=True,
        weapon_r="sword", shield="none",
        primary=(0.70, 0.73, 0.78), metal=(0.78, 0.81, 0.86), cloak=(0.42, 0.38, 0.14),
        secondary=(0.36, 0.34, 0.14), accent=(0.76, 0.60, 0.22),
        dye_map={"cloak": 1, "secondary": 2}, style="martial",
    ),
    48: dict(
        name="Valkyrie", female=True, outfit="brigandine", headgear="long_hair", cape=True,
        weapon_r="none", weapon_l="spear", shield="none",
        primary=(0.66, 0.56, 0.38), secondary=(0.30, 0.20, 0.14), metal=(0.76, 0.66, 0.40),
        cloak=(0.18, 0.46, 0.20), hair=(0.18, 0.24, 0.58),
        dye_map={"cloak": 1, "hair": 2}, style="martial",
    ),

    # =========================================================================
    # Mages, Scholars & Cultists (Gwendylon, Moakin, Teachers, Mad Mage, High Mage)
    # =========================================================================
    13: dict(
        name="Gwendylon / Moakin / Teachers", outfit="open_elder_robe", headgear="bald_fringe",
        beard="long_white", cape=False, weapon_r="none", shield="none",
        primary=(0.62, 0.10, 0.10), accent=(0.68, 0.68, 0.72),
        dye_map={"primary": 3}, style="civilian",
    ),
    51: dict(
        name="Archmage NPC", outfit="archmage_staff", headgear="headband", cape=False,
        weapon_r="none", weapon_l="tri_staff", shield="none",
        primary=(0.14, 0.52, 0.16), secondary=(0.14, 0.20, 0.58), hair=(0.64, 0.14, 0.14),
        accent=(0.84, 0.66, 0.22), glow=(0.35, 0.88, 1.0),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="caster",
    ),
    34: dict(
        name="Evil Monk", outfit="robe", headgear="hood", cape=True, weapon_r="staff", shield="none",
        primary=(0.14, 0.12, 0.16), cloak=(0.10, 0.08, 0.12), accent=(0.52, 0.18, 0.22),
        glow=(0.85, 0.18, 0.95), glow_eyes=True, style="caster",
    ),
    59: dict(
        name="Talaman / Lugh / Governor", hunched=0.22, outfit="statesman_doublet",
        headgear="white_cap", beard="trimmed_white", cape=False,
        accessories=("quill_left_ear",),
        primary=(0.56, 0.10, 0.10), secondary=(0.14, 0.18, 0.44), accent=(0.82, 0.66, 0.24),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),

    # =========================================================================
    # Townsfolk, Merchants, Barkeepers, Clerks, Ladies & Royalty
    # =========================================================================
    4: dict(
        name="James / Townsman / Official", hunched=0.20, outfit="townsman_tunic",
        headgear="hair", cape=False, weapon_r="cane", shield="none",
        accessories=("quill_left_ear",),
        primary=(0.16, 0.46, 0.18), tertiary=(0.48, 0.12, 0.14), hair=(0.18, 0.22, 0.54),
        accent=(0.76, 0.62, 0.24),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    47: dict(
        name="Merchant / Dolf / Egbert / Trader", build="stout", hunched=0.28,
        outfit="merchant_vest", headgear="bald_fringe", cape=False,
        accessories=("quill_left_ear",),
        primary=(0.18, 0.48, 0.18), secondary=(0.16, 0.22, 0.52),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    54: dict(
        name="Fred / Terion / Barkeeper", build="stout", hunched=0.22,
        outfit="apron_keeper", headgear="white_cap", beard="trimmed_white", cape=False,
        accessories=("quill_left_ear",),
        primary=(0.44, 0.46, 0.24), secondary=(0.14, 0.22, 0.54),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    55: dict(
        name="Nook / Clerks", build="lean", outfit="clerk_waistcoat", headgear="bald_lean",
        cape=False,
        primary=(0.18, 0.46, 0.18), secondary=(0.14, 0.18, 0.48), tertiary=(0.48, 0.14, 0.16),
        dye_map={"primary": 1, "secondary": 2, "tertiary": 3}, style="civilian",
    ),
    1: dict(
        name="Lydia / Kelly / Young Woman", female=True, outfit="fitted_lady",
        headgear="long_hair", high_collar=True, cape=False, weapon_r="hip_dagger", shield="none",
        primary=(0.18, 0.46, 0.20), tertiary=(0.50, 0.14, 0.16), hair=(0.18, 0.24, 0.58),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    3: dict(
        name="Guiwynn / Mature Lady", female=True, outfit="fitted_lady",
        headgear="long_hair", high_collar=True, cape=False, weapon_r="hip_dagger", shield="none",
        primary=(0.20, 0.48, 0.22), tertiary=(0.50, 0.14, 0.16), hair=(0.18, 0.24, 0.58),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    25: dict(
        name="Countess / Noble Lady", female=True, outfit="ballgown", headgear="bob_hair",
        cape=False,
        primary=(0.14, 0.16, 0.36), hair=(0.08, 0.08, 0.10), accent=(0.82, 0.72, 0.44),
        style="civilian",
    ),
    26: dict(
        name="Maid / Duchess", female=True, outfit="ballgown", headgear="maid_cap",
        cape=False,
        primary=(0.68, 0.62, 0.52), hair=(0.34, 0.20, 0.12), accent=(0.76, 0.58, 0.28),
        style="civilian",
    ),
    58: dict(
        name="Queen Fiona / Islena", female=True, outfit="gown", headgear="crown", cape=True,
        weapon_r="scepter", shield="none",
        primary=(0.20, 0.52, 0.22), cloak=(0.14, 0.20, 0.54), hair=(0.56, 0.16, 0.14),
        accent=(0.88, 0.70, 0.22), glow=(1.0, 0.80, 0.28),
        dye_map={"primary": 1, "cloak": 2, "hair": 3}, style="caster",
    ),

    # =========================================================================
    # Bespoke Per-NPC Raw-Sprite Overrides (Cameron & Aston Named Cast!)
    # Loaded automatically via `raw_cspr` before falling back to base archetype.
    # =========================================================================
    147: dict(
        name="James / Arenamaster / Clanmaster", hunched=0.22, outfit="townsman_tunic",
        headgear="hair", cape=False, weapon_r="cane", shield="none",
        accessories=("quill_left_ear", "ledger_book"),
        primary=(0.16, 0.46, 0.18), tertiary=(0.48, 0.12, 0.14), hair=(0.18, 0.22, 0.54),
        accent=(0.80, 0.66, 0.24),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    148: dict(
        name="Lydia (Cameron)", female=True, outfit="fitted_lady",
        headgear="long_hair", high_collar=True, cape=False, weapon_r="hip_dagger", shield="none",
        primary=(0.24, 0.24, 0.26), tertiary=(0.24, 0.24, 0.28), hair=(0.76, 0.64, 0.24),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    150: dict(
        name="Guiwynn (Cameron)", female=True, outfit="fitted_lady",
        headgear="long_hair", high_collar=True, cape=False, weapon_r="hip_dagger", shield="none",
        accessories=("shoulder_sash",),
        primary=(0.52, 0.54, 0.56), tertiary=(0.26, 0.24, 0.26), hair=(0.52, 0.18, 0.14),
        accent=(0.78, 0.66, 0.42),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    152: dict(
        name="Kelly (Aston)", female=True, outfit="fitted_lady",
        headgear="long_hair", high_collar=True, cape=False, weapon_r="hip_dagger", shield="none",
        accessories=("coin_pouch",),
        primary=(0.20, 0.20, 0.22), tertiary=(0.22, 0.22, 0.24), hair=(0.36, 0.22, 0.12),
        dye_map={"primary": 1, "hair": 2, "tertiary": 3}, style="civilian",
    ),
    200: dict(
        name="Fred (Cameron Alchemist/Barkeep)", build="stout", hunched=0.22,
        outfit="apron_keeper", headgear="white_cap", beard="trimmed_white", cape=False,
        accessories=("quill_left_ear", "potion_belt"),
        primary=(0.44, 0.46, 0.24), secondary=(0.14, 0.52, 0.16), glow=(0.24, 0.92, 0.42),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    201: dict(
        name="Talaman (Cameron)", hunched=0.20, outfit="statesman_doublet",
        headgear="white_cap", beard="trimmed_white", cape=False,
        accessories=("quill_left_ear", "ledger_book"),
        primary=(0.56, 0.10, 0.10), secondary=(0.14, 0.18, 0.44), accent=(0.82, 0.66, 0.24),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    202: dict(
        name="Egbert (Cameron Smith/Merchant)", build="stout", hunched=0.28,
        outfit="merchant_vest", headgear="bald_fringe", cape=False,
        accessories=("quill_left_ear", "smith_hammer_belt"),
        primary=(0.16, 0.38, 0.16), secondary=(0.14, 0.20, 0.18),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    203: dict(
        name="Dolf (Cameron Merchant)", build="stout", hunched=0.28,
        outfit="merchant_vest", headgear="bald_fringe", cape=False,
        accessories=("quill_left_ear", "coin_pouch"),
        primary=(0.22, 0.56, 0.22), secondary=(0.26, 0.42, 0.28),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    204: dict(
        name="Nook (Cameron)", build="lean", outfit="clerk_waistcoat", headgear="bald_lean",
        cape=False, accessories=("coin_pouch",),
        primary=(0.66, 0.14, 0.48), secondary=(0.10, 0.16, 0.56), tertiary=(0.24, 0.12, 0.50),
        dye_map={"primary": 1, "secondary": 2, "tertiary": 3}, style="civilian",
    ),
    205: dict(
        name="Reskin (Cameron)", outfit="guild_surcoat", headgear="hair", cape=False,
        weapon_r="none", shield="none", accessories=("ledger_book",),
        primary=(0.36, 0.36, 0.38), secondary=(0.24, 0.24, 0.26), metal=(0.66, 0.68, 0.72),
        hair=(0.48, 0.40, 0.14),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="civilian",
    ),
    206: dict(
        name="Logain (Cameron)", scale=1.05, outfit="plate", headgear="open_helm", cape=True,
        weapon_r="sword", shield="none", accessories=("shoulder_sash",),
        primary=(0.70, 0.73, 0.78), metal=(0.78, 0.81, 0.86), cloak=(0.44, 0.40, 0.12),
        secondary=(0.40, 0.38, 0.12), accent=(0.80, 0.64, 0.22),
        dye_map={"cloak": 1, "secondary": 2}, style="martial",
    ),
    207: dict(
        name="Terion (Cameron)", build="stout", hunched=0.24,
        outfit="apron_keeper", headgear="white_cap", beard="trimmed_white", cape=False,
        accessories=("quill_left_ear", "coin_pouch"),
        primary=(0.48, 0.46, 0.26), secondary=(0.22, 0.22, 0.24),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),
    208: dict(
        name="Asturin (Cameron)", outfit="guild_surcoat", headgear="hair", cape=False,
        weapon_r="none", shield="none", accessories=("shoulder_sash",),
        primary=(0.68, 0.14, 0.16), secondary=(0.36, 0.14, 0.14), metal=(0.68, 0.70, 0.74),
        hair=(0.82, 0.66, 0.28), accent=(0.82, 0.66, 0.24),
        dye_map={"primary": 1, "secondary": 2, "hair": 3}, style="civilian",
    ),
    230: dict(
        name="Trader / Dibbler / Karl", build="stout", hunched=0.26,
        outfit="merchant_vest", headgear="bald_fringe", cape=False,
        accessories=("quill_left_ear", "coin_pouch"),
        primary=(0.56, 0.12, 0.12), secondary=(0.36, 0.26, 0.20),
        dye_map={"primary": 1, "secondary": 2}, style="civilian",
    ),

    # =========================================================================
    # Robbers, Bandits, Assassins, Nomads & Undead Humanoids
    # =========================================================================
    2: dict(
        name="Robber", outfit="brigandine", headgear="hair", cape=False,
        weapon_r="sword", shield="none",
        primary=(0.62, 0.16, 0.16), secondary=(0.18, 0.44, 0.18), metal=(0.68, 0.70, 0.74),
        hair=(0.18, 0.22, 0.56),
        dye_map={"secondary": 1, "hair": 2, "primary": 3}, style="martial",
    ),
    53: dict(
        name="Cutthroat Robber", outfit="leather", headgear="hood", cape=False,
        weapon_r="dagger", shield="none",
        primary=(0.28, 0.18, 0.12), secondary=(0.16, 0.12, 0.10), cloak=(0.22, 0.14, 0.10), style="martial",
    ),
    57: dict(
        name="Guild Assassin", build="lean", outfit="leather", headgear="bald_lean", side_tufts=True,
        cape=False, weapon_r="none", weapon_l="dagger", shield="none",
        primary=(0.16, 0.42, 0.18), secondary=(0.12, 0.16, 0.46), hair=(0.34, 0.18, 0.12),
        dye_map={"primary": 1, "secondary": 2}, style="martial",
    ),
    10: dict(
        name="Bandit", outfit="brigandine", headgear="hair", cape=True, weapon_r="axe", shield="none",
        primary=(0.34, 0.20, 0.14), metal=(0.36, 0.34, 0.34), cloak=(0.24, 0.16, 0.12), beard=True, style="martial",
    ),
    14: dict(
        name="Desert Warrior", outfit="brigandine", headgear="turban", cape=True, weapon_r="scimitar", shield="round",
        primary=(0.64, 0.48, 0.24), cloak=(0.56, 0.16, 0.12), accent=(0.82, 0.64, 0.22), skin=(0.56, 0.38, 0.26), style="martial",
    ),
    28: dict(
        name="Miner Fighter", outfit="leather", headgear="hair", cape=False, weapon_r="hammer", shield="none",
        primary=(0.34, 0.24, 0.16), secondary=(0.20, 0.16, 0.14), beard=True, style="martial",
    ),
    38: dict(
        name="Rogue", outfit="tunic", headgear="hat", cape=False, weapon_r="dagger", shield="none",
        primary=(0.30, 0.26, 0.18), secondary=(0.20, 0.16, 0.12), cloak=(0.26, 0.20, 0.14), style="martial",
    ),

    # --- Undead Humanoids (Ancient Skeleton, Zombie, Vampire) ---
    9: dict(
        name="Ancient Skeleton Champion", scale=1.08, outfit="plate", headgear="crown", cape=True, weapon_r="greatsword", shield="none",
        skin=(0.74, 0.68, 0.54), primary=(0.40, 0.30, 0.16), metal=(0.54, 0.40, 0.20), cloak=(0.28, 0.08, 0.10), glow=(0.45, 0.95, 0.35), glow_eyes=True, style="martial",
    ),
    43: dict(
        name="Zombie", hunched=1.0, outfit="tunic", headgear="hair", cape=False, weapon_r="none", shield="none",
        skin=(0.38, 0.44, 0.32), primary=(0.24, 0.22, 0.18), secondary=(0.18, 0.16, 0.14), hair=(0.14, 0.14, 0.12), glow=(0.72, 0.95, 0.22), glow_eyes=True, style="zombie",
    ),
    23: dict(
        name="Vampire Lord", scale=1.05, outfit="robe", headgear="hair", high_collar=True, cape=True, weapon_r="rapier", shield="none",
        skin=(0.78, 0.78, 0.84), primary=(0.12, 0.10, 0.14), cloak=(0.50, 0.06, 0.08), accent=(0.72, 0.64, 0.68), hair=(0.08, 0.08, 0.10), glow=(1.0, 0.10, 0.14), glow_eyes=True, style="martial",
    ),
}

QUADRUPED_ROSTER = {
    19: dict(name="Wolf", kind="wolf", scale=1.0, fur=(0.28, 0.29, 0.33), ruff=(0.48, 0.50, 0.55), eye=(1.0, 0.68, 0.14)),
    12: dict(name="Forest Bear", kind="bear", scale=1.18, fur=(0.28, 0.17, 0.10), ruff=(0.20, 0.12, 0.07), eye=(0.95, 0.55, 0.12)),
    20: dict(name="Baby Bear", kind="bear", scale=0.72, fur=(0.36, 0.23, 0.14), ruff=(0.28, 0.18, 0.10), eye=(0.90, 0.62, 0.22)),
}

ARACHNID_ROSTER = {
    21: dict(name="Giant Spider", kind="spider", scale=1.05, shell=(0.10, 0.09, 0.13), accent=(0.68, 0.10, 0.10), eye=(1.0, 0.14, 0.10)),
    16: dict(name="Crustacean / Creeper", kind="crab", scale=1.0, shell=(0.46, 0.18, 0.12), accent=(0.66, 0.30, 0.16), eye=(1.0, 0.75, 0.18)),
    40: dict(name="Praying Mantis", kind="mantis", scale=1.0, shell=(0.18, 0.48, 0.18), accent=(0.32, 0.66, 0.22), eye=(1.0, 0.86, 0.20)),
}

MONSTER_BIPED_ROSTER = {
    39: dict(name="Ice Demon", scale=1.15, bulky=1.25, horns=True, spikes=True, wings=True, weapon="axe",
             body=(0.36, 0.62, 0.86), armor=(0.20, 0.38, 0.60), eye=(0.45, 0.96, 1.0), metallic=0.35, roughness=0.32),
    27: dict(name="Infernal Demon", scale=1.18, bulky=1.28, horns=True, spikes=True, wings=True, tail=True, weapon="sword",
             body=(0.56, 0.12, 0.10), armor=(0.14, 0.10, 0.12), eye=(1.0, 0.55, 0.10), roughness=0.55),
    29: dict(name="Earth Daemon", scale=1.16, bulky=1.32, horns=True, spikes=True, weapon="hammer",
             body=(0.36, 0.28, 0.20), armor=(0.24, 0.20, 0.16), eye=(1.0, 0.72, 0.18), roughness=0.85),
    33: dict(name="Silver Golem", scale=1.22, bulky=1.38, core_glow=True, weapon="claws",
             body=(0.68, 0.72, 0.78), armor=(0.44, 0.48, 0.56), eye=(0.32, 0.82, 1.0), metallic=0.90, roughness=0.26),
    42: dict(name="Ice Golem", scale=1.20, bulky=1.35, spikes=True, core_glow=True, weapon="claws",
             body=(0.48, 0.78, 0.96), armor=(0.28, 0.56, 0.80), eye=(0.62, 0.98, 1.0), metallic=0.45, roughness=0.20),
    41: dict(name="Stone Sentinel", scale=1.16, bulky=1.24, weapon="sword",
             body=(0.42, 0.42, 0.40), armor=(0.30, 0.30, 0.28), eye=(0.40, 0.95, 0.72), roughness=0.88),
    24: dict(name="Swamp Beast", scale=1.16, bulky=1.34, spikes=True, weapon="claws",
             body=(0.18, 0.30, 0.16), armor=(0.12, 0.20, 0.10), eye=(0.90, 0.96, 0.18), roughness=0.90),
    37: dict(name="Werewolf", scale=1.16, bulky=1.20, snout=True, pointed_ears=True, tail=True, weapon="claws",
             body=(0.24, 0.22, 0.24), armor=(0.14, 0.12, 0.14), eye=(1.0, 0.72, 0.14), roughness=0.84),
    7: dict(name="Grolm / Ogre", scale=1.18, bulky=1.36, horns=False, weapon="club",
            body=(0.40, 0.36, 0.32), armor=(0.24, 0.16, 0.10), eye=(1.0, 0.42, 0.14), roughness=0.82),
    31: dict(name="Knoger / Orc", scale=1.08, bulky=1.22, pointed_ears=True, spikes=True, weapon="axe",
             body=(0.26, 0.36, 0.20), armor=(0.26, 0.24, 0.24), eye=(1.0, 0.30, 0.12), roughness=0.76),
    30: dict(name="Greenling / Goblin", scale=0.72, bulky=0.92, pointed_ears=True, weapon="club",
             body=(0.24, 0.46, 0.18), armor=(0.26, 0.18, 0.10), eye=(1.0, 0.82, 0.14), roughness=0.74),
    35: dict(name="Gnome Fighter", scale=0.70, bulky=1.12, weapon="hammer",
             body=(0.66, 0.50, 0.40), armor=(0.36, 0.38, 0.44), eye=(0.10, 0.10, 0.12), roughness=0.68),
    46: dict(name="Imp", scale=0.66, bulky=0.88, horns=True, wings=True, tail=True, weapon="claws",
             body=(0.62, 0.14, 0.12), armor=(0.24, 0.08, 0.08), eye=(1.0, 0.78, 0.12), roughness=0.62),
    22: dict(name="Gnalb / Kobold", scale=0.84, bulky=0.98, snout=True, pointed_ears=True, weapon="spear",
             body=(0.42, 0.30, 0.18), armor=(0.24, 0.18, 0.14), eye=(1.0, 0.62, 0.14), roughness=0.76),
    36: dict(name="Hrus Insectoid", scale=1.02, bulky=1.10, spikes=True, weapon="spear",
             body=(0.44, 0.28, 0.12), armor=(0.26, 0.16, 0.08), eye=(0.86, 1.0, 0.20), metallic=0.25, roughness=0.40),
    11: dict(name="Winged Harpy", scale=0.96, bulky=0.92, wings=True, weapon="claws",
             body=(0.56, 0.44, 0.38), armor=(0.24, 0.20, 0.28), eye=(1.0, 0.80, 0.18), roughness=0.72),
}

ORB_ROSTER = {
    44: dict(name="Ice Eye / Seeker", shell=(0.34, 0.64, 0.90), core=(0.48, 0.96, 1.0)),
    45: dict(name="Ruby Familiar", shell=(0.68, 0.16, 0.22), core=(1.0, 0.36, 0.24)),
}


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--only", default="", help="Optional comma-separated archetype IDs to export.")
    return p.parse_args(argv)


def main():
    args = parse_args()
    only = {int(x) for x in args.only.split(",") if x.strip().isdigit()} if args.only else None

    jobs = []
    # Archetype 8 (Skeleton Warrior — bespoke detailed rig)
    jobs.append((8, "Skeleton Warrior", lambda sc: _build_skeleton(sc)))
    for nr, spec in HUMANOID_ROSTER.items():
        jobs.append((nr, spec["name"], lambda sc, sp=spec: build_humanoid(sc, sp)))
    for nr, spec in QUADRUPED_ROSTER.items():
        jobs.append((nr, spec["name"], lambda sc, sp=spec: build_quadruped(sc, sp)))
    for nr, spec in ARACHNID_ROSTER.items():
        jobs.append((nr, spec["name"], lambda sc, sp=spec: build_arachnid(sc, sp)))
    for nr, spec in MONSTER_BIPED_ROSTER.items():
        jobs.append((nr, spec["name"], lambda sc, sp=spec: build_monster_biped(sc, sp)))
    for nr, spec in ORB_ROSTER.items():
        jobs.append((nr, spec["name"], lambda sc, sp=spec: build_floating_orb(sc, sp)))
    jobs.append((32, "Dragon of Death", lambda sc: build_dragon(sc)))

    if only is not None:
        jobs = [j for j in jobs if j[0] in only]

    t0 = time.time()
    total_kb = 0.0
    for idx, (nr, name, fn) in enumerate(jobs, 1):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = bpy.context.scene
        scene.render.fps = 24
        arm_obj, actions = fn(scene)
        out_path = os.path.join("assets", "models", "chars", str(nr), "model.glb")
        kb = export_rigged_glb(scene, arm_obj, actions, out_path)
        total_kb += kb
        print(f"[{idx:02d}/{len(jobs):02d}] archetype={nr:3d} ({name:26s}) -> {kb:6.1f} KiB")

    dt = time.time() - t0
    print(f"[export_all] Exported {len(jobs)} real-time 3D models ({total_kb/1024.0:.2f} MiB total) in {dt:.1f}s")


def _build_skeleton(scene):
    built = skel_mod.build_character(scene)
    arm_obj = built["armature"]
    root = built.get("root")
    if root is not None and root != arm_obj:
        arm_obj.parent = None
        bpy.data.objects.remove(root, do_unlink=True)
    # Tag skeleton materials with astona_base/dark so kit_common patina baker preserves them cleanly
    for mat in bpy.data.materials:
        if mat.node_tree is None:
            continue
        nt = mat.node_tree
        bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if bsdf is None:
            continue
        base_col = tuple(bsdf.inputs["Base Color"].default_value[:3])
        dark_col = tuple(c * 0.45 for c in base_col)
        for node in nt.nodes:
            if node.type == "MIX" and getattr(node, "data_type", "") == "RGBA" and node.blend_type == "MIX":
                dark_col = tuple(node.inputs[6].default_value[:3])
                base_col = tuple(node.inputs[7].default_value[:3])
                break
        is_em = "Emission Strength" in bsdf.inputs and bsdf.inputs["Emission Strength"].default_value > 0.1
        mat["astonia_base"] = list(base_col)
        mat["astonia_dark"] = list(dark_col)
        mat["astonia_emissive"] = 1 if is_em else 0
        for inp_name in ("Base Color", "Normal"):
            inp = bsdf.inputs.get(inp_name)
            if inp is not None:
                for link in list(inp.links):
                    nt.links.remove(link)
        if is_em:
            bsdf.inputs["Base Color"].default_value = (*base_col, 1.0)
        else:
            vcol = nt.nodes.new("ShaderNodeVertexColor")
            vcol.layer_name = "Col"
            nt.links.new(vcol.outputs["Color"], bsdf.inputs["Base Color"])
    return arm_obj, built["actions"]


if __name__ == "__main__":
    main()
