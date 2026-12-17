use crate::{
    cerebro::{Card as CerebroCard, Pack, Printing, Set},
    marvelcdb,
    rules::{Acceleration, CardRules, CardType, Classification, Icon, ScalingNumber},
};
use serde::Serialize;
use std::{collections::HashMap, fmt};
use uuid::Uuid;

const REDSKULL_EXPERT_CAMPAIGN_OBLIGATION_IDS: &[&str] = &["04163", "04164", "04165", "04166"];
const SINGLE_SIDED_LETTERED_ID_BASES: &[&str] = &[
    "50184", // A.I.M. Interference
    "01144", // Android Efficiency
    "63012", // Elektra's Sai
    "47007", // Firecracker
    "47008", // Flash of Light
    "60040", // Photographic Reflexes
    "47010", // Plasmoid Energy
    "61033", // Suggestion
    "01043", // Wakanda Forever!
];

fn is_single_sided_lettered_id(code: &str) -> bool {
    SINGLE_SIDED_LETTERED_ID_BASES
        .iter()
        .any(|base| code.contains(base))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub database_id: Uuid,
    pub cerebro_id: String,
    pub marvelcdb_id: String,
    pub name: String,
    pub subname: Option<String>,
    pub r#type: CardType,
    pub classification: Classification,
    pub image_url: String,
    pub card_back: CardBack,
    pub traits: Option<String>,
    pub hand_size: Option<u32>,
    pub hit_points_fixed: Option<i64>,
    pub hit_points_scaling: Option<usize>,
    pub set: Option<String>,
    pub stage: Option<String>,
    pub starting_threat_fixed: Option<i64>,
    pub starting_threat_scaling: Option<usize>,
    pub acceleration_fixed: Option<usize>,
    pub acceleration_scaling: Option<usize>,
    // icons on cards
    pub acceleration: Option<usize>,
    pub amplify: Option<usize>,
    pub crisis: Option<usize>,
    pub hazard: Option<usize>,
    pub toughness: bool,
    pub permanent: bool,
    pub starting: bool,
    pub uses: Option<usize>,
    pub nemesis_minion: bool,
    pub victory: Option<i64>,
    pub identity_hit_points_modifier: Option<i32>,
    pub hero_hand_size_modifier: Option<i32>,
    pub alter_ego_hand_size_modifier: Option<i32>,
    pub global_hand_size_modifier: Option<i32>,
}

impl Card {
    pub fn from_cerebro_card(
        card: &CerebroCard,
        packs: &HashMap<Uuid, Pack>,
        sets: &HashMap<Uuid, Set>,
    ) -> Vec<(Card, CerebroCard, Printing)> {
        let card_back = card_back(&card);

        card.printings
            .iter()
            .map(|printing| {
                let database_id = uuid(&printing.artificial_id);
                let pack = packs.get(&printing.pack_id).unwrap();
                let set = printing
                    .set_id
                    .as_ref()
                    .and_then(|set_id| sets.get(set_id))
                    .map(|set| set.name.clone());
                let image_url = image_url(&card, &printing);
                let permanent = card.is_permanent();
                let starting = card.is_starting();
                let nemesis_minion = card.r#type == CardType::Minion
                    && (card
                        .rules
                        .as_ref()
                        .map(|rules| rules.contains("nemesis minion"))
                        .unwrap_or(false)
                        || printing
                            .set_number
                            .as_ref()
                            .map(|set_number| {
                                if let Some(range) = set_number.as_range() {
                                    range.contains(&1) || range.contains(&2)
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false));

                let mut new_card = Card {
                    database_id,
                    cerebro_id: printing.artificial_id.clone(),
                    marvelcdb_id: marvelcdb::card_id(&pack.number, &printing.pack_number.0),
                    name: card.name.clone(),
                    subname: card.subname.clone(),
                    r#type: card.r#type.clone(),
                    classification: card.classification.clone(),
                    image_url,
                    card_back: card_back.clone(),
                    traits: card.traits.as_ref().map(|traits| {
                        traits
                            .iter()
                            .map(|t| normalize_trait(t))
                            .collect::<Vec<_>>()
                            .join(",")
                    }),
                    hand_size: card
                        .hand
                        .as_ref()
                        .map(|hand_size| hand_size.parse::<u32>().unwrap()),
                    hit_points_fixed: None,
                    hit_points_scaling: None,
                    set,
                    starting_threat_fixed: None,
                    starting_threat_scaling: None,
                    stage: card.stage.clone(),
                    toughness: card.is_tough(),
                    nemesis_minion,
                    permanent,
                    starting,
                    uses: card.uses(),
                    victory: card.victory(),
                    identity_hit_points_modifier: card.identity_hit_points_modifier(),
                    hero_hand_size_modifier: card.hero_hand_size_modifier(),
                    alter_ego_hand_size_modifier: card.alter_ego_hand_size_modifier(),
                    global_hand_size_modifier: card.global_hand_size_modifier(),
                    acceleration_fixed: None,
                    acceleration_scaling: None,
                    acceleration: card
                        .icons()
                        .map(|icons| icons.get(&Icon::Acceleration).copied())
                        .flatten(),
                    amplify: card
                        .icons()
                        .map(|icons| icons.get(&Icon::Amplify).copied())
                        .flatten(),
                    crisis: card
                        .icons()
                        .map(|icons| icons.get(&Icon::Crisis).copied())
                        .flatten(),
                    hazard: card
                        .icons()
                        .map(|icons| icons.get(&Icon::Hazard).copied())
                        .flatten(),
                };

                if let Some(health) = card.health.as_ref() {
                    match health {
                        ScalingNumber::Fixed(i) => new_card.hit_points_fixed = Some(*i as i64),
                        ScalingNumber::Scaling(i) => new_card.hit_points_scaling = Some(*i),
                        ScalingNumber::Infinity => new_card.hit_points_fixed = Some(-1),
                    }
                }

                if let Some(starting_threat) = card.starting_threat.as_ref() {
                    match starting_threat {
                        ScalingNumber::Fixed(i) => new_card.starting_threat_fixed = Some(*i as i64),
                        ScalingNumber::Scaling(i) => new_card.starting_threat_scaling = Some(*i),
                        ScalingNumber::Infinity => new_card.starting_threat_fixed = Some(0),
                    }
                }

                if let Some(hinder) = card.hinder() {
                    let existing = new_card.starting_threat_scaling.unwrap_or(0);
                    new_card.starting_threat_scaling = Some(existing + hinder);
                }

                if let Some(acceleration) = card.acceleration.as_ref() {
                    match acceleration {
                        Acceleration::Fixed(i) => new_card.acceleration_fixed = Some(*i),
                        Acceleration::Scaling(i) => new_card.acceleration_scaling = Some(*i),
                        Acceleration::FixedStar(i) => new_card.acceleration_fixed = Some(*i),
                        Acceleration::ScalingStar(i) => new_card.acceleration_scaling = Some(*i),
                        _ => (),
                    }
                }

                (new_card, card.clone(), printing.clone())
            })
            .collect()
    }
}

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CardBack {
    MultiSided,
    Encounter,
    Player,
    Villain,
}

impl fmt::Display for CardBack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardBack::MultiSided => write!(f, "multi_sided"),
            CardBack::Encounter => write!(f, "encounter"),
            CardBack::Player => write!(f, "player"),
            CardBack::Villain => write!(f, "villain"),
        }
    }
}

pub fn uuid(code: &str) -> Uuid {
    let id = if code.parse::<u32>().is_ok() || is_single_sided_lettered_id(code) {
        code
    } else {
        let mut chars = code.chars();
        chars.next_back();
        chars.as_str()
    };

    Uuid::new_v5(&Uuid::NAMESPACE_OID, id.as_bytes())
}

pub fn normalize_trait(trait_str: &str) -> String {
    if trait_str.contains('.') {
        return trait_str.to_string();
    }

    trait_str
        .split(' ')
        .map(|word| {
            word.split('-')
                .map(|part| {
                    let mut c = part.chars();
                    match c.next() {
                        None => String::new(),
                        Some(first) => {
                            first.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()
                        }
                    }
                })
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn image_url(card: &CerebroCard, printing: &Printing) -> String {
    let official = if card.official {
        "official"
    } else {
        "unofficial"
    };
    let id = if printing.unique_art {
        &printing.artificial_id
    } else {
        &card.id
    };

    format!("/{official}/{id}.jpg")
}

fn card_back(card: &CerebroCard) -> CardBack {
    if REDSKULL_EXPERT_CAMPAIGN_OBLIGATION_IDS.contains(&card.id.as_str()) {
        return CardBack::Player;
    }

    // Wakanda Forever / single-sided multi-card sets use A/B/C in id, but are not multi-sided cards
    if !is_single_sided_lettered_id(&card.id) && card.id.parse::<u32>().is_err() {
        return CardBack::MultiSided;
    }

    if card.classification == Classification::Encounter
        && card.r#type == CardType::Ally
        && card
            .rules
            .as_ref()
            .map(|rules| rules.contains("When Revealed"))
            .unwrap_or(false)
    {
        return CardBack::Encounter;
    }

    match card.r#type {
        CardType::Hero | CardType::AlterEgo | CardType::MainScheme => CardBack::MultiSided,
        CardType::Ally
        | CardType::Event
        | CardType::PlayerSideScheme
        | CardType::Resource
        | CardType::Support
        | CardType::Upgrade => CardBack::Player,
        CardType::Villain => CardBack::Villain,
        _ => CardBack::Encounter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elektras_sai_dual_art_uuids_are_distinct() {
        assert_eq!(
            uuid("63012A").to_string(),
            "ef9a355e-236a-58d8-ad00-36fbca63fc45"
        );
        assert_eq!(
            uuid("63012B").to_string(),
            "2e95845a-3926-5a94-960c-03125f239796"
        );
    }
}
