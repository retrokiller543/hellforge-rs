# hellforge-rs

Rust bindings for the [HellForge](https://github.com/SkyeShade/HellForge) mod SDK. Early days: a mod can load, write to
its log, react to the game's events, change the game's data, add weapons, projectiles, damage types, stratagems, boosters,
entities, enemies, looks and a difficulty level, act on the player's Helldiver and the mission, open screens in the game's UI,
and talk to its copies on the other players' machines.

They are for the released HellForge 0.5.0 and for the nightly builds of 0.6.0. What only the nightlies have is marked with
"0.6.0" below: [The SDK version](#the-sdk-version) says how a mod uses that.

```rust
use hellforge::event::Kill;
use hellforge::{Game, Init, Mod, Result, on, tracing};

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    tracing::info!("Hello from Rust!");
    Ok(())
}

#[on(kill)]
fn killed(_: &Mod<Game>, kill: &Kill) {
    tracing::info!("{} was killed", kill.victim);
}
```

Listeners such as `killed` can be in any module of the mod. What they share is in a `static`, and an `InitCell` is one that
init sets. `cargo doc --open --package hellforge` lists every event under
`Mod`, and says on which thread listeners run.

## New weapons

New content is a type with a trait, whose constants say how it differs from the game's own that it copies:

```rust
mod data {
    hellforge::resources!(); // the names in the mod's hellforge-data.json, and its icons
}

struct Bolt;

impl ProjectileDef for Bolt {
    const BASE: ProjectileId = projectile::LAS58_TALON;
    const DAMAGE: Option<Use<DamageId>> = Some(own(&BoltDamage));
}

struct Rifle;

#[register]
impl WeaponDef for Rifle {
    type Kind = kind::Gun;
    const BASE: ItemId = item::AR23_LIBERATOR;
    const UNIT: Resource<Unit> = data::RIFLE;
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
}

impl GunDef for Rifle {
    const FIRE_RATE: Option<f32> = Some(900.0);
    const MAGAZINE: Option<u32> = Some(60);
}
```

`Kind` says what a weapon is, and the trait of that kind has the settings that only it has. There is one for guns, beams, arcs,
sprays, throwables and melee weapons. `kind::Any` fits every weapon and needs no other trait.

`examples/talon-liberator` is the whole of it, and the docs of `hellforge::content` have the rest: explosions, beams and arcs,
damage types without a base, and builders for values that are only known when the mod loads.

## New stratagems

A stratagem calls in an entity. `Kind` says what they are, and the trait of that kind has the settings that only it has:

```rust
struct HeavySentry;

impl EntityDef for HeavySentry {
    type Kind = kind::Sentry;
    const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
}

impl SentryDef for HeavySentry {
    const FIRE_RATE: Option<f32> = Some(400.0);
    const MAGAZINE: Option<u32> = Some(300);
}

struct CallHeavySentry;

#[register]
impl StratagemDef for CallHeavySentry {
    type Kind = kind::Sentry;
    const NAME: &'static str = "heavy_sentry";
    const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
}

impl SentryStratagemDef for CallHeavySentry {
    const SENTRY: Use<SentryId> = own(&HeavySentry);
}
```

`examples/heavy-sentry` is the whole of it. `examples/pelican-support` calls in a Pelican with a turret of its own, and
`examples/shredder-silo` a silo whose remote counts down before the missile launches. Entities
and stratagems of any other kind have `type Kind = kind::Any;`.

With 0.6.0, `hf.place_stratagem(...)` lists the game's own stratagems, or another mod's, under a heading of the mod's.
`examples/stratagem-headings` does that for the Eagles and the orbital strikes.

An entity can take components from others, in place of its base's:

```rust
impl EntityDef for Brute {
    type Kind = kind::Any;
    const BASE: ResourceId = entity::BILE_WARRIOR;
    parts! { Locomotion: vanilla(entity::CHARGER) }
}
```

One of `kind::Parts` has no base, only its parts. The other lists of a definition have a macro too:
`set_fields!`, `mounts!`, `code!`, `editor_entities!`, `add_tags!` and `remove_tags!`.

## Shorter definitions

`define!` makes the definitions above from their settings alone. It finds the traits, the types and most of the imports:

```rust
define! {
    Round: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) {}

    HeavySentry: Sentry(sentry::AMG43_MACHINE_GUN) {
        title: "Heavy Sentry",
        projectile: own(Round),
        fire_rate: 400.0,
        magazine: 300,
        copy: [entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::FIRING_SOUNDS],
    }

    #[register]
    CallHeavySentry: SentryStratagem(stratagem::AMG43_MACHINE_GUN_SENTRY) {
        name: "heavy_sentry",
        code: [Down, Up, Right, Right, Right, Left],
        cooldown: Duration::from_secs(150),
        traits: [HELLPOD, SENTRY, ARMOR_PIERCING],
        sentry: own(HeavySentry),
    }
}
```

They are the same types with the same traits, so what does not build above does not build here either. Content that differs in
a few values is written once, for a table of `variants`. With `#[register(optional)]`, the mod still loads when HellForge
refuses the content. `examples/stratagem-compendium` has all of that, and the docs of `define!` have the rest.

A listener can be for the mod's own content only, with `#[on(spawn, of = HeavySentry)]`.

## New enemies

An entity becomes an enemy when the game's spawn director knows it. The short way is beside one of the game's own:

```rust
struct SpawnTough;

#[register]
impl EnemyDef for SpawnTough {
    const UNIT: Use<ResourceId> = own(&Tough); // an `EntityDef`
    const LIKE: Option<ResourceId> = Some(entity::BILE_WARRIOR);
    const WEIGHT: Option<f32> = Some(0.2); // one for every five of those
}
```

The other is a `GROUP`, one of the game's or the mod's own, with its own cost and difficulty levels.
`with_tags!`, `without_tags!` and `packages!` set its lists. An `EnemySquadDef` is a
mix of groups that the game sends as a patrol, a bug breach and so on, and an `EnemySwapDef` has one enemy spawn in place of
another. `examples/alpha-scavenger` has all three.

## Boosters

A booster of the mod's own does nothing by itself: the mod asks whether it is in the mission. It needs 0.6.0.

```rust
define! {
    #[register]
    FieldSurgeon: Booster(booster::VITALITY_ENHANCEMENT) {
        title: "Field Surgeon",
        description: "Every kill heals.",
    }
}

#[on(kill)]
fn heal(hf: &Mod<Game>, _: &Kill) -> Result {
    if let Some(surgeon) = hf.id_of(&FieldSurgeon) && hf.booster_active(surgeon)? {
        hf.helldiver().heal(5.0)?;
    }
    Ok(())
}
```

`examples/scorched-beacons` has one that sets enemies on fire.

## Attachments and looks

`AttachmentDef` adds a magazine, a muzzle or another part to the mod's weapons. `PaintDef` is a look for weapons, and
`SkinDef` one for vehicles, the hellpod and the Pelican:

```rust
struct Tiger;

#[register]
impl PaintDef for Tiger {
    const BASE: PaintId = paint::FOREST_CAMO;
    const TITLE: Option<&'static str> = Some("Tiger Stripe");
    swaps! { 0x6C93_BF50_B44E_FBEE => data::TIGER_WEAPON } // a texture of the base, and the mod's
    swatch! { 0xFF9A00, 0x1A1A1A } // the colours on its card
}
```

`examples/tiger-stripe` has one of each look.

With 0.6.0 an attachment can have a projectile and other values of its own. A copy of the game's ammunition is then a choice of
rounds for the mod's weapon, whose `AMMUNITION` is the one that it starts with:

```rust
define! {
    Heavy: Attachment(FULL_METAL_JACKET) {
        weapons: Weapons::new([own(&Rifle)]),
        title: "Heavy Rounds",
        projectile: own(&HeavyRound),
        fields: [WeaponMagazine { capacity: Some(20) }],
    }
}
```

The armory does not show ammunition, so the mod has the player choose: `hf.add_menu_tab(...)` puts a tab into the armory or the
loadout, and `hf.set_item_pick(rifle, slot::AMMUNITION, heavy)` changes the rounds. `examples/heavy-loads` has all of that, and the
docs of `hellforge::armory` the rest.

## A new difficulty level

The game has room for one level after Super Helldive. What a `DifficultyDef` leaves out is as at level 10:

```rust
struct HellForge;

#[register]
impl DifficultyDef for HellForge {
    const TITLE: &'static str = "Hell Forge";
    const ENCOUNTER_POINTS: Option<f32> = Some(1500.0); // level 10 has 600
    const MISSION_TIME: Option<Duration> = Some(Duration::from_mins(72));
    mission_rules! { TwoInOne, NoBlitz, Radar }
}
```

`examples/hell-forge` is the whole of it.

## Acting in the game

On the game's thread, a mod can have the game do things:

```rust
#[on(stat)]
fn killed(hf: &Mod<Game>, kills: &StatGrowth<Kills>) -> Result {
    hf.helldiver().heal(5.0 * kills.added as f32)?;
    Ok(())
}
```

`hf.helldiver()` is the player's. It can also be pushed and use its Supply Pack, and `.limb(Limb::LeftLeg).heal()` mends a
leg. Everything else is an entity: `hf.entity(damage.target).apply_status(status::FIRE, 100.0)` sets it on fire.
`hf.set_passives(...)` gives the armor other passives. `examples/vampire` is a whole mod. The docs of
`hellforge::helldiver` and `hellforge::entity` have the rest.

The host of a mission can put things into it: `hf.spawn_explosion(...)`, `hf.spawn_projectile(...)` and
`hf.call_pelican(...)`, or stop its timer. `examples/hole-breaker` sets off an explosion in every bug hole that closes, and
waits for the game to load it. The docs of `hellforge::world` have the rest.

With 0.6.0 a mod finds the enemies and friends near a point, the nearest first, and plays effects there:

```rust
for enemy in hf.find_entities(EntityQuery::enemies(beacon.position, 15.0), 32)? {
    hf.play_effect(Effect::on(data::SPARKS, enemy.entity))?;
}
```

`#[on(animation)]` tells of the animation events that the game sends to its entities.

Rules change the shots of the player's own weapons, from any thread and for as long as the mod wants:

```rust
let rule = ShotRule { damage: 1.5, weapons: &[entity::AR23_LIBERATOR], ..ShotRule::UNCHANGED };
let rule = hf.modify_shots(projectile::AR23_LIBERATOR, rule)?;
hf.home_shots(projectile::AR23_LIBERATOR, Homing { range: 60.0, ..Homing::ENEMIES })?;
hf.stop_shots(rule)?;
```

`examples/killing-spree` uses both, and the docs of `hellforge::shots` have the rest.

What an attachment changes on its weapon is a stat, whose numbers are in HellForge's `mappings/attachments.json`. The field
that it changes says what type it has:

```rust
const MAGAZINE: Attachment = Attachment::new(ResourceId::new(0x16AB_263B_C03B_4F96), 153);
const CAPACITY: Stat<u32> = MAGAZINE.stat(WeaponMagazine::CAPACITY, 170592);

hf.set_stat(CAPACITY, 80)?;
```

`hf.load_package(...)` loads a package of the game's resources, for a mod that uses what another weapon has.

## Screens

A mod's screen is XAML, which the game draws with its own styles and controls. `xaml!` makes a constant of each element that
has a name:

```rust
mod shop {
    hellforge::xaml!("ui/shop.xaml");
}

let screen = hf.open_menu(shop::XAML)?;
screen.on_click(hf, shop::BUY, move |hf| {
    let _ = screen.set_property(hf, shop::BODY, property::TEXT, "Bought one.");
})?;
```

`hf.open_overlay(...)` opens one over the game, such as for a counter. `examples/after-action` has both. The docs of
`hellforge::ui` have the rest.

## Other mods

`hf.mods()` lists the mods of the session, and `hf.added_content()` what they added to the game, as typed ids. A name from a
file that the player writes becomes an id with `find`, and the type says what to look for:

```rust
let pelican: Option<ResourceId> = hf.find("Pelican Transport")?;
```

`#[on(mods_changed)]` tells of a mod that came or went while the game runs. `examples/session-report` writes all of it to its
log. The docs of `Mod`, under "The session", have the rest.

### Mods that build on another

A mod can use the projectiles, damage types, entities and so on that another one adds. HellForge numbers those as mods add them, so
their names are in a library crate that both use, with the types of their ids:

```rust
pub const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
pub const SLUG: Provided<ProjectileId> = CORE.provides("slug");
```

The definition in the core mod has `NAME: Option<&'static str> = Some(SLUG.name())`, and the other mods have `provided` where they
would have `own`:

```rust
impl SentryDef for SlugSentry {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(provided(SLUG));
}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    hf.needs(CORE)?; // without it, this mod does not load, and its row on the Mods page says to switch on Arsenal: Core
    Ok(())
}
```

The core mod also goes into the other's `Cargo.toml`, so that HellForge 0.6.0 tells the player before the game starts. 0.5.0 does not
read that:

```toml
[package.metadata.hellforge]
author = "yourname"
requires = { "yourname.arsenal-core" = { min-version = "1.2.0" } }
```

HellForge sets mods up in the order of their ids, so the core mod's id must come before those of the others. `needs` fails when it does
not.

Paints, skins and attachments can be `Provided` too, and mods share a spawn group with `Group::of(CORE, "brutes")`. A stratagem heading,
an ability or a countdown has its definition in the library, and each mod adds it with `own`. `examples/arsenal-sentry` uses what
`examples/arsenal-core` adds. The docs of `hellforge::provided` have the rest.

## Co-op

The copies of a mod in a co-op lobby send each other values of the mod's own types, which derive `serde`'s traits:

```rust
#[derive(Serialize, Deserialize)]
struct Crowned {
    champion: NetworkId,
}

impl Message for Crowned {}

#[on(message)]
fn crowned(hf: &Mod<Game>, crowned: &Crowned, from: PeerId) {
    tracing::info!("{from} crowned {}", crowned.champion);
}
```

`hf.send(To::Everyone, &Crowned { champion })` sends one. What a player who joins later must know too goes in a row of the
table that the host keeps for everyone: `hf.set_row(champion, &Lives(3))`, and `#[on(row)]` for its changes.
`examples/team-score` uses both. The docs of `hellforge::coop` have the rest.

## The game's memory

Some things HellForge has no call for, and this crate reads them from the game's memory:

```rust
for player in hf.players()? {
    let Some(helldiver) = player.helldiver.map(|id| hf.entity(id)) else { continue };
    let (health, position) = (helldiver.health()?, helldiver.position()?);
    let backpack = helldiver.backpack()?;
}
```

`hf.memory()` reads the rest: `memory.global(c"HealthManager")` is where the game has an object, `memory.read(address)` what is
there, and `game_fn!(hf, HfFn_UnitFromHandle)` one of the game's functions. An address where nothing is gives an error and not a
crash. This is all for one build of the game, so on another it is an error until the mod is built again with a newer version of this
crate. `examples/squad-report` uses it. The docs of `hellforge::memory` have the rest.

## The SDK version

Each HellForge has a version of its mod SDK, and a later one has all of the earlier. `hellforge` has a feature for each, and each
turns on the one before it:

| Feature | What a mod can use |
|---|---|
| `sdk-15` | what HellForge 0.3.0 has |
| `sdk-16` | what HellForge 0.4.0 has |
| `sdk-20` | what the released HellForge 0.5.0 has. This is the default |
| `sdk-23` | what the nightly builds of 0.6.0 have now |
| `nightly` | the latest that this crate knows, now `sdk-23`. HellForge can still change it |

There is one for every version from `sdk-1` to `sdk-23`. The docs of a function say which it needs. Without that feature
the compiler calls the function private, and content such as an `EnemyDef` "gated behind the `sdk-17` feature":

```toml
# For HellForge 0.6.0.
hellforge = { git = "https://github.com/retrokiller543/hellforge-rs", features = ["sdk-23"] }
# For HellForge 0.4.0 and later. The default is off, because it has sdk-20.
hellforge = { git = "https://github.com/retrokiller543/hellforge-rs", default-features = false, features = ["sdk-16", "tracing"] }
```

`cargo hellforge` writes that version into the mod's manifest. An older HellForge then does not load the mod, and tells the player
why.

A mod can also use what is new and go on without it where HellForge is older. It says so with a lower `sdk`:

```toml
[package.metadata.hellforge]
sdk = 20
```

There, what HellForge does not have is an `Error::Unsupported`:

```rust
let near = match hf.find_entities(EntityQuery::enemies(at, 30.0), 64) {
    Err(Error::Unsupported { .. }) => Vec::new(), // the released HellForge
    found => found?,
};
```

What such a mod registers must not need it either: `#[register(optional)]` lets a mod load without a booster, and `init` can call
`hf.on_animation(...)` and go on after the error, which `#[on(animation)]` cannot.

A library for mods turns the default off and names what it needs itself, or every mod that uses it gets `sdk-20`.

## What is not covered

Hooks, the game's own network messages and drawing over the game have no safe API yet, and writing its memory is `unsafe`. A
mod can call all that a C mod can, in `unsafe` code: `hellforge::api_fn!(hf, hook_ex)` is a function of HellForge's table,
`hf.raw()` is the mod that it takes, and `hellforge::sys` has the types. The docs of `Mod`, under "The raw SDK", say what to
look out for.

## What is where

| Path | What |
|---|---|
| `crates/hellforge` | the safe API |
| `crates/hellforge-macros` | its macros, `#[mod_entry]`, `#[on(...)]`, `#[register]`, `define!`, `resources!` and `xaml!` |
| `crates/hellforge-sys` | the raw bindings, generated by bindgen from the SDK headers in its `vendor/hellforge` |
| `crates/hellforge-manifest` | reads `[package.metadata.hellforge]`, for the macros and the command |
| `crates/cargo-hellforge` | the command, `cargo hellforge` |
| `examples/hello-world` | the smallest mod |
| `examples/event-log` | writes the game's events to its log |
| `examples/game-data` | changes a weapon's magazine and rate of fire |
| `examples/talon-liberator` | adds a weapon with its own projectile and damage type |
| `examples/heavy-sentry` | adds a sentry with its own projectile, and the stratagem that calls it in |
| `examples/pelican-support` | adds a Pelican that circles the beacon with its own turret, and the stratagem that calls it in |
| `examples/shredder-silo` | adds a silo with a bigger blast and a countdown, and the stratagem that calls it in |
| `examples/stratagem-compendium` | HellForge's own Stratagem Compendium in Rust: eleven stratagems under a heading, with icons |
| `examples/team-score` | counts the kills of the whole team in co-op |
| `examples/alpha-scavenger` | adds a tougher Scavenger to the enemies, with squads of its own |
| `examples/vampire` | heals the Helldiver with every kill, and gives its helmet a passive |
| `examples/hole-breaker` | sets off an explosion in every bug hole that closes |
| `examples/killing-spree` | has the Liberator's rounds home in on enemies, and get stronger with every kill |
| `examples/after-action` | counts kills on the screen, and shows them in a menu after the mission |
| `examples/squad-report` | writes every player's health, position and backpack to its log |
| `examples/tiger-stripe` | adds a paint for weapons, and a skin for the Pelican |
| `examples/hell-forge` | adds a difficulty level after Super Helldive |
| `examples/scorched-beacons` | adds a booster: stratagem beacons set the enemies near them on fire (0.6.0) |
| `examples/heavy-loads` | adds a rifle with two kinds of ammunition, and a tab in the armory to choose one (0.6.0) |
| `examples/stratagem-headings` | lists the game's Eagles and orbital strikes under headings of their own (0.6.0) |
| `examples/arsenal-core` | adds a projectile for other mods, under a name from the library `examples/arsenal` |
| `examples/arsenal-sentry` | adds a sentry that fires it |
| `examples/session-report` | lists the mods of the session and what they added |
| `examples/passive-report` | writes the armor, helmet and passives of every player to its log, in co-op too |
| `tests/library` | a library crate with a listener, for the tests |
| `tests/loader` | loads a mod through HellForge's real mod loader and plays it a short mission, without the game |

`tracing`'s macros write to the mod's log, with their spans and fields, and so do the `log` crate's. For a smaller DLL with
only `log`, use `default-features = false, features = ["log", "sdk-20"]`.

## Make a mod

```sh
cargo install --git https://github.com/retrokiller543/hellforge-rs cargo-hellforge
cargo hellforge new my-mod --author yourname
cd my-mod
cargo hellforge install
```

| Command | What it does |
|---|---|
| `cargo hellforge new <package> --author <yourname>` | makes a mod that builds, in a new folder |
| `cargo hellforge build` | builds `target/hellforge/<package>`, a folder that HellForge loads |
| `cargo hellforge install` | builds it and puts it in HellForge's `mods` folder, in place of the last build |
| `cargo hellforge package` | builds it and makes `target/hellforge/<package>-<version>.zip`, to share |
| `cargo hellforge completions <shell>` | prints the completions for a shell |

`build`, `install` and `package` take `--features`, which turns on Cargo features of the mod's. A mod with a feature that turns on
`hellforge/sdk-23` can so have a build for the nightlies beside the one for the released HellForge.

In a workspace, `--package` picks the mod. `install` finds HellForge in `Documents\HellForge`. For another folder, use `--to` or set
`HELLFORGE_DIR`. It deletes the last build's folder, with whatever the mod wrote into it.

To have the shell complete all that:

| Shell | What to do |
|---|---|
| PowerShell | add `cargo hellforge completions powershell \| Out-String \| Invoke-Expression` to the file that `$PROFILE` names |
| Bash | run `cargo hellforge completions bash > ~/.local/share/bash-completion/completions/cargo-hellforge` |
| Zsh | run `cargo hellforge completions zsh > ~/.zfunc/_cargo-hellforge`, with `~/.zfunc` in `fpath` |
| Fish | run `cargo hellforge completions fish > ~/.config/fish/conf.d/cargo-hellforge.fish` |

Bash and Zsh need Cargo's own completions too (`rustup completions bash cargo`), and Bash needs bash-completion 2.12 or later.
PowerShell has one completer for each command, so this one takes the place of another for `cargo`.
Fish also offers the options of Cargo's own command of the same name.

HellForge's manifest is made of the mod's `Cargo.toml`: the version and description are the package's, and the rest is in a table
of its own.

```toml
[package.metadata.hellforge]
author = "yourname"
name = "My Mod"
```

Only `author` is needed: the mod's id is that and the package's name, `yourname.my-mod`. The other settings are HellForge's own:

| Setting | What it is | Without it |
|---|---|---|
| `id` | the whole id, in place of `author`, for a mod whose package has another name | made of `author` |
| `name` | the name that players see | the package's, as a title |
| `gameplay` | whether friends need the mod too | `true` |
| `sdk` | the oldest SDK version that the mod works with | that of its [`sdk-` feature](#the-sdk-version), 20 by default |
| `requires` | the mods that this one needs, each with a `version`, or a `min-version` and `max-version`, or `{}` for any (0.6.0) | none |
| `load-after`, `load-before` | the ids of mods whose changes this one's win over, or give way to (0.6.0) | the player's order |
| `icon` | the mod's own picture | none |
| `icons` | a folder of PNGs, 256 x 256, that become icons in the game | none |
| `url` | the `https://` page where players get the mod | none |
| `coop`, `coop-level` | who needs the mod, and which versions play together | HellForge decides |
| `live` | whether the mod can come and go while the game runs | `false` |
| `game` | the only build of the game that the mod is for | any |
| `premium`, `native` | as in HellForge's manifest | none |

With `icons = "images"`, the file `images/eat_gas.png` is `icons::EAT_GAS` from `resources!()`, without a line in
`hellforge-data.json`. What that file names is copied with the mod, and so are its other `hellforge-*.json` files and `data` folder.

## Try an example

```sh
cargo hellforge install --package hello-world
```

In this repository, that needs nothing installed. Then start a session. The session's log folder (**Open session logs** on
the CONSOLE page) then has `mod-retrokiller543.hello-world.log`:

```text
 INFO hello_world: Hello from Rust!
```

On Windows this uses the MSVC toolchain. Elsewhere it needs MinGW, Clang, LLD and `rustup target add x86_64-pc-windows-gnu`.
A new mod has the settings for both in its `.cargo/config.toml`: with Rust 1.101 or later, MinGW's own linker makes a DLL
that crashes, unless it is from Binutils 2.44 or later.

`examples/stratagem-compendium` is the largest one: a port of one of HellForge's own mods.

HellForge compiles only C and C++, so a Rust mod ships its DLL and has `"prebuilt": true` in its manifest. The DLL is
not signed, and Windows 11's Smart App Control can block it.

## Work on the bindings

`bindings.rs`, `hellforge`'s typed fields (`fields/generated.rs`), its ids of the game's content (`vanilla.rs`) and the settings
that `define!` knows (`hellforge-macros/src/settings.rs`) are generated and committed, so using the crates does not need
libclang. Generating does.

```sh
cargo xtask generate            # after changing how they are generated, or a setting of the content traits
cargo xtask update <revision>   # vendor the headers of another HellForge commit, and generate
cargo test                      # any 64-bit host
scripts/loader-test.sh          # Linux: hello-world through HellForge's real loader, under Wine; or name another example
scripts/ab-test.sh              # the same for stratagem-compendium and its original in C, to compare what they add
```

The vendored headers are under MIT No Attribution (`crates/hellforge-sys/vendor/hellforge/LICENSE-SDK`).
