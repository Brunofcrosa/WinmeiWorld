//! GPU smoke test for WinmeiWorld starter village on `winmei-engine`.

use winmei_engine::render::create_offscreen_renderer_blocking;
use winmei_engine::GameApp;
use winmei_world::WinmeiWorldApp;

#[test]
#[ignore = "GPU opt-in smoke test"]
fn gpu_winmei_world_starter_village_and_hud_readback() {
    let mut app = WinmeiWorldApp::new_starter_village();
    app.player_pos = app.spear.position;
    assert!(app.try_pickup_spear());
    let frame = app.build_render_frame();

    let mut renderer =
        create_offscreen_renderer_blocking().expect("GPU offscreen renderer init");
    let readback = renderer
        .render_readback(&frame, 256, 256)
        .expect("WinmeiWorld GPU readback should succeed");
    assert_eq!(readback.width, 256);
    assert_eq!(readback.height, 256);
    assert!(readback.non_clear_pixels > 0);
}
