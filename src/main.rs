use clap::Parser;
use dragncards_mc::cli::{self, DragncardsMcCli};

#[tokio::main]
async fn main() {
    match DragncardsMcCli::parse() {
        DragncardsMcCli::Database(args) => {
            cli::database::execute(args).await;
        }
        DragncardsMcCli::Decks(args) => {
            cli::decks::execute(args).await;
        }
        DragncardsMcCli::Audit(args) => {
            cli::audit::execute(args).await;
        }
    }
}
