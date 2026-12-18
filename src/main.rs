use winmei_engine::{AppConfig, AppRunner, AssetLocator};
use winmei_world::{ASSETS_ENV_VAR, WinmeiWorldApp};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let _locator = AssetLocator::from_args_and_env(&args, ASSETS_ENV_VAR);
    let app = WinmeiWorldApp::new_starter_village();
    let runner = AppRunner::new(
        AppConfig {
            title: "WinmeiWorld — Starter Village".to_owned(),
            width: 1280,
            height: 720,
        },
        app,
    );
    runner.run()
}
