/// Every reason with its text, which is a literal because the build shows it for a constant that is wrong.
macro_rules! reasons {
    ($($reason:ident = $text:tt;)*) => {
        /// What is wrong with new content, a rule for shots, a screen or another call, that is [`Invalid`](crate::Error::Invalid).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
        #[non_exhaustive]
        pub enum InvalidReason {
            $(
                #[doc = $text]
                #[error($text)]
                $reason,
            )*
        }

        impl InvalidReason {
            /// What is wrong, in words.
            pub const fn text(self) -> &'static str {
                match self {
                    $(Self::$reason => $text,)*
                }
            }
        }
    };
}

reasons! {
    NameEmpty = "the name is empty";
    NameTooLong = "the name is too long for HellForge";
    NameHasNul = "the name has a NUL in it";
    TextWithoutName = "HellForge takes a designation or description only with a name";
    TitleEmpty = "the title is empty";
    TitleTooLong = "the title is too long for HellForge";
    UsesItself = "it uses itself";
    Size = "a size is above 0: leave it out to keep the base's";
    DamageWithoutBase = "a damage type needs a base or its standard damage";
    ScaleWithoutBase = "the scale multiplies a base's damage, and there is no base";
    Scale = "the scale is above 0 and at most 1000";
    StatusGap = "the game stops at the first empty status effect: fill them from the first";
    TwoModels = "a model is the mod's own or another entity's, not both";
    MountSlot = "an entity has the mount slots 0 to 4";
    PartCount = "an entity has 1 to 128 parts";
    PartTwice = "two parts are the same component";
    NoBaseOrParts = "an entity without a base needs parts";
    ProjectileTwice = "the projectile is set twice: by itself and in the fields";
    FireRateTwice = "the fire rate is set twice: by itself and in the gun's fields";
    ProjectileOfOtherKind = "only a weapon of `kind::Gun` or `kind::Any` can have a projectile";
    BeamOfOtherKind = "only a weapon of `kind::Beam` or `kind::Any` can have a beam";
    ArcOfOtherKind = "only a weapon of `kind::Arc` or `kind::Any` can have an arc";
    SprayOfOtherKind = "only a weapon of `kind::Spray` or `kind::Any` can have a spray's damage";
    MagazineTwice = "the magazine's rounds are set twice: by themselves and in its fields";
    RecoilTwice = "the recoil is set twice: by itself and in the handling's fields";
    SprayDamageTwice = "the spray's damage is set twice: by itself and in the spray's fields";
    CountTwice = "how many there are is set twice: by itself and in the throwing's fields";
    SpreadTwice = "the spread is set twice: by itself and in the handling's fields";
    HealthTwice = "the health is set twice: by itself and in the health's fields";
    TurretMagazine = "a turret's magazine has 1 to 2047 rounds";
    TurretReserve = "a turret has at most 100000 rounds in reserve";
    TurretAimHeight = "a turret aims above 0 and at most 5 metres over the feet";
    TurretBurst = "a burst is above 0 and at most 60 seconds";
    PelicanOrbit = "an orbit's radius and height are above 0 and at most 200 metres";
    PelicanHold = "a Pelican holds for more than 0 and at most 600 seconds";
    PelicanWithoutHold = "a Pelican only orbits or turns to a target while it holds: set how long";
    PelicanTurretTwice = "the Pelican's turret is set twice: by itself and in mount slot 0";
    Hold = "it holds for at most 600 seconds";
    NotAnAbility = "only one of the game's abilities can be held: 1 to 2867";
    ExplosionTwice = "an explosion is set twice: by itself and in the explosive's fields";
    SiloSlotTwice = "the silo's missile or remote is set twice: by itself and in the rack's fields";
    CodeLength = "a code has 1 to 9 directions";
    Cooldown = "a cooldown is above 0 and at most 3600 seconds: leave it out to keep the base's";
    EditorEntityCount = "the editor's page takes at most 8 entities";
    PayloadOfOtherKind = "the stratagem's kind has the payload: only one of `kind::Any` sets it";
    EnemyLikeAndGroup = "an enemy spawns like another or has a group, not both";
    EnemyWithoutPlace = "an enemy needs another that it spawns like, or a group";
    EnemyLikeWithGroupSettings = "an enemy that spawns like another has only its factions, levels, weight and packages to set";
    EnemyGroupSettings = "an enemy with a group needs its factions and its cost";
    EnemyWeight = "an enemy's weight is above 0 and at most 1000";
    EnemyLevelWeight = "an enemy's weight at a level is 0 to 1000";
    EnemyWithoutWeight = "an enemy needs a weight above 0 at some level";
    EnemyCost = "an enemy costs 0 to 100000 points";
    EnemyBudget = "an enemy's budget is above 0 and at most 1000";
    EnemyAliveCap = "of an enemy, 1 to 100000 can be alive";
    EnemyTagCount = "an enemy has at most 4 tags of each sort";
    EnemyPackageCount = "an enemy has at most 2 packages";
    EnemyNoPackage = "`Package::None` is none that an enemy can need";
    SquadSize = "a squad has at most 32 enemies, unless it is an outpost's";
    SquadWeight = "a squad's weight is above 0 and at most 1000";
    SquadCost = "a squad's cost is above 0 and at most 100";
    SquadTagCount = "a squad has at most 8 tags";
    SwapOfSame = "a swap needs two different entities";
    SwapPriority = "a swap's priority is at most 1000";
    SwapBudget = "a swap's budget is above 0 and at most 1000";
    SwapCost = "a swap's cost is above 0 and at most 100";
    NotAPaint = "a paint copies one of the game's paints, and not the default";
    SwapCount = "a look swaps at most 16 textures";
    SwatchCount = "a swatch has 1 to 8 colours";
    DifficultyPoints = "a difficulty's points are above 0 and at most 100000: leave them out to keep level 10's";
    DifficultyCooldown = "a difficulty's cooldown is above 0 and at most a minute: leave it out to keep level 10's";
    DifficultyPatrols = "a difficulty has patrols times more than 0 and at most 4";
    DifficultyOutposts = "a difficulty has outposts times more than 0 and at most 8";
    DifficultyMap = "a difficulty's map is above 0 and at most twice that of level 10";
    DifficultyObjectives = "a difficulty has at most 8 major objectives, and 18 with the optional ones";
    DifficultyTime = "a difficulty's missions last 1 to 75 minutes";
    ShotDamage = "a shot's damage is multiplied by 0.01 to 100";
    ShotArmorPenetration = "a shot's armor penetration is multiplied by 0.1 to 10";
    ShotSpeed = "a shot's speed is multiplied by 0.1 to 10";
    ShotGravity = "a shot's gravity is multiplied by 0 to 20";
    ShotDrag = "a shot's drag is multiplied by 0 to 20";
    ShotWeaponCount = "a rule for shots lists at most 8 weapons";
    HomingTurnRate = "a homing shot turns by 1 to 1440 degrees a second";
    HomingCone = "a homing shot looks for targets within 1 to 180 degrees";
    HomingRange = "a homing shot looks for targets within 1 to 500 metres";
    HomingArmDistance = "a homing shot steers after 0 to 100 metres";
    HomingAimHeight = "a homing shot aims -5 to 10 metres over the feet";
    NotABooster = "a booster copies one of the game's boosters: 1 to 20";
    AttachmentValues = "an attachment sets at most 16 values";
    PlacedOwnStratagem = "a stratagem of the mod's own says its heading itself";
    FindRadius = "entities are found within a radius above 0";
    TextKey = "a text has a key and at least one character";
    ScreenXaml = "XAML starts with `<`: another text is an `Xaml::File`";
}
