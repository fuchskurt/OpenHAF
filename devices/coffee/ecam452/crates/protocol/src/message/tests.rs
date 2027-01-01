use super::{Amounts, Context, Grants, Outcome, Request, Stock, shown as display, state, told, write};
use crate::test_support::Bench;
use alloc::vec::Vec;
use ecam_model::{
    demand::{Amount, Direction, Heat, Job, Order, Pattern, Valves, Water},
    fault::Fault,
    observation::{Accessory, Mains},
    report::{Boiler, Progress, Report, Tank},
    thermistor::Reading,
    units::{Level, Millilitres, Temperature, Volts},
    view::{Alarm, Question},
};
use ecam_settings::{id::Id, parameters::Parameters};

/// What the link adds.
const CONTEXT: Context = Context { alarms: 0x24, beans: Stock::Enough, volume: Millilitres::new(0x0102) };

/// Get a machine that makes steam.
fn busy() -> Bench {
    let mut bench = Bench::default();
    bench.observation.inputs.accessory = Accessory::HotMilk;
    bench.observation.boiler = Some(Reading::at(Temperature::from_degrees(140)));
    bench.observation.mains = Mains { half_wave: Some(10_000), voltage: Some(Volts::new(231)) };
    bench.demand.heat = Heat::Steam(Reading::at(Temperature::from_degrees(145)));
    let level = Level::new(63);
    bench.report.heater = Boiler { flow: 17, level, ..Boiler::default() };
    bench.report.expected = 47;
    bench.report.position = Some(0x0304);
    bench.report.tank = Tank { left: Millilitres::new(0x0506), ..Tank::default() };
    bench.view.state = 10;
    bench.view.sub_state = 3;
    bench.view.progress = 40;
    bench.view.until_off = 0x0708;
    bench.view.question = Some(Question::FillTank);
    bench.view.alarms.set(Alarm::Descale, true);
    bench
}

#[test]
fn the_state_has_its_places() {
    let mut parameters = Parameters::default();
    let [thickness, _] = Id::GRINDING_THICKNESSES;
    assert_eq!(parameters.set(thickness, 44), Ok(()), "a thickness");
    let message = state(CONTEXT, &busy().machine(), &parameters);
    let content = message.content();
    assert_eq!((message.kind(), message.tag(), content.len()), (0x40, 0, 36), "the message");
    assert_eq!(content.get(..5), Some(&[2, 4, 10, 3, 40][..]), "accessory, switches, state and progress");
    assert_eq!(content.get(5..10), Some(&[4, 0, 0, 0x24, 0][..]), "alarms and fault");
    assert_eq!(content.get(10..12), Some(&[4, 0x80][..]), "heater and supply");
    assert_eq!(content.get(12..16), Some(&parameters.digest().to_le_bytes()[..]), "the parameters");
    assert_eq!(content.get(16..21), Some(&[63, 50, 17, 44, 47][..]), "level, frequency, flow and thicknesses");
    let words: Vec<u16> =
        content.get(21..).unwrap_or_default().as_chunks().0.iter().map(|&word| u16::from_le_bytes(word)).collect();
    assert!((1_390..=1_410).contains(words.first().unwrap_or(&0)), "140 degrees: {words:?}");
    assert!((1_440..=1_460).contains(words.get(1).unwrap_or(&0)), "145 degrees: {words:?}");
    assert_eq!(words.get(2..), Some(&[231, 0x0304, 0x0102, 0x0506, 0x0708][..]), "the other measurements");
    assert_eq!(content.last(), Some(&2), "what the program waits for");
}

#[test]
fn only_changes_and_not_the_measurements_are_told_at_once() {
    let parameters = Parameters::default();
    let before = told(&state(CONTEXT, &busy().machine(), &parameters));
    let mut warmer = busy();
    warmer.observation.boiler = Some(Reading::at(Temperature::from_degrees(141)));
    warmer.report.position = Some(9);
    assert_eq!(told(&state(CONTEXT, &warmer.machine(), &parameters)), before, "measurements");
    let mut next = busy();
    next.view.sub_state = 4;
    assert_ne!(told(&state(CONTEXT, &next.machine(), &parameters)), before, "the next step");
    let mut changed = parameters;
    assert_eq!(changed.set(Id::HARDNESS, 1), Ok(()), "a setting");
    assert_ne!(told(&state(CONTEXT, &busy().machine(), &changed)), before, "a parameter");
}

#[test]
fn unknown_requests_are_none() {
    for kind in [0, 7, 9, 0x40, 0x41, 0x81, 0xFF] {
        assert_eq!(Request::new(kind, &[1, 1]), None, "{kind:#X}");
    }
    assert_eq!(Request::new(1, &[1]), None, "1: with a content");
    for kind in 2..=8 {
        assert_eq!(Request::new(kind, &[]), None, "{kind}: without a content");
    }
    assert_eq!(Request::new(8, &[6]), None, "a command without an action");
}

#[test]
fn the_display_gets_more_than_the_module() {
    let mut bench = busy();
    bench.view.function = 7;
    bench.view.step = 5;
    bench.view.coffee = Millilitres::new(300);
    bench.view.milk = 0x102;
    bench.view.water = Millilitres::new(5);
    let parameters = Parameters::default();
    let both = state(CONTEXT, &bench.machine(), &parameters);
    for (amounts, expected) in
        [(Amounts::Hidden, [7, 5, 0, 0, 0, 0, 0, 0, 0]), (Amounts::Shown, [7, 5, 1, 44, 1, 2, 1, 5, 0])]
    {
        let message = display(amounts, CONTEXT, &bench.machine(), &parameters);
        assert_eq!(message.content().strip_prefix(both.content()), Some(&expected[..]), "{amounts:?}");
    }
    bench.view.alarms.set(Alarm::Service, true);
    for (step, expected) in [(3, [0x73, 0]), (2, [0x73, 2])] {
        bench.view.step = step;
        let message = display(Amounts::Hidden, CONTEXT, &bench.machine(), &parameters);
        assert_eq!(message.content().get(36..38), Some(&expected[..]), "a machine that needs service, step {step}");
    }
}

#[test]
fn only_the_ready_machine_shows_that_few_beans_are_left() {
    let mut bench = Bench::default();
    for (function, beans, expected) in
        [(0x67, Stock::Low, 0x20), (0x67, Stock::Enough, 0), (3, Stock::Low, 0), (0x69, Stock::Low, 0)]
    {
        bench.view.function = function;
        let message = state(Context { beans, ..CONTEXT }, &bench.machine(), &Parameters::default());
        assert_eq!(message.content().get(5), Some(&expected), "{function:#X}, {beans:?}");
    }
}

#[test]
fn only_the_display_gives_the_permission() {
    for (grants, outcome, stored) in [(Grants::Few, Outcome::Refused, 1), (Grants::All, Outcome::Done, 3)] {
        let mut parameters = Parameters::default();
        assert_eq!(write(grants, 45, 3, &mut parameters), (true, outcome), "{grants:?}: the answer");
        assert_eq!(parameters.get(Id::RADIO), stored, "{grants:?}: what is stored");
        assert_eq!(parameters.set(Id::RADIO, 2), Ok(()), "the permission");
        assert_eq!(write(grants, 45, 3, &mut parameters), (true, Outcome::Done), "{grants:?}: it may keep it");
        assert_eq!(parameters.get(Id::RADIO), 3, "{grants:?}: stored");
    }
}

#[test]
fn a_fault_shows_no_loads() {
    let shown = |bench: &Bench| {
        state(CONTEXT, &bench.machine(), &Parameters::default()).content().get(9..12).map(<[u8]>::to_vec)
    };
    let mut bench = busy();
    let job = Job::default();
    bench.board.valves = Valves { boiler: true, ..Valves::default() };
    bench.report.brew = Progress::Running(job);
    bench.report.direction = Some(Direction::Up);
    assert_eq!(shown(&bench), Some(Vec::from([0, 0x45, 0x80])), "motor, heater, valve and supply");
    bench.report = Report { fault: Some(Fault::NoFlow), ..Report::default() };
    bench.board.valves = Valves::default();
    assert_eq!(shown(&bench), Some(Vec::from([0x15, 0, 0x80])), "the code of the fault, and only the supply");
    bench.demand.pump = Some(Order { job, task: Water { amount: Amount::Rest, pattern: Pattern::Retry } });
    assert_eq!(shown(&bench), Some(Vec::from([0x16, 0, 0x80])), "still none after the question");
    bench.report.fault = Some(Fault::BrewBlocked);
    assert_eq!(shown(&bench), Some(Vec::from([0x02, 0, 0x80])), "the code of the brew unit");
}

#[test]
fn a_target_is_shown_until_the_end_of_the_heat_up() {
    let mut bench = busy();
    let low = Reading::at(Temperature::from_degrees(130));
    let high = Reading::at(Temperature::from_degrees(150));
    for (heat, raised, heating, expected) in [
        (Heat::Off, Some(high), 100, 0),
        (Heat::Hold(low), Some(high), 0, 130),
        (Heat::HeatUp(low), None, 1, 130),
        (Heat::HeatUp(low), None, 0, 0),
        (Heat::SteamUp(low), None, 1, 130),
        (Heat::SteamUp(low), Some(high), 1, 150),
    ] {
        bench.demand.heat = heat;
        bench.report.heater = Boiler { heating, raised, ..Boiler::default() };
        let message = state(CONTEXT, &bench.machine(), &Parameters::default());
        let tenths = message.content().get(23..25).and_then(|bytes| bytes.first_chunk()).copied();
        let degrees = tenths.map(|bytes| u16::from_le_bytes(bytes).strict_add(5).strict_div(10));
        assert_eq!(degrees, Some(expected), "{heat:?}, {raised:?}");
    }
}
