//! Pictures of the line one types in, of what was said, and of the Kin who hear it.
use crate::client::{Client, Keys};
use crate::sim::asks::Want;
use crate::sim::body::DT;
use crate::sim::game::{Cmd, Fx};
use crate::sim::talk::Way;
use glam::{Vec2, vec2};

/// `line`: open and empty. `line_fits`, `line_next`, `line_wrong`: half way through a command.
/// `line_said`: four lines while one plays. `line_busy`: the same with everything else that can
/// be on the screen. `hear_<word>_<tenths of a second>`: the Kin at the fire after that word.
pub fn stage(c: &mut Client, keys: &mut Keys, win: Vec2, screen: &str) {
    let run = |c: &mut Client, keys: &mut Keys, secs: f32| {
        for _ in 0..(secs / DT) as usize {
            c.update(DT, keys, win);
            keys.end_frame();
        }
    };
    let write = |c: &mut Client, keys: &mut Keys, text: &str| {
        for t in text.chars() {
            keys.text = t.into();
            c.update(DT, keys, win);
            keys.end_frame();
        }
    };
    c.feed.alerts.clear();
    // Whoever talks has long learned to walk.
    c.game.ext.hints = crate::ui::hints::defs().iter().map(|d| d.id.clone()).collect();
    c.hints = crate::ui::hints::Hints::default();
    if let Some(rest) = screen.strip_prefix("hear_") {
        let (word, tenths) = rest.split_once('_').unwrap_or((rest, "20"));
        let at = c.game.player.body.pos;
        for (i, k) in c.game.kin.iter_mut().take(4).enumerate() {
            k.reset_task();
            k.wait = 60.0;
            k.body.pos = at + vec2([2.6, -3.4, 5.2, -6.2][i], 0.0);
        }
        run(c, keys, 0.5);
        c.game.command(Cmd::Say(word.replace('-', " ")));
        return run(c, keys, tenths.parse().unwrap_or(20.0) / 10.0);
    }
    let said = [
        (
            "Ada",
            [250, 176, 96],
            "There is silver below the old shaft. Bring rope and a torch or two, it is a long way down.",
        ),
        ("Bram", [130, 206, 235], "Coming!"),
        ("Tesbro", [170, 226, 140], "Who took my copper pick?"),
        ("Ada", [250, 176, 96], "It is in the Stores, third chest."),
    ];
    for (name, color, text) in said {
        let (name, text) = (name.to_string(), text.to_string());
        c.game.fx.push(Fx::Said { by: 0, name, color, text, way: Way::Aloud });
        run(c, keys, 0.3);
    }
    match screen {
        "line_said" => c.game.command(Cmd::Say("/where".into())),
        "line_busy" => {
            c.game.begin_raid();
            let at = c.game.player.body.pos;
            c.game.kin[1].body.pos = at + vec2(1.6, 0.0);
            c.game.ask_now(1, Want::Food);
            let red = [255, 130, 100];
            c.feed.toast("Dimmers!".into(), "3 raiders from the east. Get home.".into(), red);
            c.feed.toast("Goal reached".into(), "Build a Workbench".into(), [170, 230, 150]);
        }
        "line_fits" => write(c, keys, "/give cop"),
        "line_next" => write(c, keys, "/give Copper Pick "),
        "line_wrong" => write(c, keys, "/give torhc"),
        "line_words" => write(c, keys, "/"),
        _ => {
            keys.hit.push(winit::keyboard::KeyCode::Enter);
            run(c, keys, 0.1);
        }
    }
    run(c, keys, 0.15);
}
