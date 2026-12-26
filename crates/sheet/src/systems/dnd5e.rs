//! Dungeons & Dragons, 5th edition: level 1 characters under the 2014 rules.

use std::fmt::Write as _;

use crate::{
    Adjust, Choice, Edit, Form, Score, Sheet, SheetError, Skill, Standing, Story, System, View,
};

/// Every character here is level 1.
const PROFICIENCY: i32 = 2;

/// The standard array. It costs exactly the 27 points that point buy allows.
const STANDARD_ARRAY: [i32; 6] = [15, 14, 13, 12, 10, 8];
const POINTS: i32 = 27;
const LOWEST: i32 = 8;
const HIGHEST: i32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ability {
    Strength,
    Dexterity,
    Constitution,
    Intelligence,
    Wisdom,
    Charisma,
}

use Ability::{Charisma, Constitution, Dexterity, Intelligence, Strength, Wisdom};

/// Each ability with its ink variable, its form field and the tick box for its saving throw.
const ABILITIES: [(Ability, &str, &str, u32); 6] = [
    (Strength, "strength", "STR", 11),
    (Dexterity, "dexterity", "DEX", 18),
    (Constitution, "constitution", "CON", 19),
    (Intelligence, "intelligence", "INT", 20),
    (Wisdom, "wisdom", "WIS", 21),
    (Charisma, "charisma", "CHA", 22),
];

/// Each skill in sheet order. The first one's tick box is number 23.
const SKILLS: [(&str, &str, Ability); 18] = [
    ("Acrobatics", "Acrobatics", Dexterity),
    ("Animal Handling", "Animal", Wisdom),
    ("Arcana", "Arcana", Intelligence),
    ("Athletics", "Athletics", Strength),
    ("Deception", "Deception", Charisma),
    ("History", "History", Intelligence),
    ("Insight", "Insight", Wisdom),
    ("Intimidation", "Intimidation", Charisma),
    ("Investigation", "Investigation", Intelligence),
    ("Medicine", "Medicine", Wisdom),
    ("Nature", "Nature", Intelligence),
    ("Perception", "Perception", Wisdom),
    ("Performance", "Performance", Charisma),
    ("Persuasion", "Persuasion", Charisma),
    ("Religion", "Religion", Intelligence),
    ("Sleight of Hand", "SleightofHand", Dexterity),
    ("Stealth", "Stealth", Dexterity),
    ("Survival", "Survival", Wisdom),
];
const FIRST_SKILL_BOX: u32 = 23;

struct Species {
    name: &'static str,
    /// Added to the bought scores, in the order of [`ABILITIES`].
    bonuses: [i32; 6],
    speed: u32,
    languages: &'static str,
    skills: &'static [&'static str],
    /// Extra hit points at level 1.
    toughness: i32,
    traits: &'static str,
}

const SPECIES: [Species; 4] = [
    Species {
        name: "Human",
        bonuses: [1; 6],
        speed: 30,
        languages: "Common, and one more of your choice",
        skills: &[],
        toughness: 0,
        traits: "",
    },
    Species {
        name: "High Elf",
        bonuses: [0, 2, 0, 1, 0, 0],
        speed: 30,
        languages: "Common, Elvish, and one more of your choice",
        skills: &["Perception"],
        toughness: 0,
        traits: "Darkvision (60 ft)\nFey Ancestry\nTrance\nElf cantrip: Prestidigitation",
    },
    Species {
        name: "Hill Dwarf",
        bonuses: [0, 0, 2, 0, 1, 0],
        speed: 25,
        languages: "Common, Dwarvish",
        skills: &[],
        toughness: 1,
        traits: "Darkvision (60 ft)\nDwarven Resilience\nStonecunning\nDwarven Toughness",
    },
    Species {
        name: "Lightfoot Halfling",
        bonuses: [0, 2, 0, 0, 0, 1],
        speed: 25,
        languages: "Common, Halfling",
        skills: &[],
        toughness: 0,
        traits: "Lucky\nBrave\nHalfling Nimbleness\nNaturally Stealthy",
    },
];

struct Background {
    name: &'static str,
    skills: [&'static str; 2],
    proficiencies: &'static str,
    feature: &'static str,
    equipment: &'static str,
    gold: i32,
}

const BACKGROUNDS: [Background; 4] = [
    Background {
        name: "Soldier",
        skills: ["Athletics", "Intimidation"],
        proficiencies: "One gaming set, land vehicles",
        feature: "Military Rank",
        equipment: "Insignia of rank, trophy, dice, common clothes",
        gold: 10,
    },
    Background {
        name: "Criminal",
        skills: ["Deception", "Stealth"],
        proficiencies: "One gaming set, thieves' tools",
        feature: "Criminal Contact",
        equipment: "Crowbar, dark hooded clothes",
        gold: 15,
    },
    Background {
        name: "Sage",
        skills: ["Arcana", "History"],
        proficiencies: "Two more languages of your choice",
        feature: "Researcher",
        equipment: "Ink, quill, small knife, unanswered letter, common clothes",
        gold: 10,
    },
    Background {
        name: "Acolyte",
        skills: ["Insight", "Religion"],
        proficiencies: "Two more languages of your choice",
        feature: "Shelter of the Faithful",
        equipment: "Holy symbol, prayer book, incense, vestments, common clothes",
        gold: 15,
    },
];

struct Weapon {
    name: &'static str,
    swing: Swing,
    dice: &'static str,
    kind: &'static str,
}

enum Swing {
    With(Ability),
    /// Uses Strength or Dexterity, whichever is better.
    Finesse,
}

/// One of the starting equipment choices a class offers.
struct Kit {
    /// Heavy armour slows anyone weaker than this, so weaker characters do not get it.
    strength: i32,
    armour: i32,
    /// The most Dexterity can add to the armour.
    dexterity_cap: i32,
    /// From a shield or fighting style.
    extra_armour: i32,
    weapons: &'static [Weapon],
    equipment: &'static str,
}

const LIGHT: i32 = i32::MAX;
const MEDIUM: i32 = 2;
const HEAVY: i32 = 0;

struct Spells {
    ability: Ability,
    /// The first-level slots of a level 1 caster.
    slots: i32,
    cantrips: &'static [&'static str],
    /// Always there, however many others are prepared.
    always: &'static [&'static str],
    first_level: &'static [&'static str],
    /// Whether `first_level` is a spellbook, listed in full, or the spells to prepare from.
    is_book: bool,
}

struct Class {
    name: &'static str,
    hit_die: i32,
    saves: [Ability; 2],
    /// Which abilities matter most. The best scores go to the first.
    priorities: [Ability; 6],
    /// How many skills the class grants.
    skill_count: usize,
    /// The skills it can choose from, best first.
    skills: &'static [&'static str],
    /// How many skills get doubled proficiency.
    expertise: usize,
    kits: &'static [Kit],
    proficiencies: &'static str,
    features: &'static str,
    spells: Option<Spells>,
}

const LONGSWORD: Weapon = Weapon {
    name: "Longsword",
    swing: Swing::With(Strength),
    dice: "1d8",
    kind: "slash",
};
const RAPIER: Weapon = Weapon {
    name: "Rapier",
    swing: Swing::Finesse,
    dice: "1d8",
    kind: "pierce",
};
const SHORTSWORD: Weapon = Weapon {
    name: "Shortsword",
    swing: Swing::Finesse,
    dice: "1d6",
    kind: "pierce",
};
const DAGGER: Weapon = Weapon {
    name: "Dagger",
    swing: Swing::Finesse,
    dice: "1d4",
    kind: "pierce",
};
const MACE: Weapon = Weapon {
    name: "Mace",
    swing: Swing::With(Strength),
    dice: "1d6",
    kind: "bludg.",
};
const QUARTERSTAFF: Weapon = Weapon {
    name: "Quarterstaff",
    swing: Swing::With(Strength),
    dice: "1d6",
    kind: "bludg.",
};
const LONGBOW: Weapon = Weapon {
    name: "Longbow",
    swing: Swing::With(Dexterity),
    dice: "1d8",
    kind: "pierce",
};
const SHORTBOW: Weapon = Weapon {
    name: "Shortbow",
    swing: Swing::With(Dexterity),
    dice: "1d6",
    kind: "pierce",
};
const CROSSBOW: Weapon = Weapon {
    name: "Lt. crossbow",
    swing: Swing::With(Dexterity),
    dice: "1d8",
    kind: "pierce",
};
const FIRE_BOLT: Weapon = Weapon {
    name: "Fire Bolt",
    swing: Swing::With(Intelligence),
    dice: "1d10",
    kind: "fire",
};

const CLASSES: [Class; 5] = [
    Class {
        name: "Fighter",
        hit_die: 10,
        saves: [Strength, Constitution],
        priorities: [
            Strength,
            Constitution,
            Dexterity,
            Wisdom,
            Charisma,
            Intelligence,
        ],
        skill_count: 2,
        skills: &[
            "Perception",
            "Survival",
            "Athletics",
            "Insight",
            "Acrobatics",
            "Intimidation",
            "Animal Handling",
            "History",
        ],
        expertise: 0,
        // The extra armour is a shield, plus 1 for the Defense style.
        kits: &[
            Kit {
                strength: 13,
                armour: 16,
                dexterity_cap: HEAVY,
                extra_armour: 3,
                weapons: &[LONGSWORD, CROSSBOW],
                equipment: "Chain mail, shield, longsword, light crossbow, 20 bolts, \
                            dungeoneer's pack",
            },
            Kit {
                strength: 0,
                armour: 11,
                dexterity_cap: LIGHT,
                extra_armour: 3,
                weapons: &[RAPIER, LONGBOW],
                equipment: "Leather armour, shield, rapier, longbow, 20 arrows, \
                            dungeoneer's pack",
            },
        ],
        proficiencies: "All armour, shields, simple and martial weapons",
        features: "Fighting Style: Defense (+1 AC, included)\nSecond Wind (1d10 + 1, bonus action)",
        spells: None,
    },
    Class {
        name: "Rogue",
        hit_die: 8,
        saves: [Dexterity, Intelligence],
        priorities: [
            Dexterity,
            Constitution,
            Intelligence,
            Charisma,
            Wisdom,
            Strength,
        ],
        skill_count: 4,
        skills: &[
            "Stealth",
            "Perception",
            "Sleight of Hand",
            "Investigation",
            "Acrobatics",
            "Insight",
            "Deception",
            "Persuasion",
            "Athletics",
            "Intimidation",
            "Performance",
        ],
        expertise: 2,
        kits: &[Kit {
            strength: 0,
            armour: 11,
            dexterity_cap: LIGHT,
            extra_armour: 0,
            weapons: &[SHORTSWORD, SHORTBOW, DAGGER],
            equipment: "Leather armour, shortsword, shortbow, 20 arrows, 2 daggers, \
                        thieves' tools, burglar's pack",
        }],
        proficiencies: "Light armour, simple weapons, hand crossbows, longswords, rapiers, \
                        shortswords, thieves' tools",
        features: "Sneak Attack (1d6)\nThieves' Cant",
        spells: None,
    },
    Class {
        name: "Wizard",
        hit_die: 6,
        saves: [Intelligence, Wisdom],
        priorities: [
            Intelligence,
            Constitution,
            Dexterity,
            Wisdom,
            Charisma,
            Strength,
        ],
        skill_count: 2,
        skills: &[
            "Arcana",
            "Investigation",
            "Insight",
            "History",
            "Medicine",
            "Religion",
        ],
        expertise: 0,
        kits: &[
            Kit {
                strength: 0,
                armour: 10,
                dexterity_cap: LIGHT,
                extra_armour: 0,
                weapons: &[QUARTERSTAFF, FIRE_BOLT],
                equipment: "Quarterstaff, component pouch, spellbook, scholar's pack",
            },
            Kit {
                strength: 0,
                armour: 10,
                dexterity_cap: LIGHT,
                extra_armour: 0,
                weapons: &[DAGGER, FIRE_BOLT],
                equipment: "Dagger, component pouch, spellbook, scholar's pack",
            },
        ],
        proficiencies: "Daggers, darts, slings, quarterstaffs, light crossbows",
        features: "Spellcasting (ritual casting, spellbook)\nArcane Recovery",
        spells: Some(Spells {
            ability: Intelligence,
            slots: 2,
            cantrips: &["Fire Bolt", "Light", "Mage Hand"],
            always: &[],
            first_level: &[
                "Detect Magic",
                "Find Familiar",
                "Mage Armor",
                "Magic Missile",
                "Shield",
                "Sleep",
            ],
            is_book: true,
        }),
    },
    Class {
        name: "Cleric",
        hit_die: 8,
        saves: [Wisdom, Charisma],
        priorities: [
            Wisdom,
            Constitution,
            Strength,
            Charisma,
            Dexterity,
            Intelligence,
        ],
        skill_count: 2,
        skills: &["Medicine", "Insight", "Persuasion", "Religion", "History"],
        expertise: 0,
        kits: &[
            Kit {
                strength: 13,
                armour: 16,
                dexterity_cap: HEAVY,
                extra_armour: 2,
                weapons: &[MACE, CROSSBOW],
                equipment: "Chain mail, shield, mace, light crossbow, 20 bolts, holy symbol, \
                            priest's pack",
            },
            Kit {
                strength: 0,
                armour: 14,
                dexterity_cap: MEDIUM,
                extra_armour: 2,
                weapons: &[MACE, CROSSBOW],
                equipment: "Scale mail, shield, mace, light crossbow, 20 bolts, holy symbol, \
                            priest's pack",
            },
        ],
        proficiencies: "All armour, shields, simple weapons",
        features: "Spellcasting (ritual casting)\nDivine Domain: Life\nDisciple of Life (healing \
                   spells restore 2 + spell level more)",
        spells: Some(Spells {
            ability: Wisdom,
            slots: 2,
            cantrips: &["Guidance", "Sacred Flame", "Thaumaturgy"],
            always: &["Bless (domain)", "Cure Wounds (domain)"],
            first_level: &[
                "Guiding Bolt",
                "Healing Word",
                "Shield of Faith",
                "Sanctuary",
                "Detect Magic",
            ],
            is_book: false,
        }),
    },
    Class {
        name: "Ranger",
        hit_die: 10,
        saves: [Strength, Dexterity],
        priorities: [
            Dexterity,
            Wisdom,
            Constitution,
            Strength,
            Intelligence,
            Charisma,
        ],
        skill_count: 3,
        skills: &[
            "Survival",
            "Stealth",
            "Perception",
            "Nature",
            "Animal Handling",
            "Insight",
            "Athletics",
            "Investigation",
        ],
        expertise: 0,
        kits: &[Kit {
            strength: 0,
            armour: 11,
            dexterity_cap: LIGHT,
            extra_armour: 0,
            weapons: &[LONGBOW, SHORTSWORD],
            equipment: "Leather armour, longbow, 20 arrows, 2 shortswords, explorer's pack",
        }],
        proficiencies: "Light and medium armour, shields, simple and martial weapons",
        features: "Favored Enemy: beasts\nNatural Explorer: forest",
        spells: None,
    },
];

/// Six numbers in the order of [`ABILITIES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scores([i32; 6]);

impl Scores {
    fn of(&self, ability: Ability) -> i32 {
        self.0.get(ability as usize).copied().unwrap_or(10)
    }

    fn change(&mut self, ability: Ability, by: i32) {
        if let Some(score) = self.0.get_mut(ability as usize) {
            *score += by;
        }
    }

    /// Hands out these same numbers again, with the best going to the first ability listed.
    fn dealt_by(self, priorities: [Ability; 6]) -> Self {
        let mut best_first = self.0;
        best_first.sort_unstable_by(|a, b| b.cmp(a));
        let mut dealt = Self([0; 6]);
        for (ability, score) in priorities.into_iter().zip(best_first) {
            dealt.change(ability, score);
        }
        dealt
    }
}

/// What a score costs in point buy.
const fn cost(score: i32) -> i32 {
    // The last two steps cost double.
    score - LOWEST + if score > 13 { score - 13 } else { 0 }
}

/// A level 1 character under the 2014 rules. It is legal when built, and stays so when edited.
pub struct Character {
    name: String,
    species: &'static Species,
    background: &'static Background,
    class: &'static Class,
    /// As bought, before species bonuses.
    bought: Scores,
    /// Skills chosen from the class list, oldest choice first.
    picks: Vec<&'static str>,
    personality: String,
    ideal: String,
    bond: String,
    flaw: String,
    backstory: String,
}

pub struct Dnd5e;

impl System for Dnd5e {
    fn id(&self) -> &'static str {
        "dnd5e"
    }

    fn blank_sheet(&self) -> &'static str {
        "5E_CharacterSheet_Fillable.pdf"
    }

    fn create(&self, story: Story<'_>) -> Result<Box<dyn Sheet>, SheetError> {
        Ok(Box::new(Character::from_story(story)?))
    }
}

impl Sheet for Character {
    fn name(&self) -> &str {
        &self.name
    }

    fn view(&self) -> View {
        let scores_heading = match self.points_left() {
            0 => "Scores: all 27 points spent. Raising one lowers the one you need least.".into(),
            left => format!("Scores: {left} of {POINTS} points left to spend."),
        };
        let skills_heading = match self.skills_left() {
            0 => "Skills: tap one to swap it in.".into(),
            left => format!("Skills: {left} more to choose."),
        };
        View {
            choices: vec![
                Choice {
                    label: "Species",
                    value: self.species.name,
                },
                Choice {
                    label: "Class",
                    value: self.class.name,
                },
                Choice {
                    label: "Background",
                    value: self.background.name,
                },
            ],
            scores_heading,
            scores: ABILITIES
                .iter()
                .map(|row| self.score_row(row.0, row.2))
                .collect(),
            skills_heading,
            skills: SKILLS
                .iter()
                .map(|&(name, _, ability)| self.skill_row(name, ability))
                .collect(),
            summary: self.summary(),
        }
    }

    fn edit(&mut self, edit: Edit) -> String {
        let ability = |at: usize| ABILITIES.get(at).map(|row| row.0);
        let done = match edit {
            Edit::NextChoice(0) => Some(self.next_species()),
            Edit::NextChoice(1) => Some(self.next_class()),
            Edit::NextChoice(2) => Some(self.next_background()),
            Edit::RaiseScore(at) => ability(at).map(|ability| self.raise(ability)),
            Edit::LowerScore(at) => ability(at).map(|ability| self.lower(ability)),
            Edit::ToggleSkill(at) => SKILLS.get(at).map(|skill| self.toggle_skill(skill.0)),
            Edit::NextChoice(_) | Edit::RaiseSkill(_) | Edit::LowerSkill(_) => None,
        };
        done.unwrap_or_default()
    }

    fn finish(&mut self) {
        self.settle_skills();
    }

    fn story_variables(&self) -> Vec<(&'static str, String)> {
        let mut variables = vec![
            ("species", self.species.name.to_owned()),
            ("class", self.class.name.to_owned()),
            ("background", self.background.name.to_owned()),
        ];
        let scores = ABILITIES
            .iter()
            .map(|(a, name, ..)| (*name, self.score(*a).to_string()));
        variables.extend(scores);
        variables
    }

    fn form(&self) -> Form {
        Form {
            ticks: self.ticks(),
            ..self.text_fields()
        }
    }
}

impl Character {
    /// Builds a character from a story's variables. `variable` looks one up by name.
    fn from_story(variable: Story<'_>) -> Result<Self, SheetError> {
        let need = |name| variable(name).ok_or(SheetError::Missing(name));
        let prose = |name| variable(name).unwrap_or_default();

        let class = pick("class", need("class")?, &CLASSES, |c| c.name)?;
        let name = need("hero_name")?.trim().to_owned();
        let backstory = backstory(
            &name,
            &prose("childhood"),
            &prose("charge"),
            &prose("escape"),
        );
        let mut character = Self {
            name,
            species: pick("species", need("species")?, &SPECIES, |s| s.name)?,
            background: pick("background", need("background")?, &BACKGROUNDS, |b| b.name)?,
            class,
            bought: Scores(STANDARD_ARRAY).dealt_by(class.priorities),
            picks: Vec::new(),
            personality: prose("personality"),
            ideal: prose("ideal"),
            bond: prose("bond"),
            flaw: prose("flaw"),
            backstory,
        };
        character.settle_skills();
        Ok(character)
    }

    fn next_species(&mut self) -> String {
        self.species = after(&SPECIES, |s| s.name == self.species.name, self.species);
        self.settle_skills();
        format!("{} bonuses applied.", self.species.name)
    }

    fn next_class(&mut self) -> String {
        self.class = after(&CLASSES, |c| c.name == self.class.name, self.class);
        self.bought = self.bought.dealt_by(self.class.priorities);
        self.settle_skills();
        let [first, ..] = self.class.priorities;
        format!(
            "Your best score moved to {first:?}, and your skills now suit a {}.",
            self.class.name
        )
    }

    fn next_background(&mut self) -> String {
        self.background = after(
            &BACKGROUNDS,
            |b| b.name == self.background.name,
            self.background,
        );
        self.settle_skills();
        format!(
            "This background teaches {}.",
            self.background.skills.join(" and ")
        )
    }

    fn lower(&mut self, ability: Ability) -> String {
        if self.bought.of(ability) <= LOWEST {
            return format!("{LOWEST} is the lowest a score can start.");
        }
        self.bought.change(ability, -1);
        format!("You have {} to spend.", points(self.points_left()))
    }

    /// Raises a score, paying for it from the abilities this class needs least.
    fn raise(&mut self, ability: Ability) -> String {
        let score = self.bought.of(ability);
        if score >= HIGHEST {
            return format!("{HIGHEST} is the most you can buy. Species bonuses come on top.");
        }
        let price = cost(score + 1) - cost(score);
        let mut paid_by: Vec<Ability> = Vec::new();
        while self.points_left() < price {
            let donor = self
                .class
                .priorities
                .into_iter()
                .rev()
                .find(|&other| other != ability && self.bought.of(other) > LOWEST);
            let Some(donor) = donor else {
                return "There is nothing left to trade.".to_owned();
            };
            self.bought.change(donor, -1);
            if !paid_by.contains(&donor) {
                paid_by.push(donor);
            }
        }
        self.bought.change(ability, 1);
        if paid_by.is_empty() {
            return format!("You have {} left.", points(self.points_left()));
        }
        let donors: Vec<_> = paid_by.iter().map(|donor| format!("{donor:?}")).collect();
        format!("Lowered {} to pay for it.", donors.join(" and "))
    }

    fn toggle_skill(&mut self, skill: &'static str) -> String {
        if self.is_granted(skill) {
            return format!("{skill} comes with your species or background.");
        }
        if !self.class.skills.contains(&skill) {
            return format!("{skill} is not on the {} list.", self.class.name);
        }
        if let Some(at) = self.picks.iter().position(|pick| *pick == skill) {
            self.picks.remove(at);
            return format!(
                "{} still to choose.",
                self.class.skill_count - self.picks.len()
            );
        }
        self.picks.push(skill);
        if self.picks.len() > self.class.skill_count {
            let dropped = self.picks.remove(0);
            return format!("Swapped {dropped} for {skill}.");
        }
        format!("Learned {skill}.")
    }

    /// Makes the skill picks fit the class again, and fills any gaps with its best options.
    fn settle_skills(&mut self) {
        let class = self.class;
        let mut picks = std::mem::take(&mut self.picks);
        picks.retain(|skill| class.skills.contains(skill) && !self.is_granted(skill));
        for skill in class.skills {
            if picks.len() < class.skill_count && !picks.contains(skill) && !self.is_granted(skill)
            {
                picks.push(skill);
            }
        }
        picks.truncate(class.skill_count);
        self.picks = picks;
    }

    fn points_left(&self) -> i32 {
        POINTS - self.bought.0.into_iter().map(cost).sum::<i32>()
    }

    const fn skills_left(&self) -> usize {
        self.class.skill_count.saturating_sub(self.picks.len())
    }

    fn score_row(&self, ability: Ability, label: &'static str) -> Score {
        let (bought, total) = (self.bought.of(ability), self.score(ability));
        let note = match total - bought {
            0 => String::new(),
            bonus => format!("{bought} {bonus:+} species"),
        };
        Score {
            label,
            value: total.to_string(),
            derived: signed(self.modifier(ability)),
            note,
        }
    }

    fn skill_row(&self, name: &'static str, ability: Ability) -> Skill {
        let standing = if self.is_granted(name) {
            Standing::Granted
        } else if self.picks.contains(&name) {
            Standing::Picked
        } else if self.class.skills.contains(&name) {
            Standing::Open
        } else {
            Standing::Closed
        };
        let value = signed(self.skill_bonus(name, ability));
        Skill {
            name,
            value,
            standing,
            adjust: Adjust::Toggle,
        }
    }

    /// The numbers that follow from everything else, ready to print.
    fn summary(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "AC {}   HP {}   Speed {} ft   Initiative {:+}",
            self.armour_class(),
            self.hit_points(),
            self.species.speed,
            self.modifier(Dexterity)
        )];
        lines.extend(
            self.attacks()
                .map(|(name, hit, damage)| format!("{name}: {hit:+} to hit, {damage}")),
        );
        if let Some(spells) = &self.class.spells {
            let modifier = self.modifier(spells.ability);
            lines.push(format!(
                "Spells: save DC {}, {} prepared",
                8 + PROFICIENCY + modifier,
                Self::prepared(modifier)
            ));
        }
        lines
    }

    fn score(&self, ability: Ability) -> i32 {
        self.bought.of(ability) + Scores(self.species.bonuses).of(ability)
    }

    fn modifier(&self, ability: Ability) -> i32 {
        (self.score(ability) - 10).div_euclid(2)
    }

    fn is_granted(&self, skill: &str) -> bool {
        self.background.skills.contains(&skill) || self.species.skills.contains(&skill)
    }

    fn is_trained(&self, skill: &str) -> bool {
        self.is_granted(skill) || self.picks.contains(&skill)
    }

    /// The trained skills this class would most want to double up on.
    fn expertise(&self) -> Vec<&'static str> {
        let trained = self
            .class
            .skills
            .iter()
            .filter(|skill| self.is_trained(skill));
        trained.take(self.class.expertise).copied().collect()
    }

    fn skill_bonus(&self, skill: &str, ability: Ability) -> i32 {
        let times =
            i32::from(self.is_trained(skill)) + i32::from(self.expertise().contains(&skill));
        PROFICIENCY * times + self.modifier(ability)
    }

    fn hit_points(&self) -> i32 {
        (self.class.hit_die + self.modifier(Constitution)).max(1) + self.species.toughness
    }

    fn swing(&self, weapon: &Weapon) -> i32 {
        match weapon.swing {
            Swing::With(ability) => self.modifier(ability),
            Swing::Finesse => self.modifier(Strength).max(self.modifier(Dexterity)),
        }
    }

    fn armour_of(&self, kit: &Kit) -> i32 {
        kit.armour + self.modifier(Dexterity).min(kit.dexterity_cap) + kit.extra_armour
    }

    /// The starting equipment that suits these scores: well armoured, and able to hit things.
    fn kit(&self) -> Option<&'static Kit> {
        let usable = self
            .class
            .kits
            .iter()
            .filter(|kit| self.score(Strength) >= kit.strength);
        // Reversed because ties should go to the first kit listed.
        usable.rev().max_by_key(|kit| {
            let hit = kit.weapons.first().map_or(0, |weapon| self.swing(weapon));
            self.armour_of(kit) + 2 * hit
        })
    }

    fn armour_class(&self) -> i32 {
        self.kit()
            .map_or_else(|| 10 + self.modifier(Dexterity), |kit| self.armour_of(kit))
    }

    /// Name, bonus to hit, and damage of each attack.
    fn attacks(&self) -> impl Iterator<Item = (&'static str, i32, String)> {
        let weapons = self.kit().map_or(&[][..], |kit| kit.weapons);
        weapons.iter().map(|weapon| {
            let modifier = self.swing(weapon);
            // Spells do not add the caster's modifier to damage. Weapons do.
            let is_spell = self
                .class
                .spells
                .as_ref()
                .is_some_and(|s| s.cantrips.contains(&weapon.name));
            let extra = if is_spell || modifier == 0 {
                String::new()
            } else {
                signed(modifier)
            };
            let damage = format!("{}{extra} {}", weapon.dice, weapon.kind);
            (weapon.name, modifier + PROFICIENCY, damage)
        })
    }

    /// How many first-level spells a level 1 caster can prepare.
    const fn prepared(modifier: i32) -> i32 {
        if modifier > 0 { modifier + 1 } else { 1 }
    }

    fn features(&self) -> String {
        let mut features = Vec::new();
        let expertise = self.expertise();
        if !expertise.is_empty() {
            features.push(format!("Expertise: {}", expertise.join(", ")));
        }
        features.extend(
            [
                self.class.features,
                self.species.traits,
                self.background.feature,
            ]
            .into_iter()
            .filter(|text| !text.is_empty())
            .map(str::to_owned),
        );
        features.join("\n")
    }

    /// The text boxes to fill in, by form field name.
    fn text_fields(&self) -> Form {
        let mut form = Form::default();
        let class = self.class;
        form.put("CharacterName", &self.name);
        form.put("CharacterName 2", &self.name);
        form.put("ClassLevel", format!("{} 1", class.name));
        form.put("Background", self.background.name);
        form.put("Race", self.species.name);
        form.put("XP", 0);
        form.put("ProfBonus", signed(PROFICIENCY));

        for ((ability, _, short, _), score) in ABILITIES.iter().map(|row| (row, self.score(row.0)))
        {
            let modifier = self.modifier(*ability);
            let proficient = class.saves.contains(ability);
            form.put(*short, score);
            form.put(format!("{short}mod"), signed(modifier));
            form.put(
                format!("ST {ability:?}"),
                signed(modifier + if proficient { PROFICIENCY } else { 0 }),
            );
        }
        for (skill, field, ability) in SKILLS {
            form.put(field, signed(self.skill_bonus(skill, ability)));
        }
        form.put("Passive", 10 + self.skill_bonus("Perception", Wisdom));

        form.put("AC", self.armour_class());
        form.put("Initiative", signed(self.modifier(Dexterity)));
        form.put("Speed", format!("{} ft", self.species.speed));
        form.put("HPMax", self.hit_points());
        form.put("HPCurrent", self.hit_points());
        form.put("HDTotal", 1);
        form.put("HD", format!("1d{}", class.hit_die));

        for ((weapon, hit, damage), number) in self.attacks().zip(1..=3) {
            let name = if number == 1 {
                "Wpn Name".into()
            } else {
                format!("Wpn Name {number}")
            };
            form.put(name, weapon);
            form.put(format!("Wpn{number} AtkBonus"), signed(hit));
            form.put(format!("Wpn{number} Damage"), damage);
        }

        form.put(
            "ProficienciesLang",
            format!(
                "Languages: {}\n{}\n{}",
                self.species.languages, self.background.proficiencies, class.proficiencies
            ),
        );
        form.put(
            "Equipment",
            format!(
                "{}\n{}",
                self.kit().map_or("", |kit| kit.equipment),
                self.background.equipment
            ),
        );
        form.put("GP", self.background.gold);
        form.put("Features and Traits", self.features());
        form.put("PersonalityTraits", &self.personality);
        form.put("Ideals", &self.ideal);
        form.put("Bonds", &self.bond);
        form.put("Flaws", &self.flaw);
        form.put("Backstory", &self.backstory);
        if let Some(spells) = &class.spells {
            self.write_spells(spells, &mut form);
        }
        form
    }

    fn write_spells(&self, spells: &Spells, form: &mut Form) {
        let modifier = self.modifier(spells.ability);
        let short = ABILITIES
            .iter()
            .find(|(a, ..)| *a == spells.ability)
            .map_or("", |a| a.2);
        form.put("Spellcasting Class 2", self.class.name);
        form.put("SpellcastingAbility 2", short);
        form.put("SpellSaveDC 2", 8 + PROFICIENCY + modifier);
        form.put("SpellAtkBonus 2", signed(PROFICIENCY + modifier));
        form.put("SlotsTotal 19", spells.slots);
        // The form numbers its spell lines oddly: each list's first line is out of sequence.
        let cantrip_lines = std::iter::once(1014).chain(1016..=1022);
        for (spell, line) in spells.cantrips.iter().zip(cantrip_lines) {
            form.put(format!("Spells {line}"), *spell);
        }
        let first_level_lines = std::iter::once(1015).chain(1023..=1033);
        // A spellbook is listed whole. Others list what they have prepared.
        let listed = if spells.is_book {
            spells.first_level.len()
        } else {
            usize::try_from(Self::prepared(modifier)).unwrap_or(1)
        };
        let first_level = spells
            .always
            .iter()
            .chain(spells.first_level.iter().take(listed));
        for (spell, line) in first_level.zip(first_level_lines) {
            form.put(format!("Spells {line}"), *spell);
        }
    }

    /// The boxes to tick, by form field name: proficient saving throws, then skills.
    fn ticks(&self) -> Vec<String> {
        let saves = ABILITIES
            .iter()
            .filter(|(ability, ..)| self.class.saves.contains(ability))
            .map(|(.., tick)| *tick);
        let skills = SKILLS
            .iter()
            .zip(FIRST_SKILL_BOX..)
            .filter(|((skill, ..), _)| self.is_trained(skill))
            .map(|(_, tick)| tick);
        saves
            .chain(skills)
            .map(|number| format!("Check Box {number}"))
            .collect()
    }
}

fn pick<T>(
    what: &'static str,
    value: String,
    options: &'static [T],
    name: impl Fn(&T) -> &str,
) -> Result<&'static T, SheetError> {
    options
        .iter()
        .find(|option| name(option) == value)
        .ok_or(SheetError::Unknown { what, value })
}

/// The option after the current one, going round at the end.
fn after<T>(
    options: &'static [T],
    is_current: impl Fn(&T) -> bool,
    current: &'static T,
) -> &'static T {
    options
        .iter()
        .cycle()
        .skip_while(|option| !is_current(option))
        .nth(1)
        .unwrap_or(current)
}

fn points(count: i32) -> String {
    format!("{count} point{}", if count == 1 { "" } else { "s" })
}

fn signed(number: i32) -> String {
    format!("{number:+}")
}

fn backstory(name: &str, childhood: &str, charge: &str, escape: &str) -> String {
    let mut story = String::new();
    // Writing to a `String` cannot fail.
    if !childhood.is_empty() {
        let _ = writeln!(story, "{name} was raised {childhood}.");
    }
    if !charge.is_empty() {
        let _ = writeln!(story, "Three winters ago, {name} was locked up {charge}.");
    }
    if !escape.is_empty() {
        let _ = writeln!(
            story,
            "By dawn the cell was empty. {name} had left {escape}."
        );
    }
    if !story.is_empty() {
        story.push_str("Then came the woods, the frog, and a stranger with a spare chair.");
    }
    story
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    type TestResult = Result<(), SheetError>;

    fn hero(
        class: &'static str,
        species: &'static str,
        background: &'static str,
    ) -> Result<Character, SheetError> {
        let answers = HashMap::from([
            ("hero_name", "Mira"),
            ("class", class),
            ("species", species),
            ("background", background),
        ]);
        Character::from_story(&|name| answers.get(name).map(|&value| value.to_owned()))
    }

    fn check(hero: &Character, expected: &[(&str, &str)]) {
        let fields = hero.text_fields().text;
        for (name, value) in expected {
            let found = fields
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, v)| v.as_str());
            assert_eq!(found, Some(*value), "{name}");
        }
    }

    #[test]
    fn a_human_soldier_fighter_adds_up() -> TestResult {
        let hero = hero("Fighter", "Human", "Soldier")?;
        check(
            &hero,
            &[
                ("STR", "16"),
                ("STRmod", "+3"),
                ("INTmod", "-1"),
                ("ST Strength", "+5"),
                ("ST Wisdom", "+1"),
                ("Athletics", "+5"),
                ("Perception", "+3"),
                ("Passive", "13"),
                ("HPMax", "12"),
                ("AC", "19"),
                ("Wpn1 AtkBonus", "+5"),
                ("Wpn1 Damage", "1d8+3 slash"),
            ],
        );
        // Strength and Constitution saves; Athletics, Intimidation, Perception, Survival.
        assert_eq!(
            hero.ticks(),
            [11, 19, 26, 30, 34, 40].map(|n| format!("Check Box {n}"))
        );
        Ok(())
    }

    #[test]
    fn a_dwarf_cleric_is_tough_and_casts() -> TestResult {
        let hero = hero("Cleric", "Hill Dwarf", "Acolyte")?;
        check(
            &hero,
            &[
                ("HPMax", "12"),
                ("Speed", "25 ft"),
                ("AC", "18"),
                ("SpellSaveDC 2", "13"),
                ("SpellAtkBonus 2", "+5"),
                ("Spells 1014", "Guidance"),
                ("Spells 1016", "Sacred Flame"),
                ("Spells 1015", "Bless (domain)"),
                ("Spells 1023", "Cure Wounds (domain)"),
                // Wisdom 16 prepares four more.
                ("Spells 1027", "Sanctuary"),
            ],
        );
        assert!(
            hero.text_fields()
                .text
                .iter()
                .all(|(field, _)| field != "Spells 1028")
        );
        Ok(())
    }

    #[test]
    fn a_criminal_rogue_gets_expertise_and_no_repeats() -> TestResult {
        let hero = hero("Rogue", "Lightfoot Halfling", "Criminal")?;
        check(&hero, &[("Stealth", "+7"), ("AC", "14")]);
        assert_eq!(hero.ticks().len(), 2 + 6);
        Ok(())
    }

    #[test]
    fn raising_a_score_is_paid_for_by_the_least_needed_one() -> TestResult {
        let mut hero = hero("Fighter", "Human", "Soldier")?;
        assert_eq!(hero.points_left(), 0);
        // 13 to 14 costs two points. Intelligence is already 8, so Charisma pays.
        let note = hero.raise(Dexterity);
        assert_eq!(note, "Lowered Charisma to pay for it.");
        assert_eq!(hero.bought, Scores([15, 14, 14, 8, 12, 8]));
        assert_eq!(hero.points_left(), 0);
        hero.raise(Strength);
        assert_eq!(hero.bought.of(Strength), 15, "point buy stops at 15");
        Ok(())
    }

    #[test]
    fn changing_class_deals_scores_and_skills_again() -> TestResult {
        let mut hero = hero("Fighter", "Human", "Sage")?;
        hero.next_class();
        hero.next_class();
        assert_eq!(hero.class.name, "Wizard");
        check(
            &hero,
            &[
                ("INT", "16"),
                ("STR", "9"),
                ("HPMax", "8"),
                ("Wpn Name", "Dagger"),
            ],
        );
        // A Sage already knows Arcana and History, so the picks move on.
        assert_eq!(hero.picks, ["Investigation", "Insight"]);
        Ok(())
    }

    #[test]
    fn a_weak_fighter_swaps_to_armour_they_can_wear() -> TestResult {
        let mut hero = hero("Fighter", "High Elf", "Soldier")?;
        for _ in 0..7 {
            hero.lower(Strength);
        }
        for _ in 0..2 {
            hero.raise(Dexterity);
        }
        // Leather 11, Dexterity 3, shield 2, Defense 1.
        check(
            &hero,
            &[
                ("AC", "17"),
                ("Wpn Name", "Rapier"),
                ("Wpn1 AtkBonus", "+5"),
            ],
        );
        Ok(())
    }

    #[test]
    fn skills_stay_within_the_class_allowance() -> TestResult {
        let mut hero = hero("Fighter", "Human", "Soldier")?;
        assert_eq!(
            hero.toggle_skill("Insight"),
            "Swapped Perception for Insight."
        );
        assert!(
            hero.toggle_skill("Arcana")
                .contains("not on the Fighter list")
        );
        assert!(hero.toggle_skill("Athletics").contains("comes with"));
        hero.toggle_skill("Insight");
        assert_eq!(hero.skills_left(), 1);
        hero.settle_skills();
        assert_eq!(hero.skills_left(), 0);
        Ok(())
    }

    /// Thousands of random edits can never make an illegal character.
    #[test]
    fn no_sequence_of_edits_breaks_the_rules() -> TestResult {
        let mut hero = hero("Rogue", "High Elf", "Criminal")?;
        let mut dice = 7_usize;
        for _ in 0..20_000 {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
            let roll = dice >> 8;
            hero.edit(match roll % 8 {
                0 => Edit::NextChoice(0),
                1 => Edit::NextChoice(1),
                2 => Edit::NextChoice(2),
                3 | 4 => Edit::RaiseScore(roll / 8 % 6),
                5 => Edit::LowerScore(roll / 8 % 6),
                _ => Edit::ToggleSkill(roll / 8 % 18),
            });
            assert!(hero.points_left() >= 0);
            assert!(
                hero.bought
                    .0
                    .iter()
                    .all(|score| (LOWEST..=HIGHEST).contains(score))
            );
            assert!(hero.picks.len() <= hero.class.skill_count);
            assert!(
                hero.picks
                    .iter()
                    .all(|s| hero.class.skills.contains(s) && !hero.is_granted(s))
            );
            assert!(hero.expertise().iter().all(|skill| hero.is_trained(skill)));
            assert!(hero.kit().is_some());
        }
        Ok(())
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(hero("Bard", "Human", "Sage").is_err());
        assert!(Character::from_story(&|_| None).is_err());
    }
}
