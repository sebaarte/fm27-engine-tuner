use super::PosCategory;

// FM27 individual training focuses, using the attribute IDs in core::attrs.
// Penalties, corners and long throws are deliberately absent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Quickness,
    AgilityBalance,
    Resistance,
    Endurance,
    FreeKicks,
    ChanceConversion,
    ChanceCreation,
    BallRetention,
    BallProgression,
    Pressing,
    Containment,
    DefensivePositioning,
    AttackingMovement,
    FinalThird,
    Shooting,
    Passing,
    Crossing,
    BallControl,
    Tackling,
    Marking,
    Aerial,
    ShotStopping,
    Handling,
    Sweeping,
    Distribution,
}

use Focus::*;

impl Focus {
    pub(super) fn attributes(self) -> &'static [usize] {
        match self {
            Quickness => &[49, 53],
            AgilityBalance => &[61, 57],
            Resistance => &[54, 51],
            Endurance => &[44, 52],
            FreeKicks => &[38, 50],
            ChanceConversion => &[17, 18, 19, 38, 32, 67, 21],
            ChanceCreation => &[15, 22, 38, 33, 41, 25],
            BallRetention => &[37, 67, 68, 33, 43],
            BallProgression => &[16, 22, 32, 33, 43, 25],
            Pressing => &[24, 60, 32, 33, 44],
            Containment => &[20, 32, 68, 35, 43],
            DefensivePositioning => &[68, 33, 35],
            AttackingMovement => &[32, 33, 21],
            FinalThird => &[67, 33, 25],
            Shooting => &[17, 19, 38],
            Passing => &[22, 38],
            Crossing => &[15, 38],
            BallControl => &[16, 37, 38],
            Tackling => &[24, 60],
            Marking => &[20, 68],
            Aerial => &[18, 58],
            ShotStopping => &[36, 32, 35, 61],
            Handling => &[27, 26, 68, 57],
            Sweeping => &[28, 29, 34, 47],
            Distribution => &[37, 30, 22, 31, 67, 25],
        }
    }
}

// Only these combinations describe a coherent training objective. Different
// final bundles on one player need not share the same objective.
pub(super) const BUNDLES: &[&[Focus]] = &[
    &[ChanceConversion],
    &[ChanceCreation],
    &[BallRetention],
    &[BallProgression],
    &[Pressing],
    &[Containment],
    &[ShotStopping],
    &[Handling],
    &[Sweeping],
    &[Distribution],
    &[Quickness, AgilityBalance],
    &[Quickness, Endurance],
    &[Resistance, Endurance],
    &[Resistance, AgilityBalance],
    &[Quickness, Resistance],
    &[Quickness, Resistance, Endurance],
    &[Quickness, Resistance, AgilityBalance],
    &[Resistance, Aerial],
    &[Resistance, Aerial, Endurance],
    &[Aerial, Marking],
    &[Aerial, Tackling],
    &[Aerial, Tackling, Marking],
    &[Aerial, DefensivePositioning],
    &[Marking, DefensivePositioning],
    &[Tackling, Marking],
    &[Tackling, DefensivePositioning],
    &[Tackling, Marking, DefensivePositioning],
    &[Tackling, Endurance],
    &[Tackling, Resistance],
    &[Marking, Resistance],
    &[Pressing, Endurance],
    &[Pressing, Quickness],
    &[BallControl, Passing],
    &[BallControl, Crossing],
    &[BallControl, AgilityBalance],
    &[BallControl, Quickness],
    &[BallControl, BallRetention],
    &[BallControl, FinalThird],
    &[BallRetention, Passing],
    &[BallRetention, AgilityBalance],
    &[BallProgression, Quickness],
    &[Passing, FinalThird],
    &[Crossing, Passing, FreeKicks],
    &[ChanceCreation, FreeKicks],
    &[Crossing, Quickness],
    &[AttackingMovement, FinalThird],
    &[AttackingMovement, Quickness],
    &[AttackingMovement, Endurance],
    &[AttackingMovement, Aerial],
    &[Shooting, FreeKicks],
    &[Shooting, AttackingMovement],
    &[Shooting, FinalThird],
    &[Shooting, Aerial],
    &[Sweeping, Quickness],
    &[Handling, Resistance],
    &[ShotStopping, AgilityBalance],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Affinity {
    Unrelated,
    Alternative,
    Typical,
}

pub(super) fn affinity(pos: PosCategory, focus: Focus) -> Affinity {
    use Affinity::*;
    use PosCategory::*;
    let (typical, unrelated): (&[Focus], &[Focus]) = match pos.native() {
        Gk => {
            return match focus {
                ShotStopping | Handling | AgilityBalance => Typical,
                Distribution | Sweeping | Quickness | Resistance | Endurance => Alternative,
                _ => Unrelated,
            };
        }
        FullBack => (
            &[
                Quickness,
                Endurance,
                Marking,
                Tackling,
                DefensivePositioning,
                Containment,
            ],
            &[ChanceConversion, Shooting],
        ),
        WingBack => (
            &[Quickness, Endurance, Crossing, BallProgression, Pressing],
            &[ChanceConversion],
        ),
        CentreBack => (
            &[
                Resistance,
                Aerial,
                Tackling,
                Marking,
                Containment,
                DefensivePositioning,
            ],
            &[
                Shooting,
                ChanceConversion,
                ChanceCreation,
                Crossing,
                AttackingMovement,
                FinalThird,
                FreeKicks,
            ],
        ),
        DefMid => (
            &[
                Tackling,
                Pressing,
                Containment,
                DefensivePositioning,
                Endurance,
                Resistance,
            ],
            &[ChanceConversion, Crossing],
        ),
        CentralMid => (
            &[
                Passing,
                BallProgression,
                Endurance,
                Pressing,
                ChanceCreation,
            ],
            &[],
        ),
        WideMid => (
            &[Crossing, Quickness, Endurance, BallControl, BallProgression],
            &[],
        ),
        AttMid => (
            &[
                ChanceCreation,
                BallControl,
                FinalThird,
                AttackingMovement,
                Passing,
            ],
            &[Containment],
        ),
        Wing => (
            &[
                BallControl,
                Quickness,
                AgilityBalance,
                Crossing,
                BallProgression,
            ],
            &[Containment, DefensivePositioning],
        ),
        Striker => (
            &[
                ChanceConversion,
                Shooting,
                AttackingMovement,
                Quickness,
                Aerial,
            ],
            &[Containment, Marking, DefensivePositioning],
        ),
        _ => unreachable!("sided positions are folded above"),
    };
    if matches!(focus, ShotStopping | Handling | Sweeping | Distribution)
        || unrelated.contains(&focus)
    {
        Unrelated
    } else if typical.contains(&focus) {
        Typical
    } else {
        Alternative
    }
}
