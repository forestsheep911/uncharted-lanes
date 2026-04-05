mod app;
mod game;
mod model;
mod storage;

use anyhow::Result;

fn main() -> Result<()> {
    app::run()
}
