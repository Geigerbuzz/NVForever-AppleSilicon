# DLC audit — Gun Runners' Arsenal (`GunRunnersArsenal.esm`)

Read-only audit of `GunRunnersArsenal.esm` against the NVForever tree at
`/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`.
Data read from
`/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`
(all reads through `fnvtool`; no game launch, no build, no file changed).

Load order used for resolution:

```
FalloutNV.esm (0) → DeadMoney (1) → HonestHearts (2) → OldWorldBlues (3)
→ LonesomeRoad (4) → GunRunnersArsenal.esm (5) → the four pre-order packs
```

GRA is a master with `masters = ["FalloutNV.esm"]` only (`fnvtool esm header`), and
`ADDON_MASTERS` loads it automatically (`crates/fnv-install/src/lib.rs:53-62`). The VFS
mounts `GunRunnersArsenal - Main.bsa` and `… - Sounds.bsa` automatically
(`fnvtool vfs order`), so GRA models/icons/textures/sounds resolve without a loose-file
install.

**TL;DR.** GRA is almost entirely item/mod/combat data, not world content: 43 WEAP
(40 new + 3 base overrides), 41 IMOD, 27 AMMO, 19 AMEF, 21 CHAL, 18 RCPE, 1 PERK,
plus a 131-record vendor-list subsystem and a start-game quest that moves 17 vendor
containers and edits 27 base form lists. The weapon-mod and ammo-effect readers look
structurally right for everything GRA uses (and GRA uses **no** WEAP/IMOD/AMMO/CHAL
subrecord kind or flag that FalloutNV.esm does not — the single structural novelty is a
zero `INFO PNAM` on the 10 overridden INFOs). The likely gaps are **semantic**, not
parsing: (1) fixed-vendor GRA stock never reaches the barter menu, (2) a CHAL “hit an
enemy” challenge ignores its victim filter, (3) CHAL weapon filters ignore
script-added form-list members, (4) two mod effects have text but no comparison card,
and (5) GRA silently changes base-game combat figures/explosion tables, which makes
base-only captures and goldens invalid whenever GRA is loaded.

---

## 1. Data inventory

`fnvtool esm stats` — 779 records, 51 groups, 0 compressed, 0 deleted:

| type | n | type | n | type | n |
|---|---:|---|---:|---|---:|
| WEAP | 43 | IMOD | 41 | AMMO | 27 |
| AMEF | 19 | CHAL | 21 | RCPE | 18 |
| PROJ | 23 | EXPL | 17 | LVLI | 131 |
| CONT | 22 | FLST | 47 | SCPT | 28 |
| STAT | 103 | TXST | 41 | SOUN | 21 |
| MGEF | 8 | ENCH | 11 | SPEL | 3 |
| PERK | 1 | QUST | 1 | MESG | 2 |
| FACT | 2 | DIAL | 10 | INFO | 10 |
| CELL | 3 | REFR | 104 | ACHR/ACRE | 3 / 12 |
| ARMA | 3 | ADDN | 1 | NAVI/NAVM | 1 / 1 |

`fnvtool esm loadorder` — GRA: 630 new forms, **147 records with a FormID already in
FalloutNV.esm** (95 placed references — 3 ACHR + 12 ACRE + 80 REFR — and 52 top-level
records; the header’s `overridden_forms`/ONAM counter is 94), 0 `bad_master_index`
(the intentionally out-of-range reference is repaired).

### 1.1 New WEAP records (40 new; 3 further WEAP records are base-game overrides)

Non-unique (23). `ammo` is the NAM0 form; GRA weapons name **ammo FLSTs**, not AMMO
records, exactly as the base game does.

| EditorID | FormID | Name | NAM0 ammo | clip | DAM | mods |
|---|---|---|---:|---:|---:|---:|
| `NVDLC05WeapFatmanCustom` | 0x01000AC3 | Fat Man (GRA) | `NVDLC05AmmoListFatMan` 0x01000AC2 | 1 | 400 | 1 |
| `NVDLC05WeapMineMFCCluster` | 0x010008C9 | MFC Cluster (Mad Bomber) (GRA) | — | 12 | 1 | 0 |
| `NVDLC05WeapGrenadeMFC` | 0x010008C8 | MFC Grenade (Mad Bomber) (GRA) | — | 12 | 1 | 0 |
| `NVDLC05WeapRipperCustom` | 0x01000857 | Ripper (GRA) | — | 12 | 50 | 2 |
| `NVDLC05WeapPowerFistCustom` | 0x01000856 | Power Fist (GRA) | — | 12 | 40 | 3 |
| `NVDLC05WeapPlasmaPistolCustom` | 0x01000855 | Plasma Pistol (GRA) | `AmmoListSmallEnergyCell` | 32 | 33 | 3 |
| `NVDLC05WeapNVTriBeamLaserRifleCustom` | 0x01000854 | Tri-beam Laser Rifle (GRA) | `AmmoListMicroFusionCell` | 24 | 66 | 3 |
| `NVDLC05WeapNVPlasmaDefenderCustom` | 0x01000853 | Plasma Defender (GRA) | `AmmoListSmallEnergyCell` | 32 | 38 | 3 |
| `NVDLC05WeapNVHuntingRevolverCustom` | 0x01000852 | Hunting Revolver (GRA) | `AmmoList4570` | 5 | 58 | 2 (slot 2 empty) |
| `NVDLC05WeapNVChainsawCustom` | 0x01000851 | Chainsaw (GRA) | — | 1 | 80 | 3 |
| `NVDLC05WeapNVAssaultCarbineCustom` | 0x01000850 | Assault Carbine (GRA) | `AmmoList5mm` | 24 | 13 | 3 |
| `NVDLC05WeapNVAntiMaterielRifleCustom` | 0x0100084F | Anti-Materiel Rifle (GRA) | `AmmoList50MG` | 8 | 110 | 3 |
| `NVDLC05WeapNV127mmSubmachineGunCustom` | 0x0100084E | 12.7mm Submachine Gun (GRA) | `AmmoList127mm` | 21 | 36 | 3 |
| `NVDLC05WeapLaserPistolCustom` | 0x0100084D | Laser Pistol (GRA) | `AmmoListSmallEnergyCell` | 30 | 12 | 3 |
| `NVDLC05WeapBaseballBatCustom` | 0x0100084C | Baseball Bat (GRA) | — | 12 | 22 | 3 |
| `NVDLC05Weap25mmGrenadeAPWCustom` | 0x0100081B | 25mm Grenade APW (GRA) | `AmmoList25mmGrenade` | 6 | 2 | 3 |
| `NVDLC05WeapGrenadeNuka` | 0x01000818 | Nuka-Grenade (Mad Bomber) (GRA) | — | 12 | 1 | 0 |
| `NVDLC05WeapKatanaCustom` | 0x01000817 | Katana (GRA) | — | 1 | 22 | 3 |
| `NVDLC05WeapMineFat` | 0x01000815 | Fat Mine (Mad Bomber) (GRA) | — | 12 | 5 | 0 |
| `NVDLC05WeapGrenadeTin` | 0x01000814 | Tin Grenade (Mad Bomber) (GRA) | — | 12 | 1 | 0 |
| `NVDLC05WeapNV556mmPistolCustom` | 0x01000813 | 5.56mm Pistol (GRA) | `AmmoList556mm` | 5 | 28 | 0 |
| `NVDLC05WeapNVBattleRifleCustom` | 0x01000812 | Battle Rifle (GRA) | `AmmoList308` | 8 | 48 | 0 |
| `NVDLC05WeapNVTimeBombCustom` | 0x01000811 | Time Bomb, High Yield (Mad Bomber) (GRA) | — | 12 | 1 | 0 |

Unique (15):

| EditorID | FormID | Name | ammo | clip | DAM |
|---|---|---|---:|---:|---:|
| `NVDLC05WeapPowerFistUnique` | 0x01000810 | Greased Lightning (GRA) | — | 12 | 32 |
| `NVDLC05WeapShishkebabUnique` | 0x0100080F | Gehenna (GRA) | — | 12 | 42 |
| `NVDLC05WeapNVBrushGunUnique` | 0x0100080E | Medicine Stick (GRA) | `AmmoList4570` | 8 | 78 |
| `NVDLC05Weap10mmSubmachineGunUnique` | 0x0100080D | Sleepytyme (GRA) | `AmmoList10mm` | 40 | 22 |
| `NVDLC05WeapHuntingRifleUnique` | 0x0100080C | Paciencia (GRA) | `AmmoList308` | 3 | 55 |
| `NVDLC05WeapFlamerUnique` | 0x0100080B | Cleansing Flame (GRA) | `AmmoListFlamerFuel` | 100 | 15 |
| `NVDLC05WeapNVPlasmaCasterUnique` | 0x0100080A | The Smitty Special (GRA) | `AmmoListMicroFusionCell` | 20 | 35 |
| `NVDLC05WeapNVBallisticFistUnique` | 0x01000809 | Two-Step Goodbye (GRA) | — | 12 | 70 |
| `NVDLC05WeapNVMantisGauntletUnique` | 0x01000808 | Embrace of the Mantis King! (GRA) | — | 12 | 42 |
| `NVDLC05WeapNVRebarClubUnique` | 0x01000807 | Nuka-Breaker (GRA) | — (`ammo_use=0`) | 12 | 50 |
| `NVDLC05WeapNVLightMachineGunUnique` | 0x01000806 | Bozar (GRA) | `AmmoList556mm` | 30 | 19 |
| `NVDLC05WeapNV127mmPistolUnique` | 0x01000805 | Li'l Devil (GRA) | `AmmoList127mm` | 7 | 45 |
| `NVDLC05WeapFatmanUnique` | 0x01000804 | Esther (GRA) | `NVDLC05AmmoListFatMan` | 1 | 475 |
| `NVDLC05WeapGatlingLaserUnique` | 0x01000803 | Sprtel-Wood 9700 (GRA) | `AmmoListElectronChargePack` | 90 | 16 |
| `NVDLC05WeapNVRechargerPistolUnique` | 0x01000802 | MF Hyperbreeder Alpha (GRA) | `AmmoMicroBreeder` | 10 | 25 |

Developer/test (2): `ModTest` 0x01000A18 (a full AMR clone with
`ModTestSuppress` in slot 3 and 2500-value test mod) and
`WeapNVDLC00Faderator` 0x01000800 (“The Faderator”, 120 DAM, 168 shots/s, 255 clip).
These are normal WEAP records in the file; the engine will load them.

Record header note: `NVDLC05WeapNV127mmSubmachineGunCustom` (0x0100084E),
`Sleepytyme` (0x0100080D), `Cleansing Flame` (0x0100080B) and `Sprtel-Wood 9700`
(0x01000803) carry header flag **0x20000000**; `Nuka-Breaker` carries **0x08000000**.
Both are copied from the base weapons of the same families (12.7mm SMG, 10mm SMG,
Flamer, Gatling Laser, Rebar Club) — they are not “non-playable” (that is DNAM flags1 bit 7,
which none of these set), so they are not a parser risk. The engine ignores record-header
flags except bit 10 (`quest_item`, `crates/fnv-sim/src/forms.rs:148-155`).

### 1.2 Weapon mods (IMOD; there is no WMOD record — it is **IMOD**)

41 IMOD = 40 real weapon mods for **14** GRA weapons + `ModTestSuppress` (0x01000A17).
Every one has **weight 0** (the GECK warns a non-zero item-mod weight crashes the
original), a `MODL weapons\Modkits\RunnerBox{Sml,Med,Lrg}.NIF`, and — except the empty
`ModTestSuppress` — a DESC that begins `(Gun Runners' Arsenal)\r\n`. All are `IMOD`
(Item Mod), not WEAP/`WMOD`.

| weapon (WMI1..WMI3) | slot 1 | slot 2 | slot 3 |
|---|---|---|---|
| Tri-beam LR 0x01000854 | Focus Optics — +9 DAM | HD Capacitors — +100 max CND | Hi-Cap Terminal — +24 clip |
| Ripper 0x01000857 | Carbide Teeth — +10 DAM | HD Chain — +600 max CND | — |
| Power Fist 0x01000856 | Chromed Tubes — +80 max CND | Hi-Cap Valves — +8 DAM | Ported Chambers — RoF +20% |
| Plasma Pistol 0x01000855 | Hi-Energy Ionizer — +7 DAM | Mag. Accelerator — projectile speed ×2 | Recycler — free 4th shot |
| Plasma Defender 0x01000853 | Hi-Cap Terminal — +32 clip | Scope — zoom +20 | Sheath Stabilizer — spread −0.2 |
| Laser Pistol 0x0100084D | Combat Sights — **effect None** | Focus Optics — +3 DAM | Recycler — free 4th shot |
| Katana 0x01000817 | Authentic Blade — +5 DAM | Balanced Grip — RoF +20% | Protective Sheath — +100 max CND |
| Hunting Revolver 0x01000852 | Match Barrel — spread −0.15 | — (empty) | 6-Shot Cylinder — +1 clip |
| Chainsaw 0x01000851 | Alloy Frame — weight −8 | Carbide Teeth — +15 DAM | HD Chain — +800 max CND |
| Baseball Bat 0x0100084C | Cork Core — RoF +20% | Maple Body — +200 max CND | Nails — +6 DAM |
| Assault Carbine 0x01000850 | Ext. Mags — +6 clip | Forged Receiver — +250 max CND | Light Bolt — RoF +20% |
| Anti-Materiel Rifle 0x0100084F | CF Parts — weight −7 | Custom Bolt — RoF +20% | **Suppressor** |
| 25mm Grenade APW 0x0100081B | Exp. Drum — +2 clip | Long Barrel — projectile speed ×2 | Upgraded Int. — RoF +25% |
| 12.7mm SMG 0x0100084E | **Silence** | Stacked Magazine — +6 clip | Laser Sight — spread −0.4 |

(Full EditorIDs/FormIDs are in the generated inventory dump used for this audit; e.g.
Anti-Materiel CF Parts = `NVDLC05ModNVAntiMaterielRifleCarbonFiberParts` 0x01000828,
Suppressor = 0x0100082A, Hunting Revolver Match Barrel = 0x01000834, 6-Shot Cylinder =
0x01000836, 12.7mm SMG Suppressor = 0x01000824.)

GRA’s test mod, `ModTestSuppress` 0x01000A17 “Mod Test Supress”, value 2500, empty DESC,
is named in `ModTest`’s WMI3 with the **Suppressor** effect.

All 41 IMOD EditorIDs/FormIDs (value in caps):

```
NVDLC05ModNVTriBeamLaserRifleHighCapTerminal 0x0100084B 1800
NVDLC05ModNVTriBeamLaserRifleHDCapacitors     0x0100084A 2100
NVDLC05ModNVTriBeamLaserRifleFocusOptics      0x01000849 1900
NVDLC05ModNVRipperHeavyDutyChain              0x01000847 1200
NVDLC05ModNVRipperCarbideTeeth                0x01000846 1500
NVDLC05ModNVPowerFistPortedChambers           0x01000845 1500
NVDLC05ModNVPowerFistHighCapValves            0x01000844 1400
NVDLC05ModNVPowerFistChromedTubes             0x01000843 1200
NVDLC05ModNVPlasmaPistolRecycler              0x01000842  325
NVDLC05ModNVPlasmaPistolMagneticAccelerator   0x01000841  225
NVDLC05ModNVPlasmaPistolHighEnergyIonizer     0x01000840  325
NVDLC05ModNVPlasmaDefenderSheathStabilizer    0x0100083F 1300
NVDLC05ModNVPlasmaDefenderScope               0x0100083E 1200
NVDLC05ModNVPlasmaDefenderHighCapTerminal     0x0100083D 1600
NVDLC05ModNVLaserPistolRecycler               0x0100083C  275
NVDLC05ModNVLaserPistolFocusOptics            0x0100083B  200
NVDLC05ModNVLaserPistolCombatSights           0x0100083A  125
NVDLC05ModNVKatanaProtectiveSheath            0x01000839  850
NVDLC05ModNVKatanaBalancedGrip                0x01000838  950
NVDLC05ModNVKatanaAuthenticBlade              0x01000837 1000
NVDLC05ModNVHuntingRevolverSixShotCylinder    0x01000836 1100
NVDLC05ModNVHuntingRevolverMatchBarrel        0x01000834 1400
NVDLC05ModNVChainsawHeavyDutyChain            0x01000833 1200
NVDLC05ModNVChainsawCarbideTeeth              0x01000832 1800
NVDLC05ModNVChainsawAlloyFrame                0x01000831 1500
NVDLC05ModNVBaseballBatNails                  0x01000830  315
NVDLC05ModNVBaseballBatMapleBody              0x0100082F  325
NVDLC05ModNVBaseballBatCorkCore               0x0100082E  350
NVDLC05ModNVAssaultCarbineLightBolt           0x0100082D 1950
NVDLC05ModNVAssaultCarbineForgedReceiver      0x0100082C 1500
NVDLC05ModNVAssaultCarbineExtendedMags        0x0100082B 1300
NVDLC05ModNVAntiMaterielRifleSuppressor       0x0100082A 2500
NVDLC05ModNVAntiMaterielRifleCustomBolt       0x01000829 3000
NVDLC05ModNVAntiMaterielRifleCarbonFiberParts 0x01000828 2200
NVDLC05ModNV25mmGrenadeAPWUpgradedInternals   0x01000827 1900
NVDLC05ModNV25mmGrenadeAPWLongBarrel          0x01000826 1300
NVDLC05ModNV25mmGrenadeAPWExpandedDrum        0x01000825 1200
NVDLC05ModNV127mmSMGSuppressor                0x01000824 2800
NVDLC05ModNV127mmSMGStackedMagazine           0x01000823 2200
NVDLC05ModNV127mmSMGLaserSight                0x01000822 2600
ModTestSuppress                               0x01000A17 2500
```

Engine coverage of the mod effects used by GRA: `crates/fnv-combat/src/data.rs:305-350`
(`WeaponStats::modded`) handles Increase Weapon Damage, Increase Clip Capacity, Decrease
Spread, Decrease Weight, Increase Max. Condition, Increase Rate of Fire, Increase Zoom,
Silence, Suppressor, Increase Projectile Speed and Regenerate Ammo (shots). GRA uses no
Split Beam, Decrease Equip Time or VATS Bonus mod. Model swapping for the 7 MWD/WNM
combinations is `crates/fnv-actor/src/records.rs:278-298`; the stored flags are
`Extra::mods` (`crates/fnv-sim/src/inventory.rs`), and the menu/offer is
`engine/nvf-play/src/pipboy/item_mod.rs:226-247`.

### 1.3 New AMMO (27) and AMEF (19)

Every GRA ammo record is a *subtype*: 16 have a `DAT2.consumed_ammo` case/hull/drained
cell at 20–40 %, 16 carry one to three `RCIL` (AMEF) entries, and 15 replace the weapon’s
projectile (4 more only replace its pellet count). This is the heaviest exercise of
`AmmoStats` in any master.

| EditorID | FormID | Name | proj/shot | consumed | effects |
|---|---|---|---:|---|---|
| `NVDLC05Ammo127mmJHPHandLoad` | 0x01000A2B | 12.7mm Round (Hand Load) (GRA) | w | Case127mm 20 % | DMG ×1.65, DT ×2 |
| `NVDLC05Ammo9mmJHPHandLoad` | 0x01000870 | 9mm, JHP (Hand Load) (GRA) | w | Case9mm 25 % | DMG ×1.65, DT ×2 |
| `NVDLC05Ammo5mmJSPHandLoad` | 0x01000871 | 5mm, JSP (Hand Load) (GRA) | w | Case5mm 20 % | DMG ×1.3, DT −10, CND wear ×1.5 |
| `NVDLC05Ammo556mmMatchHandLoad` | 0x0100086F | 5.56mm, Match (Hand Load) (GRA) | w | Case556mm 35 % | DMG ×1.15, spread ×0.65 |
| `NVDLC05Ammo12Ga40BuckMagnum` | 0x01000862 | 12 Gauge, 4/0 Buck Mag. (Hand Loader) (GRA) | 4 | Hull12Ga 25 % | DMG ×1.3, DT −2, CND ×1.15 |
| `NVDLC05Ammo20Ga30BuckMagnum` | 0x01000863 | 20 Gauge, 3/0 Buck Mag. (Hand Loader) (GRA) | 4 | Hull20Ga 35 % | DMG ×1.3, DT −2, CND ×1.15 |
| `NVDLC05Ammo12Ga40Buck` | 0x01000861 | 12 Gauge, 4/0 Buck (GRA) | 4 | Hull12Ga 40 % | — (4 pellets, less DT loss) |
| `NVDLC05Ammo20Ga30Buck` | 0x01000860 | 20 Gauge, 3/0 Buck (GRA) | 4 | Hull20Ga 40 % | — |
| `NVDLC05Ammo12GaDragonsBreath` | 0x0100085F | 12 Gauge, Dragon's Breath (GRA) | 7 | Hull12Ga 40 % | DMG ×0.9 + own BB projectile |
| `NVDLC05Ammo12GaFlechette` | 0x0100085E | 12 Gauge, Flechette (GRA) | 5 | Hull12Ga 40 % | DT −6, DMG ×0.9 |
| `NVDLC05Ammo12GaPulseSlug` | 0x0100085D | 12 Gauge, Pulse Slug (GRA) | 1 | — (30 % field set, form 0) | DMG ×0.7 + base `AmmoEffectSlugSpreadReduction` |
| `NVDLC05Ammo20GaPulseSlug` | 0x0100085C | 20 Gauge, Pulse Slug (GRA) | 1 | Hull20Ga 40 % | same |
| `NVDLC05Ammo50MGExplosive` | 0x0100085B | .50 MG, Explosive (GRA) | w | Case50MG 25 % | — ; own explosive projectile `NVDLC0550MGExplosivetProjectile` |
| `NVDLC05AmmoMissileHive` | 0x01000865 | Missile, Hive (GRA) | 9 | — | spread ×20 |
| `NVDLC05AmmoFatMansTinyTots` | 0x01000A09 | Mini Nuke, Tiny Tots (GRA) | 9 | — | spread ×20 |
| `NVDLC05AmmoFatMansBigKid` | 0x01000868 | Mini Nuke, Big Kid (GRA) | w | — | — |
| `NVDLC05AmmoFatMansLowYield` | 0x01000866 | Mini Nuke, Low Yield (GRA) | w | — | — |
| `NVDLC05AmmoFatMansTimed` | 0x01000867 | Mini Nuke, Timed (GRA) | w | — | — |
| `NVDLC05Ammo25mmGrenadePlasma` | 0x0100086B | 25mm Grenade, Plasma (GRA) | w | — | — |
| `NVDLC05Ammo25mmGrenadePulse` | 0x0100086A | 25mm Grenade, Pulse (GRA) | w | — | — |
| `NVDLC05Ammo25mmGrenadeTimed` | 0x01000869 | 25mm Grenade, Timed (GRA) | w | — | — |
| `NVDLC05Ammo40mmGrenadePlasma` | 0x0100086E | 40mm Grenade, Plasma (GRA) | w | — | — |
| `NVDLC05Ammo40mmGrenadePulse` | 0x0100086D | 40mm Grenade, Pulse (GRA) | w | — | — |
| `NVDLC05AmmoFlamerFuelOptimized` | 0x01000875 | Flamer Fuel, Optimized (Vigilant Recycler) (GRA) | w | DrainedFlamerFuelTank 25 % | DMG ×1.3, DT −5, CND ×1.1 |
| `NVDLC05AmmoElectronChargePackOptimized` | 0x01000874 | Electron Charge Pack, Optimized (Vigilant Recycler) (GRA) | w | DrainedECP 35 % | same |
| `NVDLC05AmmoMicroFusionCellOptimized` | 0x01000873 | Microfusion Cell, Optimized (Vigilant Recycler) (GRA) | w | DrainedMFC 35 % | same |
| `NVDLC05AmmoSmallEnergyCellOptimized` | 0x01000872 | Energy Cell, Optimized (Vigilant Recycler) (GRA) | w | DrainedSEC 40 % | same |

`w` = uses the weapon’s projectile count (0 in DAT2); blank consumed = form 0 / no item.
The 19 AMEF records are `Damage Mod`, `DT Mod`, `Spread Mod` and `Weapon Condition Mod`
with Multiply/Subtract, e.g.:

- `NVDLC05AmmoEffectJHPDamageBonus` 0x0100091E — Damage ×1.65
- `NVDLC05AmmoEffectJHPDTPenalty` 0x0100091F — DT ×2
- `NVDLC05AmmoEffectJSPDTReduction` 0x0100092D — DT −10
- `NVDLC05AmmoEffectOptimizedDamageBonus` 0x01000924 / `…DTBypass` 0x01000925 / `…ConditionPenalty` 0x01000923 — ×1.3 / −5 / ×1.1
- `NVDLC05AmmoEffectMatchDamageBonus` 0x0100091A / SpreadReduction 0x0100091B — ×1.15 / ×0.65
- `NVDLC05AmmoEffectMagnumDamageBonus` 0x01000903 / DTReduction 0x01000902 / ConditionPenalty 0x01000904 — ×1.3 / −2 / ×1.15
- `NVDLC05AmmoEffectFlechetteDTReduction` 0x01000901 / `…DAMReduction` 0x01000ABB — −6 / ×0.9
- `NVDLC05AmmoEffectDragonsBreathDAMReduction` 0x01000ABF — ×0.9
- `NVDLC05AmmoEffectPulseSlugDAMReduction` 0x01000AC5 — ×0.7 (plus base `AmmoEffectSlugSpreadReduction` from FalloutNV.esm)
- `NVDLC05AmmoEffectMissileHiveSpreadIncrease` 0x01000A20 / `…FatMansTinyTotsSpreadIncrease` 0x01000A0E — ×20

Engine: `AmmoStats.effects` is filled from **all** `RCIL` subrecords
(`crates/fnv-combat/src/data.rs:1039-1056`), and `apply_effects` uses Damage Mod / DT Mod
/ DR Mod / Spread Mod / Weapon Condition Mod (`crates/fnv-combat/src/damage.rs:292-301`,
`spread.rs:115`, `condition.rs:38`). `consumed` (case/hull/drained cell) is the spent-ammo
path (`docs/spec-notes/spent-ammo-items.md`).

### 1.4 New challenges (21)

All 21 have flags `4` (“Show Zero Progress”), threshold and interval as below, SCRI a
reward effect script; no other challenge flags. Types are the engine’s CHAL codes.

| EditorID | FormID | Name | type | thr | v1/v2/v3 | SNAM | XNAM |
|---|---|---|---:|---:|---|---|---|---|
| `NVDLC05ChallengeDyinAintMuchOfALiving` | 0x01000A6C | (GRA) Dyin' Ain't Much of a Living ** | Kill from list (0) | 5 | 0/0/0 | NCR/Legion hit-squad list | `PerkCowboyWeapons` |
| `NVDLC05ChallengeEvenAGodKingCanBleed` | 0x01000A6A | (GRA) Even a God-King Can Bleed ** | Hit enemy (3) | 1 | **1** head / **3** cripple / 0 | **`FortCaesar` 0x00121FEF** | `…Weapons` (Throwing Spear) |
| `NVDLC05ChallengeSicSemperTyrannis` | 0x01000A68 | (GRA) Sic Semper Tyrannis ** | Kill form (1) | 1 | 0/0/**4** (1-hand pistol) | `VHDKimball` 0x0013002D | — |
| `NVDLC05ChallengeBenefitOrAHazard` | 0x01000A67 | (GRA) Benefit Or a Hazard * | Kill category (2) | 15 | 0/**7** robots/0 | — | `…Weapons` |
| `NVDLC05ChallengeVault13sRevenge` | 0x01000A65 | (GRA) Vault 13's Revenge ** | Kill category (2) | 15 | 0/**5** super mutants | — | `…Weapons` |
| `NVDLC05ChallengeManMachineInterface` | 0x01000A63 | (GRA) Man-Machine Interface *** | Kill from list (0) | 10 | 0/0/0 | Mr Gutsy/Sentry list | `…Weapons` |
| `NVDLC05ChallengeCrackerjackTiming` | 0x01000A60 | (GRA) Crackerjack Timing *** | Kill from list (0) | 10 | 0/0/0 | Cazador list | `…Weapons` |
| `NVDLC05ChallengeTheSameCouldBeSaid` | 0x01000A5D | (GRA) The Same Could Be Said of All Religious Weapons * | Kill category (2) | 15 | 0/**6** feral ghouls | — | `…Weapons` |
| `NVDLC05ChallengeASlaveObeys` | 0x01000A5A | (GRA) A Slave Obeys * | Kill form (1) | 1 | 0/0/0 | `NVCRMrHouse` 0x001376D0 | `…Weapons` |
| `NVDLC05ChallengeArmedForBear` | 0x01000A58 | (GRA) Armed For Bear *** | Kill from list (0) | 15 | 0/0/0 | Ranger/officer list | `…Weapons` |
| `NVDLC05ChallengeAgainstAllTyrants` | 0x01000A54 | (GRA) Against All Tyrants *** | Kill from list (0) | 10 | 0/0/0 | named Legion list | `…Weapons` |
| `NVDLC05ChallengeCuriosAndRelics` | 0x01000A53 | (GRA) Curios and Relics | Do damage (8) | **10000** | 0/0/0 | — | 55 unique weapons |
| `NVDLC05ChallengeNeNeNeNe` | 0x01000A51 | (GRA) Ne Ne Ne Ne... * | Hit enemy (3) | 5 | **4** right arm / **3** cripple / 0 | — | `ShotgunSurgeonWeaponsList` |
| `NVDLC05ChallengeYouDontBelong` | 0x01000A50 | (GRA) You Don't Belong In This World! * | Kill category (2) | 10 | 0/**4** abominations | — | `…Weapons` |
| `NVDLC05ChallengeOverkill` | 0x01000A4E | (GRA) Overkill * | Kill category (2) | 20 | 0/**1** animals | — | `…Weapons` (Fat Man/Fat Mine) |
| `NVDLC05ChallengeWhiteLineNightmare` | 0x01000A4D | (GRA) White Line Nightmare ** | Kill from list (0) | 20 | 0/0/0 | Fiend/Viper/Jackal list | `…Weapons` |
| `NVDLC05ChallengeTalkAboutOwned` | 0x01000A4C | (GRA) Talk About Owned ** | Kill from list (0) | 1 | 0/0/0 | Benny bases | `…Maria` |
| `NVDLC05ChallengeDeathclawProHunter` | 0x01000A4B | (GRA) Deathclaw Pro Hunter *** | Kill from list (0) | 5 | 0/0/0 | deathclaw list | `…WeaponList` |
| `NVDLC05ChallengeHistoricalPropriety` | 0x01000A4A | (GRA) Historical Propriety ** | Kill form (1) | 1 | 0/0/0 | `FortCaesar` 0x00121FEF | `…List` (knives) |
| `NVDLC05ChallengeNyahSee` | 0x01000A49 | (GRA) Nyah! See? ** | Kill from list (0) | 10 | 0/0/0 | 95-member families list | **`WeaponMachinegunLIST` 0x0015EAD5** |
| `NVDLC05ChallengeMasterOfTheArsenal` | 0x01000948 | (GRA) Master of the Arsenal | Do damage (8) | **10000** | 0/0/0 | — | 38 GRA weapons |

The reward scripts (SCPT 0x01000A6D–0x01000A80, 0x01000960, 0x01000A3E) are all
`ScriptEffectStart`: `Player.RewardXP 250/500/1000`, then increment one of six
`NVDLC05MQ00` quest variables and `AddAchievement 71–75` on the third one-/two-/three-star
challenge. Those variables (`nOneStarChallengesCompleted` etc.) are **declared** in
`NVDLC05MQ00SCRIPT` (SCPT 0x0100093B: 10 `SLSD`/`SCVR` pairs), so they are ordinary quest
variables, not undeclared names. `RewardXP` and `AddAchievement` exist in the engine
(`crates/fnv-game/src/functions/mod.rs:383`, `player.rs:133`).

### 1.5 Everything else GRA adds (and why it matters)

- **Vendor subsystem** — 17 new `CONT` (22 total, the five `VLootSackVendor*` overrides
  aside; `NVDLC05VendorContainer*` 0x01000976–0x01000985 and 0x01000AB0), 131 new `LVLI`
  (weapon/ammo/mod lists, many whose names carry a 33/50/66/75 chance — `LVLD`
  chance-none, e.g. 66 on the `…33` lists — and `LVLF` “Use All”), 17 placed container REFs in the hidden interior
  `NVDLC05VendorChestsCell` (0x010009E5) — one or two per fixed merchant, plus the special
  `188GR` and unique containers — and the start-game quest `NVDLC05MQ00` 0x0100093C /
  script `NVDLC05MQ00SCRIPT` 0x0100093B.
- **Base-record injection** — 15 `FLST` overrides: the 12 gauge/20 gauge/25mm/40mm/
  5mm/5.56mm/9mm/.50 MG/12.7mm/missile/microfusion/energy-cell/electron-charge/flamer-fuel
  ammo lists each gain the GRA subtypes; `WeaponPowerfist` is a byte-identical copy.
  Five `CONT` overrides (`VLootSackVendorWasteland*` 0x00167AC9–0x00167ACD, the
  **travelling merchants’** stock sacks) gain three `LVLI` each:
  `NVDLC05VendorWeapRandom`, `…AmmoRandom`, `…ModRandom`.
- **Recipes / perk** — 18 `RCPE` (workbench: 7 Mad Bomber explosives, 4 Vigilant
  Recycler optimized cells, 6 hand-load rounds and the Powder Charge Efficient recipe,
  which needs **Hand Loader + the Schematics - Powder Charge note** rather than Mad
  Bomber) and `PERK NVDLC05MadBomber` 0x0100092E
  (level 6, Repair 45 / Explosives 45; two `CTDA` function 495
  `GetPermanentActorValue`). The Mad Bomber recipes’ visibility has a `CTDA` function 449
  `HasPerk` on 0x0100092E.
- **Projectiles/explosions** — 23 `PROJ`, 17 `EXPL`, 41 `TXST`, 103 `STAT` (first-person
  mod models), 21 `SOUN`; the unique weapons’ scripted effects (`NVDLC05PulseSlugScript`
  0x01000905, `NVDLC05DragonsBreathEffectScript` 0x01000ABC, `NVDLC05TwoStepGoodbyeEffectSCRIPT`
  0x01000A37, `NVDLC05FlamerShaderEffectSCRIPT` 0x01000AB1, `NVDLC05EstherWeaponSCRIPT`
  0x01000A35).
- **Messages** — `NVDLC05LoadMessage01` 0x0100093E (“…All major and minor weapon
  dealers in the region are rolling in new weapons, ammunition types, and modifications.
  Head to your nearest participating vendor…”) and `NVDLC05LoadMessage02` 0x0100093D,
  both `MESG` “Message Box”, shown by the setup quest ~20 s after a new game.
- **A dev placement** — `TestMentats` (base cell 0x00108BED) contains a GRA `REFR`
  stored as **0x02000801** (master index 2, out of range) whose base is 0x02000800, i.e.
  GRA’s own The Faderator 0x01000800. `fnvtool world refs` shows the repaired
  0x01000801 / 0x01000800 pair (`docs/spec-notes/esm.md` documents the same in-game).

---

## 2. What it exercises in NVForever

| Path | GRA’s use | Engine state | Where |
|---|---|---|---|
| Weapon mod attach/detach | 40 IMODs, 3 slots, sparse slots, None-effect mod, suppressors, clip/damage/weight/CND/RoF/zoom/projectile-speed/regen | Implemented; flags in `Extra::mods`, `WeaponStats::modded`, `Weapon::model_for`, ITEMS mod menu | `crates/fnv-combat/src/data.rs:305-350`, `crates/fnv-actor/src/records.rs:278-298`, `engine/nvf-play/src/pipboy/item_mod.rs` |
| Ammo subtypes / DAM+DT | 18 hand-load/optimized rounds, 9 AMEFs, 13 projectile overrides | Implemented, including repeated `RCIL` and cross-plugin AMEFs | `crates/fnv-combat/src/data.rs:1039-1056`, `damage.rs:292-301` |
| Spent cases/hulls | every hand-load round names a case/hull at 20–40 % | Implemented for the player | `docs/spec-notes/spent-ammo-items.md` |
| Challenges | 21 CHAL, 9 type 0, 5 type 2, 3 type 1, 2 type 3, 2 type 8 | Implemented; two counting gaps (§4) | `crates/fnv-game/src/challenges.rs` |
| Vendor lists | 20 containers + 131 LVLI + 5 sack overrides | LVLI/COED/“Use All” implemented; **stock wiring for fixed vendors missing** (§4) | `engine/nvf-play/src/menu.rs:295-301` |
| Unique names | FULL strings (“Paciencia (GRA)”, `!`, apostrophes) | Read from FULL | `data.rs` name maps |
| Recipe/perk | Mad Bomber + 18 workbench recipes | RCPE and PERK readers exist; `HasPerk`/GetPermanentActorValue conditions evaluate | `crates/fnv-game/src/crafting.rs`, `data.rs:1343-1347`, `chargen.rs:418-421` |
| Scripts | setup quest moves 17 containers, 25 MoveTo, 195 AddFormToFormList over 27 lists, faction/position fixes; 10 INFO overrides with Begin+End scripts | Functions registered; line-5-play notes the 17 moves observed | `docs/design/layer5-play.md:277` |

The **mod system is real** in NVForever (the prompt’s “WMOD?” is `IMOD`): the plugin
adds 40 mods, and the engine’s spec note (`docs/spec-notes/weapon-mods.md`) documents the
same slot/effect/model rules. GRA is the richest test of it because it adds a *live*
modded weapon for nearly every effect the engine implements (all but Split Beam), plus
two edge cases the base game does not have: an **empty slot 2 with a live slot 3**
(Hunting Revolver) and a **mod whose effect is `None`** (Laser Pistol Combat Sights).

---

## 3. Cross-check against the base game (parser risks)

**Subrecord kinds.** Comparing `fnvtool esm survey` of FalloutNV.esm alone with GRA alone:
GRA uses **no WEAP, IMOD, AMMO, PROJ, EXPL or CHAL subrecord kind that the base game does
not already use**. The only GRA-only structural novelty in the whole plugin is **`PNAM` on
INFO**: all 10 overridden INFOs carry a 4-byte `PNAM` whose FormID is **0**; base
FalloutNV.esm INFOs carry no `PNAM` at all. The schema knows `PNAM` (“Previous INFO”), and
the engine reads it as `has_previous = true, previous = None`
(`crates/fnv-game/src/data.rs:3093-3096`), and `follow_previous` ignores PNAM 0 for
ordering (`data.rs:2639-2665`). Not a bug, but it is the one place GRA is structurally new.

**Repeated subrecords.** GRA’s `RCIL` ×3 and `WEAP SNAM` ×2 are *not* new: the base game
already has AMMO with up to 4 `RCIL` and WEAP with 2 `SNAM`. The engine’s `all(d, b"RCIL")`
/ `all(d, b"SNAM")` handle them (`data.rs:1041`, `fx.rs:470-481`).

**Flag bits.** GRA’s WEAP `DNAM.flags1` uses “Has Scope”, “Is Automatic”, “Ignores Normal
Weapon Resistance”, “Hide Backpack”, “Don’t Use 1st Person IS Animations” — all base bits.
AMMO DATA flags are 0 everywhere. CHAL flags are only bit 2 (Show Zero Progress). The
record-header bits 0x20000000 / 0x08000000 exist on base weapons too (see §1.1) and are not
interpreted by the engine as playability.

**Overrides are the real cross-check, and GRA is not additive.** 147 records share a
FormID with FalloutNV.esm (52 top-level records + 95 placed refs):

- **3 WEAP**: `Weap10mmPistol` 0x0000434F, `WeapNVRechargerRifle` 0x00121154,
  `WeapGrenadeFrag` 0x00004330. The only difference is the DNAM “attack shots/sec”
  float: 2.749999523 → 2.75, 4.260004043 → 4.260000228, 0.652173936 → 0.652199983.
  (Nothing else changes; these are probably rounding cleanups.)
- **2 EXPL**: `TimeBombExplosion` 0x0013D532 gets **damage 150 → 300**, radius
  512 → 1024, `is_radius` 1024 → 1536; `GrenadeNukaFireBurst` 0x0001FA76 gets
  **damage 500 → 350** and `sound_2` 0x00035E70 → GRA `0x0100096D`.
- **1 PROJ**: `TimeBombProjectile` 0x0013D533 now uses explosion 0x0013D532 instead of
  base 0x0000446C.
- **15 FLST**: 14 ammo lists gain GRA ammo; `WeaponPowerfist` is unchanged.
- **5 CONT**: the travelling merchants’ sacks gain 3 GRA `LVLI` each.
- **10 DIAL + 10 INFO**: the barter/repair topics of Mick (three lines), Ralph,
  Alexander, the Vendortron, Cliff Briscoe, Gloria Van Graff, Torres and the Nellis
  munitions vendor gain an **INFO Begin script that caps their caps** (5000/6000/7000/
  8000) and, for some, an **End script that calls `ShowBarterMenu` with a reputation
  discount of 10–30**; Gloria’s line also calls `0x010009E7.EnterTrigger player` so the
  GRA container’s OnTriggerEnter script runs (`NVDLC05GloriaVanGraffGRAContainerSCRIPT`
  0x01000AC0, which caps 0x0011A2A1 at 7000 caps).
- **80 REFR + 3 ACHR + 12 ACRE + 2 CELL + 1 STAT + 1 TXST + 1 NAVI/NAVM**: mostly
  identical copies (only REFR 0x00109A06 moves, by ~339 units) and the EDID additions on
  `VendortronContainerREF` 0x000ED4CF and `VendorContainerAlexanderREF` 0x000E605F.

Consequence for tests: any golden/capture made **without** GRA differs once GRA is in the
load order (Time Bomb explosion, Nuka-Grenade blast and sound, 10mm/Recharger/Frag fire
rate). The audit’s own engine coverage numbers show the same picture: GRA 6,853
subrecords decoded 97.48 % ok vs base 98.11 %, but all 173 GRA unknowns are the
already-known RCPE `DATA/RCIL/RCQY/RCOD`, NAVI/NAVM and `PERK DATA` layouts — the engine
reads RCPE/PERK by hand (`crates/fnv-game/src/crafting.rs`, `data.rs:1343-1347`), so this
is schema coverage, not a GRA parser surprise.

**The out-of-range REFR** is worth keeping in the test set: `fnvtool world refs --cell
TestMentats` resolves it to 0x01000801 with base `WeapNVDLC00Faderator` 0x01000800, and
`esm loadorder` reports `bad_master_index: 0`. This is the documented xEdit/game rule
(`docs/spec-notes/esm.md`, `docs/design/layer1.md:242`), and GRA is the only master that
exercises it.

---

## 4. Top 5 likely gaps / bugs

### 4.1 — GRA’s fixed-vendor stock never reaches the barter menu (high)

**Observed data.** GRA pre-fills 17 persistent containers (`NVDLC05VendorContainer*`,
e.g. `…Gunrunners` 0x010009F0, `…UniqueGunrunners` 0x010009E9, `…MickAndRalph`
0x010009ED, `…Chet` 0x010009F3) in hidden interior `NVDLC05VendorChestsCell` 0x010009E5,
and the start-game script `NVDLC05MQ00SCRIPT` moves each to its vendor
(`0x010009F0.MoveTo 0x000F2EAA`, then SetPos, 17 containers) and sets its owner to the
vendor/faction (a dead merchant’s container goes to the Vendortron or another live spot
instead). The containers hold the GRA-only stock: `…UniqueGunrunners`
(0x01000985) holds Esther 0x01000804, Bozar 0x01000806, Medicine Stick 0x0100080E,
Gehenna 0x0100080F, Two-Step Goodbye 0x01000809 and Sleepytyme 0x0100080D; `…Gunrunners`
(0x01000981) holds `NVDLC05VendorWeapListGunRunners` 0x01000A04 (11 GRA weapons),
`NVDLC05VendorAmmoGunRunners` 0x0100099A and three mod lists. The base
game’s fixed vendor stock (e.g. Vendortron’s XMRC 0x000ED4CF → `VendorContainerGunRunnerHQ`
0x000ED4D0) is **not edited** and contains only base items.

**Engine.** `engine/nvf-play/src/menu.rs:295-301` (`merchant_stock`) resolves the stock
to `SetMerchantContainer`, else the reference’s XMRC, else the merchant itself; the menu
documentation says the same (`engine/nvf-play/src/menu/model.rs:686-690`). Nothing reads
the 17 GRA containers or the `NVDLC05VendorContainer*` refs. So on the current code path
the Vendortron will open 0x000ED4CF (base stock) and the GRA uniques will not be sold.
The GRA load message itself says “All major and minor weapon dealers … are rolling in new
weapons” (`NVDLC05LoadMessage01` 0x0100093E), and the vendor page records Vendortron as
selling GRA uniques — so this is a user-visible missing feature, not just a data quirk.

The exact way the original links these placed containers to the merchant’s barter menu
was **not captured** in the data (no XMRC/XLKR points at them; the script only moves and
owns them) — mark that part as inference. The code-level observation is certain: today
nothing in `engine/nvf-play` consults those containers for barter.

**Not affected:** the five **travelling merchant sacks** are true CONT overrides and do
get the GRA random lists directly (§1.5), so that stock should appear through the normal
XMRC path.

Test: §5 T2/T3.

### 4.2 — CHAL “hit an enemy” ignores its victim filter (`SNAM`) (medium-high)

`challenge_hit` counts a type-3 hit when the body part, hit kind and weapon filters pass;
it never checks `d.form1` (SNAM):

```
crates/fnv-game/src/challenges.rs:198-214
  pub(crate) fn challenge_hit(...) {
      ...
      for c in self.challenge_list(kind::HIT_ENEMY) {
          let d = &data.challenge_defs[&c];
          let what = match d.value2 { HIT_CRIPPLE => crippled, ... };
          if what && (d.value1 == 0 || part == Some(d.value1))
                 && self.weapon_passes(d, weapon, false) { self.challenge_step(c, 1.0); }
      }
```

GRA’s `NVDLC05ChallengeEvenAGodKingCanBleed` 0x01000A6A is a type-3 challenge with
`value1=1` (head), `value2=3` (cripple), `SNAM = FortCaesar` 0x00121FEF and
`XNAM = NVDLC05ChallengeEvenAGodKingCanBleedWeapons` (only `WeapNVThrowingSpear`). Its
description is “Cripple Caesar’s head with Throwing Spears.” With this code any actor’s
head crippled by a throwing spear counts, not only Caesar. **No base-game challenge uses
SNAM on a type-3 record** (I decoded all 105 FalloutNV.esm CHALs: 16 are “Hit an Enemy”,
none has SNAM), so GRA is the sole exerciser of this bug. Fix: `d.form1` must match the
target or its base, as `challenge_kill` already does for types 0/1
(`challenges.rs:172-190`).

### 4.3 — CHAL weapon filters ignore script-added form-list members (medium)

`weapon_passes` checks `XNAM` with `self.in_list(d.form2, w)`, and `in_list` reads only
the **authored** map:

```
crates/fnv-game/src/challenges.rs:142-144
  fn in_list(&self, list: Option<FormId>, form: FormId) -> bool {
      list.and_then(|l| self.data.form_lists.get(&l)).is_some_and(|l| l.contains(&form))
  }
```

The engine has a correct merged view — `list_members` merges `Game::form_lists` (scripts’
`AddFormToFormList`) with `data.form_lists` (`crates/fnv-game/src/functions/refs.rs:575-582`)
— but the challenge filter does not use it. GRA’s setup script edits **`WeaponMachinegunLIST`
0x0015EAD5** (`AddFormToFormList 0x0015EAD5 0x0100084E`, plus the GRA LMG/assault carbine,
CZ57 and Silenced .22 SMG). `NVDLC05ChallengeNyahSee` 0x01000A49 (type 0, “Kill Chairmen,
White Gloves, or Omertas with any submachine gun, light machine gun, or minigun”) names
`XNAM = WeaponMachinegunLIST`. So a kill with the **GRA 12.7mm SMG 0x0100084E** or
**Bozar 0x01000806** is added to the list by the script and `IsInList 0x0015EAD5
0x0100084E` will answer 1, but the challenge will not count it. `NVDLC05ChallengeNeNeNeNe`
uses base `ShotgunSurgeonWeaponsList`, untouched by GRA, so it is unaffected.

Fix: use `list_members(self, d.form2)` in `in_list` (or in `weapon_passes`), as every other
form-list consumer does.

### 4.4 — Mod-menu comparison cards are blank for two GRA effects (low)

`effect_text` has wording for every GRA effect (`engine/nvf-play/src/pipboy/item_mod.rs:275-295`),
but `figure` — the function behind the top/bottom cards and the `+N` gain — handles no
**Increase Projectile Speed** and no **Regenerate Ammo (shots/seconds)**
(`item_mod.rs:444-457`). GRA has four such mods:

- `NVDLC05ModNV25mmGrenadeAPWLongBarrel` 0x01000826 (projectile speed ×2)
- `NVDLC05ModNVPlasmaPistolMagneticAccelerator` 0x01000841 (projectile speed ×2)
- `NVDLC05ModNVLaserPistolRecycler` 0x0100083C (free 4th shot)
- `NVDLC05ModNVPlasmaPistolRecycler` 0x01000842 (free 4th shot)

On those rows the list shows the effect line, but the comparison card and the gain are
empty. This is a UI completeness gap, not a rules bug. The base game has the same gap on
the Recharger Pistol’s `ModNVLaserRCWRecycler` 0x0010C854 (also “Regenerate Ammo
(shots)”); GRA adds four more such mods, so it is more visible here.

### 4.5 — GRA silently changes base-game combat numbers, so base-only test oracles are invalid (medium)

GRA is not additive. With GRA loaded, the engine reads GRA’s winning records for:

- **Time Bomb**: `TimeBombExplosion` 0x0013D532 damage 150 → 300, radius 512 → 1024,
  `is_radius` 1024 → 1536; `TimeBombProjectile` 0x0013D533 now points at 0x0013D532
  instead of 0x0000446C.
- **Nuka-Grenade**: `GrenadeNukaFireBurst` 0x0001FA76 damage 500 → 350 and a new GRA
  `sound_2` 0x0100096D.
- **10mm Pistol / Recharger Rifle / Frag Grenade** fire-rate floats (see §3).
- **Ammo list membership**: 14 base ammo FLSTs gain GRA rounds (appended, so the plain
  round stays first), so a base weapon’s Ammo Swap list gains entries.
- **Vendor sacks** gain GRA stock.

Any parity capture/golden, smoke scenario, or unit fixture that assumes the base-game
explosion table or ammo lists will mismatch when GRA is present. This is the single
biggest “silent” risk of the DLC: no code changes are needed to make it right, but the
test matrix must say whether GRA is in the load order for every combat/ammo/vendor case.
The engine’s own `ADDON_MASTERS` default means GRA is normally **in**.

(For completeness: `fnvtool esm coverage` reports 97.48 % of GRA’s 6,853 subrecords
decoded, 173 unknown, all in RCPE/NAVI/NAVM/PERK; base is 98.11 %. The engine has
hand-written readers for RCPE and PERK, so this is not a live parser gap — but it is the
place to watch if a future GRA record uses a new RCPE layout.)

---

## 5. Test plan (no run performed here)

All commands are for a later attended/unattended run; `RUST_LOG=info` shows the quoted
lines. The binary is the engine’s `nvforever` (`cd engine; cargo run --release --bin
nvforever -- …`). GRA is loaded automatically; do not pass a plugin list.

### T1 — the GRA setup quest and all script paths run

```
cd engine
RUST_LOG=info cargo run --release --bin nvforever -- \
  --cell Goodsprings --play --graphics enhanced
```

Run ~30 s. Pass:

- `message box shown: Gun Runners' Arsenal …` twice, around 20 s (MESG 0x0100093E
  then 0x0100093D; the setup script delays 5 s in `nDLCSetup 4`). The second one’s text
  begins “Gun Runners' Arsenal has been loaded.”
- no `unhandled script function` / `CallFailed` for `AddFormToFormList`, `SetOwnership`,
  `SetPos`, `MoveTo`, `SetEssential` or `AddToFaction` in the GRA unit.
- `fnvtool`-side (read-only) confirms the 17 container refs; in-game, a second run with:
  `NVF_PLAY_TEST_CONSOLE=25:010009F0.GetInCell 000DAC02;25:010009F0.GetPos X;25:010009E9.GetInCell 000DAC02`
  should log `1`, `-11064` and `1` (the setup moved them across unloaded cells).

### T2 — fixed vendor stock (gap 4.1)

```
RUST_LOG=info NVF_PLAY_TEST_BARTER=000F2EAA \
  cargo run --release --bin nvforever -- --cell GunRunners --play \
  --graphics enhanced --screenshot /tmp/gra-vendortron.png
```

`000F2EAA` = VendortronRef, cell `GunRunners` 0x000DAC02. Look for:

- `menu: barter with 0x000F2EAA: stock in 0x000ED4CF` — the base stock box.
- the merchant list. **Expected to fail** if gap 4.1 is real: no Esther 0x01000804,
  Bozar 0x01000806, Medicine Stick 0x0100080E, Sleepytyme 0x0100080D or any
  `NVDLC05Weap*Custom` in the list.
- `barter: … sells Weapons, Armor, Books, Miscellaneous (its services); offers services
  now: …` proves the service filter, not the stock.

### T3 — prove the GRA vendor data itself is good (the control for T2)

```
RUST_LOG=info NVF_PLAY_TEST_MENU=010009E9 \
  cargo run --release --bin nvforever -- --cell NVDLC05VendorChestsCell --play
```

`010009E9` = `NVDLC05VendorContainerUniqueGunrunnersREF`, base 0x01000985. Pass: the
container list contains Esther, Bozar, Medicine Stick, Gehenna, Two-Step Goodbye and
Sleepytyme (6 CNTO items). This isolates “the data/container/LL path works” from “the
vendor will not open it”.

Then the record-level vendor override:

```
NVF_PLAY_TEST_MENU=00178A1B \
  cargo run --release --bin nvforever -- --cell NVVendorChestsCell --play
```

`00178A1B` = `VendorContainerMojaveOutpostMerchantREF`, base `VLootSackVendorWastelandT2Mojave`
0x00167AC9, which GRA adds three lists to. Pass: the list contains GRA weapons/ammo/mods
(e.g. `NVDLC05WeapLaserPistolCustom`, `12 Gauge, 4/0 Buck (GRA)`, `NVDLC05ModNV*`) —
`NVDLC05VendorWeapRandom` 0x010009B5 is the four energy GRA weapons, `…AmmoRandom`
0x010009A2 the GRA ammo and `…ModRandom` 0x010009B6 the GRA mods. This path should work
even if T2 fails.

### T4 — ammo subtypes, DAM/DT effects and the spent-case roll

Base 12.7mm SMG + GRA JHP (the cleanest subtype test, because the weapon is base):

```
NVF_PLAY_TEST_GIVE=001429D1:1,01000A2B:60 \
NVF_PLAY_TEST_EQUIP=001429D1 NVF_PLAY_TEST_NO_SPREAD=1 \
NVF_PLAY_TEST_CONTROL=8:aimactor,9:fire,10:fire,11:fire \
  cargo run --release --bin nvforever -- --cell GunRunners --play
```
Pass lines:

- `combat: weapon WeapNV127mmSubmachineGun (0x001429D1), ammo NVDLC05Ammo127mmJHPHandLoad, magazine 21/21, 1 projectile(s) per shot`
- for each shot, `combat: spent ammo item 0x001429D3 from NVDLC05Ammo127mmJHPHandLoad given to the player (20 % chance)` (Case127mm is 0x001429D3).
- compare the target’s Health before/after (`<ref>.GetAV Health` via
  `NVF_PLAY_TEST_CONSOLE`) against the same shot with base 12.7mm 0x001429CF; JHP should
  do ×1.65 damage before, and ×2 DT after the DT step.

GRA AMR + explosive .50 MG (projectile override + blast):

```
NVF_PLAY_TEST_GIVE=0100084F:1,0100085B:20 \
NVF_PLAY_TEST_EQUIP=0100084F NVF_PLAY_TEST_NO_SPREAD=1 \
NVF_PLAY_TEST_CONTROL=8:aimactor,9:fire,10:fire,11:fire \
  cargo run --release --bin nvforever -- --cell GunRunners --play
```

Pass: `combat: weapon NVDLC05WeapNVAntiMaterielRifleCustom (0x0100084F), ammo NVDLC05Ammo50MGExplosive, magazine 8/8, 1 projectile(s) per shot`;
`combat: spent ammo item 0x00140AA6 … (25 % chance)`; and the target’s Health drops by
the blast (plus any `combat: blast on …` / limb lines); the base .50 MG gives a single
non-explosive bullet instead. The projectile is
`NVDLC0550MGExplosivetProjectile` 0x01000915 → `NVDLC0550MGExplosiveExplosion` 0x01000914.

### T5 — mod attach/detach and figures (sparse slot, suppressor, clip)

```
NVF_PLAY_TEST_GIVE=01000852:1,01000834:1,01000836:1 \
NVF_PLAY_TEST_EQUIP=01000852 \
NVF_PLAY_TEST_PIPBOY=6:open,7:page=items,8:mod=open,9:mod=down,10:mod=use,11:mod=down,12:mod=use \
  cargo run --release --bin nvforever -- --cell GunRunners --play \
  --screenshot /tmp/gra-modmenu.png
```

Pass:

- `pipboy mod: open Hunting Revolver (GRA) (flags 0): Hunting Rev. 6-Shot Cylinder (slot 3), Hunting Rev. Match Barrel (slot 1)`
  — note **slot 2 absent** and slot 3 present (the sparse-slot case). Rows are sorted
  by name, so `mod=down` selects the 6-shot cylinder first and `mod=use` attaches slot 3.
- `pipboy mod: … + Hunting Rev. 6-Shot Cylinder (slot 3, flags 4)`; after the next
  `mod=down`/`mod=use`, `… + Hunting Rev. Match Barrel (slot 1, flags 5)`.
- `combat: weapon NVDLC05WeapNVHuntingRevolverCustom mods 5 on: damage 58, clip 6, min spread 0.20, sight FOV …`
  (the `mods N on` line is `engine/nvf-play/src/combat.rs:2585-2587`; clip 5 + 1 = 6,
  spread 0.35 − 0.15 = 0.20).
- the ITEMS name gains “ +” (`modded_name`), the 6-shot cylinder’s comparison card reads
  Clip 5 → 6, gain +1, and the Match Barrel card reads Spread 0.35 → 0.20, gain −0.15.

Test the dev records in the same run: `NVF_PLAY_TEST_GIVE=01000A18:1,01000A17:1`, equip
`ModTest`; the mod menu must offer three slots (CF Parts, Custom Bolt, **Mod Test Supress**)
and `mods 4 on` must show “Silent” sound level and a damage/rate change. This is a
self-contained mod-system test that does not depend on vendor luck.

### T6 — challenge counting: the two bugs

**4.2 (type 3 victim):**

1. Spawn/teleport a non-Caesar actor (an NCR trooper) and give the player a throwing
   spear (`WeapNVThrowingSpear`, find its FormID in `fnvtool esm inventory`).
2. `NVF_PLAY_TEST_CONTROL=…:aimnpc=1,fire` to hit the head; cripple it (a low-health
   actor or `SetAV` the head limb condition via `NVF_PLAY_TEST_CONSOLE`).
3. Pass/fail: with the bug, `challenge: (GRA) Even a God-King Can Bleed ** 1/1, completed`
   in the log even though the victim is not FortCaesar 0x00121FEF. With a fix, no step
   until the target is Caesar/FortCaesarRef 0x00121FF0.

**4.3 (script-added lists):**

1. In the same run, `NVF_PLAY_TEST_CONSOLE=25:0015EAD5.IsInList 0100084E` should log 1
   (the setup script added the GRA 12.7 SMG).
2. Kill a Chairman/White Glove/Omerta with the GRA 12.7mm SMG 0x0100084E (or Bozar
   0x01000806). With the bug, no `challenge: (GRA) Nyah! See? …` line; killing the same
   actor with a base 10mm SMG 0x00004321 (already in the authored list) increments it.

**4.1 control:** `NVF_PLAY_TEST_CONSOLE=…:GetChallengeProgress` is not needed; the
`challenge:` lines are the proof.

### T7 — Mad Bomber and the GRA recipes

```
NVF_PLAY_TEST_CONSOLE=10:player.AddPerk 0100092E \
  cargo run --release --bin nvforever -- --cell Goodsprings --play
```

Open the workbench (Goodsprings gas station) recipe menu. Pass: the seven Mad Bomber
recipes (Tin Grenade 0x01000936, Fat Mine 0x0100092F, MFC Cluster/Grenade, Nuka-Grenade,
Time Bomb High Yield, Bottlecap Mine Efficient) are listed only after the perk; without
the perk the recipes’ `CTDA` function 449 (`HasPerk` 0x0100092E) hides them. The four
Vigilant Recycler optimized-cell recipes should appear with the base perk, not Mad Bomber.
Also check the level-up perk sheet at level 6 lists “Mad Bomber” bright only with Repair
45 / Explosives 45 (`GetPermanentActorValue`, condition function 495).

### T8 — the out-of-range reference and the dev weapon

```
cargo run --release --bin nvforever -- --cell TestMentats --play \
  --graphics enhanced --screenshot /tmp/gra-faderator.png
```

Pass: a `WeapNVDLC00Faderator` reference on the table (base 0x01000800, ref
0x01000801) — the engine’s repaired 0x02000801. `fnvtool world refs --cell TestMentats`
already shows the repaired pair; the screenshot proves the cell load.

### T9 — GRA load messages / quest completion

The T1 run should also show `stopquest`-style completion and no repeat of the two
messages after a save/load (`ndlcsetup` is a saved quest variable; the form-list edits and
the moved containers are in the save state). Save at 25 s, load, run 10 s: the messages
must not appear again, and `IsInList 0x0015EAD5 0x0100084E` must still be 1.

---

## 6. Notes, caveats, and what was not verified

- **No engine run, no build, no tracked-file edit.** All engine statements are static
  reads; every log line quoted above is the literal format string from the cited source.
  The worktree already had unrelated uncommitted edits (e.g. `crates/fnv-game/src/data.rs`,
  `crates/fnv-game/src/fixes.rs`); this audit changed no tracked file, and the line
  numbers cited are the current working tree’s.
- **GRA’s vendor wiring is the one inference.** The data shows the 17 containers moved
  and owned by each vendor; the data does **not** show an XMRC/XLKR link to them, and the
  engine has no code that reads them for barter. Whether the original engine uses a
  “special inventory” container lookup beyond XMRC was not captured. Treat 4.1 as
  “must be tested in game”, not as a proven original rule.
- **`WMOD` does not exist** in FNV: weapon mods are `IMOD` records, and a weapon names
  them in `WMI1`–`WMI3`. GRA is the largest IMOD set after the base game (41 vs 50).
- **GRA depends only on FalloutNV.esm**; it does not master the story DLCs even though its
  challenge lists name their forms. The load-order resolver reported zero unresolvable
  GRA FormIDs in this install.
- **Two GRA weapons are “(Mad Bomber)” thrown explosives whose names include both tags**
  (`(Mad Bomber) (GRA)`); the engine’s item name is the FULL string, so no suffix logic
  should strip either.
- **The GRA `IMOD` icon path with a space** is real in the BSA:
  `textures\nvdlc05\interface\icons\nvdLC05items_mod_anti_mat_rifle_cf_parts .dds`
  (`fnvtool bsa list`). The engine’s ICON reader trims only leading/trailing whitespace
  (`crates/fnv-sim/src/forms.rs:889`), so the internal space survives; the VFS must be
  case-insensitive for the ESM’s mixed-case `NVDLC05\interface\…` path. Worth one
  screenshot of the mod menu’s picture (T5) as a check.
- **The GRA “ModTest”/“The Faderator” records are shipped dev content.** They are real
  WEAP records; do not treat their presence in the console/`help` list as an engine bug.
  The out-of-range TestMentats placement is likewise intentional.

---

## Appendix A — commands used (all read-only)

```sh
cd /private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf
D="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"

./target/release/fnvtool esm header  "$D/GunRunnersArsenal.esm"
./target/release/fnvtool esm stats   "$D/GunRunnersArsenal.esm"
./target/release/fnvtool esm inventory "$D/GunRunnersArsenal.esm"
./target/release/fnvtool esm loadorder --schema schemas/fnv "$D" FalloutNV.esm GunRunnersArsenal.esm
./target/release/fnvtool esm coverage --schema schemas/fnv "$D/GunRunnersArsenal.esm"
./target/release/fnvtool esm decode --schema schemas/fnv --edid NVDLC05WeapNVAntiMaterielRifleCustom "$D/GunRunnersArsenal.esm"
./target/release/fnvtool esm decode --schema schemas/fnv --formid 01000A6A "$D/GunRunnersArsenal.esm"
./target/release/fnvtool script decompile --schema schemas/fnv "$D" FalloutNV.esm GunRunnersArsenal.esm --form 0100093B
./target/release/fnvtool vfs order "$D"
./target/release/fnvtool world refs --schema schemas/fnv --cell NVDLC05VendorChestsCell "$D" FalloutNV.esm GunRunnersArsenal.esm
./target/release/fnvtool world refs --schema schemas/fnv --cell TestMentats "$D" FalloutNV.esm GunRunnersArsenal.esm
./target/release/fnvtool bsa list "$D/GunRunnersArsenal - Main.bsa"
```

(Also `esm survey --plugin GunRunnersArsenal.esm` vs `--plugin FalloutNV.esm` for the
per-type subrecord sets, and the same `esm decode` over every GRA CHAL/AMMO/IMOD/WEAP.)

## Appendix B — file:line quick index for the findings

- Vendor stock: `engine/nvf-play/src/menu.rs:295-301`,
  `engine/nvf-play/src/menu/model.rs:686-690`; data: `NVDLC05MQ00SCRIPT` (SCPT
  0x0100093B), containers 0x01000976–0x01000985, cell 0x010009E5.
- CHAL type-3 victim: `crates/fnv-game/src/challenges.rs:198-214`; record 0x01000A6A.
- CHAL authored-only lists: `crates/fnv-game/src/challenges.rs:142-144` vs
  `crates/fnv-game/src/functions/refs.rs:575-582`; record 0x01000A49.
- Mod-menu cards: `engine/nvf-play/src/pipboy/item_mod.rs:444-457`; mods 0x01000826,
  0x01000841, 0x0100083C, 0x01000842.
- GRA base overrides: EXPL 0x0013D532/0x0001FA76, PROJ 0x0013D533, WEAP
  0x0000434F/0x00121154/0x00004330 (diffs in §3).
- Out-of-range ref: `TestMentats` 0x00108BED, REFR 0x02000801 → 0x01000801, base
  0x01000800; `docs/spec-notes/esm.md`, `docs/design/layer1.md:242`.
