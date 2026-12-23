//! Who sits in the band, where, and how they are heard.

use super::desk::{Seat, Strip};
use super::piano::Piano;
use super::plucked::{Celesta, Guitar, Harp};
use super::strings::{Basses, Cello, Cellos, FirstViolins, SecondViolins, Viola, Violas};

/// The usual place: in the middle, a little of both rooms.
const USUAL: Strip = Strip {
    level: 0.0,
    place: 0.0,
    width: 1.0,
    cut: 32.0,
    hills: [(280.0, 0.0, 0.8), (2800.0, 0.0, 0.8)],
    shelf: (6000.0, 0.0),
    room: -13.0,
    hall: -12.0,
    gap: 10.0,
};

pub const SEATS: [Seat; 11] = [
    Seat {
        name: "piano",
        make: |r| Box::new(Piano::new(r)),
        early: 40.0,
        strip: Strip {
            level: -4.3,
            hills: [(270.0, -1.5, 0.8), (1900.0, 2.5, 0.6)],
            hall: -8.5,
            gap: 14.0,
            ..USUAL
        },
    },
    Seat {
        name: "violin1",
        make: |r| Box::new(FirstViolins::new(r)),
        early: 0.0,
        strip: Strip {
            level: -5.1,
            place: -0.15,
            cut: 160.0,
            hills: [(420.0, -1.0, 0.8), (1700.0, -3.0, 0.6)],
            shelf: (2200.0, -3.0),
            hall: -1.5,
            room: -40.0,
            gap: 0.0,
            ..USUAL
        },
    },
    Seat {
        name: "violin2",
        make: |r| Box::new(SecondViolins::new(r)),
        early: 0.0,
        strip: Strip {
            level: -6.6,
            place: -0.3,
            cut: 150.0,
            hills: [(420.0, -1.0, 0.8), (1700.0, -3.0, 0.6)],
            shelf: (2200.0, -3.0),
            hall: -1.5,
            room: -40.0,
            gap: 0.0,
            ..USUAL
        },
    },
    Seat {
        name: "viola",
        make: |r| Box::new(Violas::new(r)),
        early: 0.0,
        strip: Strip {
            level: -9.3,
            place: 0.12,
            cut: 100.0,
            hills: [(350.0, -1.0, 0.8), (1700.0, -3.0, 0.6)],
            shelf: (2200.0, -3.0),
            hall: -1.5,
            room: -40.0,
            gap: 0.0,
            ..USUAL
        },
    },
    Seat {
        name: "cello",
        make: |r| Box::new(Cellos::new(r)),
        early: 0.0,
        strip: Strip {
            level: -4.0,
            place: 0.05,
            cut: 50.0,
            hills: [(200.0, -1.5, 0.9), (1700.0, -3.0, 0.6)],
            shelf: (2200.0, -3.0),
            hall: -2.5,
            room: -40.0,
            gap: 0.0,
            ..USUAL
        },
    },
    Seat {
        name: "bass",
        make: |r| Box::new(Basses::new(r)),
        early: 0.0,
        strip: Strip { level: -7.9, width: 0.4, hall: -7.5, room: -40.0, gap: 0.0, ..USUAL },
    },
    Seat {
        name: "solocello",
        make: |r| Box::new(Cello::new(r)),
        early: 0.0,
        strip: Strip { level: 1.7, place: 0.12, cut: 50.0, hall: -7.5, gap: 6.0, ..USUAL },
    },
    Seat {
        name: "soloviola",
        make: |r| Box::new(Viola::new(r)),
        early: 0.0,
        strip: Strip { level: -0.7, place: -0.1, cut: 90.0, hall: -7.5, gap: 6.0, ..USUAL },
    },
    Seat {
        name: "guitar",
        make: |r| Box::new(Guitar::new(r)),
        early: 0.0,
        strip: Strip {
            level: -5.0,
            place: 0.32,
            cut: 70.0,
            hills: [(190.0, -1.5, 0.9), (3000.0, -2.0, 0.7)],
            room: -10.0,
            hall: -11.5,
            gap: 14.0,
            ..USUAL
        },
    },
    Seat {
        name: "harp",
        make: |r| Box::new(Harp::new(r)),
        early: 0.0,
        strip: Strip { level: -5.9, place: -0.42, cut: 45.0, hall: -6.5, gap: 5.0, ..USUAL },
    },
    Seat {
        name: "celesta",
        make: |r| Box::new(Celesta::new(r)),
        early: 0.0,
        strip: Strip { level: -2.6, place: 0.22, cut: 180.0, hall: -5.5, gap: 5.0, ..USUAL },
    },
];
