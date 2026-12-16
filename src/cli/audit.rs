use crate::{
    audit::{self, AuditOptions, AuditOverrides, PreBuiltDeckIndex},
    cerebro, marvelcdb,
};
use std::{fs, io::ErrorKind};

const OVERRIDES_PATH: &str = "fixtures/audit_overrides.toml";
const PRE_BUILT_DECKS_PATH: &str = "json/preBuiltDecks.json";

#[derive(clap::Args)]
pub struct AuditArgs {
    /// Read from committed offline fixtures instead of live Cerebro/MarvelCDB APIs.
    #[arg(long, default_value_t = false)]
    pub offline: bool,
    /// Scope the audit (and optional --cards dump) to a single pack by number, name substring, or UUID.
    #[arg(long)]
    pub pack: Option<String>,
    /// Print every card/printing in the matched pack(s) with compiled DragnCard fields and inline findings.
    #[arg(long, default_value_t = false)]
    pub cards: bool,
    /// Exit non-zero if any un-overridden audit finding is present.
    #[arg(long, default_value_t = false)]
    pub strict: bool,
}

enum AuditExit {
    Ok,
    StrictFailure,
}

async fn run(args: AuditArgs) -> Result<AuditExit, String> {
    let overrides_raw = fs::read_to_string(OVERRIDES_PATH)
        .map_err(|err| format!("reading {OVERRIDES_PATH}: {err}"))?;
    let overrides = AuditOverrides::from_toml(&overrides_raw).map_err(|err| err.to_string())?;

    let pre_built_raw = match fs::read_to_string(PRE_BUILT_DECKS_PATH) {
        Ok(raw) => raw,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(format!(
                "{PRE_BUILT_DECKS_PATH} not found — run 'cargo run -- decks --offline' first"
            ));
        }
        Err(err) => return Err(format!("reading {PRE_BUILT_DECKS_PATH}: {err}")),
    };
    let pre_built_decks = PreBuiltDeckIndex::from_pre_built_decks_json(&pre_built_raw)
        .map_err(|err| err.to_string())?;

    let offline = Some(args.offline);
    let (packs_res, sets_res, cards_res, mcdb_res) = tokio::join!(
        cerebro::get_packs(offline),
        cerebro::get_sets(offline),
        cerebro::get_cards(offline),
        marvelcdb::get_cards(offline),
    );

    let packs = packs_res.map_err(|err| format!("loading Cerebro packs: {err}"))?;
    let sets = sets_res.map_err(|err| format!("loading Cerebro sets: {err}"))?;
    let cards = cards_res.map_err(|err| format!("loading Cerebro cards: {err}"))?;
    let marvelcdb_cards = mcdb_res.map_err(|err| format!("loading MarvelCDB cards: {err}"))?;

    let options = AuditOptions {
        pack_query: args.pack,
        include_cards: args.cards,
        overrides,
        pre_built_decks,
    };

    let report = audit::run_audit(&packs, &sets, &cards, &marvelcdb_cards, &options)
        .map_err(|err| err.to_string())?;
    print!("{}", report.format_text(args.cards));

    if args.strict && !report.is_clean() {
        Ok(AuditExit::StrictFailure)
    } else {
        Ok(AuditExit::Ok)
    }
}

/// Executes the `dragncards-mc audit` subcommand.
pub async fn execute(args: AuditArgs) {
    match run(args).await {
        Ok(AuditExit::Ok) => {}
        Ok(AuditExit::StrictFailure) => std::process::exit(1),
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    }
}
