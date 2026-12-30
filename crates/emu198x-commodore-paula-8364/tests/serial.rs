//! Paula's serial port: SERDAT $030, SERPER $032, SERDATR $018.
//!
//! The register behaviour is from the Amiga Hardware Reference Manual,
//! chapter 8. Transmit times are checked against photographs of an A500
//! running vAmigaTS (`Mainboard/UART`).

use emu198x_commodore_paula_8364::{IntSource, Paula8364, SerialPort, bits::*};

const TBE: u16 = SERDATR_TBE;
const TSRE: u16 = SERDATR_TSRE;

fn run(p: &mut Paula8364, ccks: u32) {
    for _ in 0..ccks {
        p.tick_serial_cck();
    }
}

fn ccks_until(p: &mut Paula8364, limit: u32, done: impl Fn(&Paula8364) -> bool) -> u32 {
    for cck in 0..limit {
        if done(p) {
            return cck;
        }
        p.tick_serial_cck();
    }
    panic!("nothing happened in {limit} colour clocks");
}

/// Join TXD to RXD, as a loopback plug does.
fn run_loopback(p: &mut Paula8364, ccks: u32) {
    for _ in 0..ccks {
        p.tick_serial_cck();
        p.set_serial_rxd(p.serial_txd());
    }
}

#[test]
fn an_idle_port_reads_empty_with_the_line_high() {
    let mut p = Paula8364::new();
    assert_eq!(p.read_serdatr(), TBE | TSRE | SERDATR_RXD);
    run(&mut p, 1000);
    assert_eq!(p.read_serdatr(), TBE | TSRE | SERDATR_RXD);
    assert_eq!(p.intreq(), 0);
    assert!(p.serial_txd());
}

#[test]
fn a_word_takes_its_start_bit_and_every_bit_up_to_the_last_one() {
    // A clock to reach the holding word, then a bit for each position.
    for (word, bits) in [
        (0x000F, 5),
        (0x00FF, 9),
        (0x01FF, 10),
        (0x0141, 10),
        (0x3FFF, 15),
        (0x8000, 17),
    ] {
        for serper in [0, 1, 5, 371] {
            let mut p = Paula8364::new();
            p.write_serper(serper);
            p.write_serdat(word);
            p.tick_serial_cck();
            let busy = ccks_until(&mut p, 10_000, |p| p.read_serdatr() & TSRE != 0);
            assert_eq!(
                busy,
                bits * (u32::from(serper) + 1),
                "word {word:04X}, SERPER {serper}"
            );
        }
    }
}

#[test]
fn txd_sends_a_start_bit_then_the_word_from_bit_zero() {
    let mut p = Paula8364::new();
    p.write_serper(3);
    p.write_serdat(0x0141);
    p.tick_serial_cck();
    let mut sent = 0_u16;
    for bit in 0..10 {
        for _ in 0..4 {
            sent |= u16::from(p.serial_txd()) << bit;
            p.tick_serial_cck();
        }
    }
    assert_eq!(sent, 0x0141 << 1);
    assert!(p.serial_txd());
    assert_eq!(p.read_serdatr() & TSRE, TSRE);
}

#[test]
fn tbe_is_requested_when_the_holding_word_moves_on() {
    let mut p = Paula8364::new();
    p.write_serper(9);
    p.write_serdat(0x01FF);
    assert_eq!(p.intreq() & INT_TBE, 0);
    run(&mut p, 4);
    assert_eq!(p.intreq() & INT_TBE, INT_TBE);
    assert_eq!(p.read_serdatr() & (TBE | TSRE), TBE);

    // A second word waits for the first to finish.
    p.write_intreq(INT_TBE);
    p.write_serdat(0x0155);
    run(&mut p, 50);
    assert_eq!(p.intreq() & INT_TBE, 0);
    assert_eq!(p.read_serdatr() & (TBE | TSRE), 0);
    run(&mut p, 60);
    assert_eq!(p.intreq() & INT_TBE, INT_TBE);
    assert_eq!(p.read_serdatr() & (TBE | TSRE), TBE);
}

#[test]
fn back_to_back_words_leave_no_gap() {
    let mut p = Paula8364::new();
    p.write_serper(4);
    p.write_serdat(0x01FF);
    run(&mut p, 10);
    p.write_serdat(0x01FF);
    // The first word began after one clock, and each is ten bits of five.
    let finished = 10 + ccks_until(&mut p, 1000, |p| p.read_serdatr() & TSRE != 0);
    assert_eq!(finished, 1 + 2 * 10 * 5);
}

#[test]
fn writing_zero_sends_nothing() {
    let mut p = Paula8364::new();
    p.write_serdat(0);
    run(&mut p, 100);
    assert_eq!(p.read_serdatr() & (TBE | TSRE), TBE | TSRE);
    assert_eq!(p.intreq(), 0);
}

#[test]
fn uartbrk_holds_the_line_low() {
    let mut p = Paula8364::new();
    p.write_adkcon(0x8000 | ADKCON_UARTBRK);
    assert!(!p.serial_txd());
    p.write_adkcon(ADKCON_UARTBRK);
    assert!(p.serial_txd());
}

#[test]
fn a_loopback_receives_what_was_sent_at_any_rate() {
    for serper in [0, 1, 2, 3, 113, 371] {
        let bit = u32::from(serper) + 1;
        let mut p = Paula8364::new();
        p.write_serper(serper);
        p.write_serdat(0x01A5);
        // Halfway through the last data bit, nothing has arrived.
        run_loopback(&mut p, 1 + 8 * bit + bit / 2);
        assert_eq!(p.read_serdatr() & SERDATR_RBF, 0, "SERPER {serper}");
        run_loopback(&mut p, 2 * bit + 2);
        let v = p.read_serdatr();
        assert_eq!(v & SERDATR_RBF, SERDATR_RBF, "SERPER {serper}");
        assert_eq!(v & SERDATR_WORD_MASK, 0x01A5, "SERPER {serper}");
        assert_eq!(p.intreq() & INT_RBF, INT_RBF);
    }
}

#[test]
fn long_words_carry_nine_data_bits() {
    let mut p = Paula8364::new();
    p.write_serper(SERPER_LONG | 7);
    p.write_serdat(0x02A5);
    run_loopback(&mut p, 100);
    assert_eq!(p.read_serdatr() & SERDATR_WORD_MASK, 0x02A5);
}

#[test]
fn reading_serdatr_leaves_the_request_and_intreq_clears_it() {
    let mut p = Paula8364::new();
    p.receive_serial(0x42);
    assert_eq!(p.read_serdatr() & SERDATR_DATA_MASK, 0x42);
    assert_eq!(p.read_serdatr() & SERDATR_RBF, SERDATR_RBF);
    p.write_intreq(INT_RBF);
    assert_eq!(p.read_serdatr() & SERDATR_RBF, 0);
    assert_eq!(p.read_serdatr() & SERDATR_DATA_MASK, 0x42);
}

#[test]
fn an_unacknowledged_word_is_overrun_by_the_next() {
    let mut p = Paula8364::new();
    p.write_serper(9);
    p.write_serdat(0x0111);
    run_loopback(&mut p, 10);
    p.write_serdat(0x0122);
    run_loopback(&mut p, 200);
    let v = p.read_serdatr();
    assert_eq!(
        v & (SERDATR_OVRUN | SERDATR_RBF),
        SERDATR_OVRUN | SERDATR_RBF
    );
    assert_eq!(v & SERDATR_DATA_MASK, 0x22);
    p.write_intreq(INT_RBF);
    assert_eq!(p.read_serdatr() & (SERDATR_OVRUN | SERDATR_RBF), 0);

    // Acknowledged in time, the next word is not an overrun.
    p.write_serdat(0x0133);
    run_loopback(&mut p, 200);
    assert_eq!(
        p.read_serdatr() & (SERDATR_OVRUN | SERDATR_RBF),
        SERDATR_RBF
    );
}

#[test]
fn tbe_and_rbf_interrupt_at_levels_one_and_five() {
    let mut p = Paula8364::new();
    p.write_intena(INT_SETCLR | INT_INTEN | IntSource::Tbe.mask());
    p.write_serdat(0x0100);
    run(&mut p, 4);
    assert_eq!(p.compute_ipl(), 1);

    let mut p = Paula8364::new();
    p.write_intena(INT_SETCLR | INT_INTEN | IntSource::Rbf.mask());
    p.receive_serial(0);
    assert_eq!(p.compute_ipl(), 5);
}

#[test]
fn a_restored_port_finishes_the_word_it_was_sending() {
    let mut p = Paula8364::new();
    p.write_serper(6);
    p.write_serdat(0x01A5);
    run_loopback(&mut p, 23);
    let mut restored = p.clone();
    restored.restore_serial_port(SerialPort::default());
    assert_ne!(restored.serial_port(), p.serial_port());
    restored.restore_serial_port(p.serial_port());
    run_loopback(&mut p, 100);
    run_loopback(&mut restored, 100);
    assert_eq!(restored.read_serdatr(), p.read_serdatr());
    assert_eq!(restored.read_serdatr() & SERDATR_DATA_MASK, 0xA5);
}

#[test]
fn reset_empties_the_port() {
    let mut p = Paula8364::new();
    p.write_serper(0x8100);
    p.write_serdat(0x0141);
    run(&mut p, 5);
    p.receive_serial(0xAB);
    p.receive_serial(0xCD);
    p.reset();
    assert_eq!((p.serdat(), p.serper(), p.intreq()), (0, 0, 0));
    assert_eq!(p.read_serdatr(), TBE | TSRE | SERDATR_RXD);
}
