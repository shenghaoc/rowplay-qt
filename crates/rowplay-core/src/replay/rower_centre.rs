// SPDX-License-Identifier: GPL-3.0-or-later
//! The centre of mass of the rower through the stroke.
//!
//! The values are the centre of mass of the posed athlete
//! (`rowplay_viewmodel::replay::body::mass`: the segment masses of Winter on
//! the joints of the posed skeleton), in the frame of the shell: metres
//! toward the bow from the seat datum, and metres up.
//!
//! The body is posed in `rowplay-viewmodel`, which this crate does not
//! read. Thus the two tables are a record: the test
//! `the_rower_centre_tables_are_the_posed_body` of `rowplay-viewmodel`
//! compares them with the posed body, and
//! `print_the_rower_centre_tables` prints them after a change of the pose.
//!
//! The pose of the drive is a function of the part of the drive, and that of
//! the recovery a function of the part of the recovery, thus one table for
//! each is sufficient for each stroke rate. There are two exceptions. The
//! legs start the drive before the catch, at a part of the drive: at the
//! end of the recovery [`rower_centre`] corrects the table for the place
//! of the legs. The feather and the squaring, whose times are in seconds,
//! turn the forearms: the centre of mass at another rate is at most 0.6 mm
//! from the tables.

use std::sync::OnceLock;

use super::motion_graph;
use super::stroke_model::drive_fraction;
use crate::Sport;

/// The stroke rate at which the tables were made (spm).
pub const TABLE_RATE: f64 = 30.0;

/// The points of each table: equal steps of the part of the drive or of the
/// recovery, from 0 to 1.
pub const POINTS: usize = 97;

/// Returns the centre of mass of the rower at the part `cycle` of a stroke
/// with the drive part `drive_fraction`: metres toward the bow and metres
/// up, in the frame of the shell.
#[must_use]
pub fn rower_centre(cycle: f64, drive_fraction: f64) -> [f64; 2] {
    rower_centre_motion(cycle, drive_fraction).map(|axis| axis[0])
}

/// Returns, toward the bow and up, the centre of mass of the rower
/// ([`rower_centre`], m) and its first and second derivative by the cycle
/// (m and m for one cycle).
#[must_use]
pub fn rower_centre_motion(cycle: f64, drive_fraction: f64) -> [[f64; 3]; 2] {
    let cycle = if cycle.is_finite() {
        cycle.rem_euclid(1.0)
    } else {
        0.0
    };
    let share = drive_fraction.clamp(1.0e-6, 1.0 - 1.0e-6);
    if cycle < share {
        return read(&DRIVE, true, cycle / share)
            .map(|[value, slope, bend]| [value, slope / share, bend / (share * share)]);
    }
    let recovery = 1.0 - share;
    let progress = (cycle - share) / recovery;
    let read = read(&RECOVERY, false, progress)
        .map(|[value, slope, bend]| [value, slope / recovery, bend / (recovery * recovery)]);
    // The legs start the drive before the catch, at a part of the drive
    // (`motion_graph::LEGS_DRIVE`). At the end of the recovery the pose is
    // thus a function of the part of the recovery and of the part of the
    // drive, and the table holds it at 30 spm only. At another rate the
    // legs are at another place of their lead: the change is that of the
    // legs alone, the slope of the centre to the legs times the change of
    // the legs.
    let table_share = table_share();
    // The part of the drive here and at the rate of the tables, and their
    // rates for one cycle.
    let (here, here_rate) = ((cycle - 1.0) / share, 1.0 / share);
    let table_rate = (1.0 - table_share) / table_share / recovery;
    let at_table = (progress - 1.0) * (1.0 - table_share) / table_share;
    let [legs, legs_slope_here, legs_bend_here] = motion_graph::legs_drive_motion(here);
    let [table, table_slope, table_bend] = motion_graph::legs_drive_motion(at_table);
    let change = [
        legs - table,
        legs_slope_here * here_rate - table_slope * table_rate,
        legs_bend_here * here_rate * here_rate - table_bend * table_rate * table_rate,
    ];
    let slope = legs_slope();
    [0, 1].map(|axis| [0, 1, 2].map(|order| read[axis][order] + slope[axis] * change[order]))
}

/// The drive part of the stroke rate of the tables.
fn table_share() -> f64 {
    drive_fraction(Sport::Rower, TABLE_RATE)
}

/// The slope of the centre of mass to the legs (m for the whole travel of
/// the legs) at the catch: the change of the centre over the first step of
/// the drive table over that of the legs. In that step the trunk moves
/// 0.0001 of its travel and the arms do not move
/// (`motion_graph::TRUNK_DRIVE`, `motion_graph::ARMS_DRIVE`).
fn legs_slope() -> [f64; 2] {
    let part = 1.0 / (POINTS - 1) as f64;
    let legs = motion_graph::legs_drive(part) - motion_graph::legs_drive(0.0);
    [
        (DRIVE[1][0] - DRIVE[0][0]) / legs,
        (DRIVE[1][1] - DRIVE[0][1]) / legs,
    ]
}

/// The second derivatives of the cubic spline through the points of the
/// two tables, for a step of 1 between two points of a table: one periodic
/// spline through the whole cycle at [`TABLE_RATE`], with the steps of the
/// drive and of the recovery in cycles (de Boor 1978, *A Practical Guide to
/// Splines*, chapter 4). The posed body is a function of time, thus its
/// speed and its acceleration have no jump at the catch and at the finish:
/// the spline has none either. Two splines, one for each table, with their
/// own end conditions, gave the speed a jump of 1 % to 2 % at the catch.
fn bends() -> [[[f64; 2]; POINTS]; 2] {
    const STEPS: usize = POINTS - 1;
    const NODES: usize = 2 * STEPS;
    let share = table_share();
    let steps = [share / STEPS as f64, (1.0 - share) / STEPS as f64];
    // The node `i` of the cycle: the drive from 0, the recovery from STEPS.
    let table = |i: usize| if i < STEPS { (0, i) } else { (1, i - STEPS) };
    let step = |i: usize| steps[table(i % NODES).0];
    let mut out = [[[0.0; 2]; POINTS]; 2];
    for axis in 0..2 {
        let y = |i: usize| {
            let (which, at) = table(i % NODES);
            [&DRIVE, &RECOVERY][which][at][axis]
        };
        // Row i: a·m[i−1] + 2·(a + b)·m[i] + b·m[i+1] = 6·((y[i+1] − y[i])/b
        // − (y[i] − y[i−1])/a), with a and b the steps before and after the
        // node, and the indices around the cycle.
        let mut matrix = vec![[0.0_f64; NODES + 1]; NODES];
        for (i, row) in matrix.iter_mut().enumerate() {
            let (before, after) = ((i + NODES - 1) % NODES, (i + 1) % NODES);
            let (a, b) = (step(before), step(i));
            row[before] += a;
            row[i] += 2.0 * (a + b);
            row[after] += b;
            row[NODES] = 6.0 * ((y(i + 1) - y(i)) / b - (y(i) - y(i + NODES - 1)) / a);
        }
        // Gaussian elimination: the matrix is diagonally dominant.
        for column in 0..NODES {
            let pivot = matrix[column][column];
            for row in column + 1..NODES {
                let factor = matrix[row][column] / pivot;
                if factor != 0.0 {
                    for k in column..=NODES {
                        matrix[row][k] -= factor * matrix[column][k];
                    }
                }
            }
        }
        let mut bend = vec![0.0_f64; NODES];
        for row in (0..NODES).rev() {
            let known: f64 = (row + 1..NODES).map(|k| matrix[row][k] * bend[k]).sum();
            bend[row] = (matrix[row][NODES] - known) / matrix[row][row];
        }
        for (which, table_bends) in out.iter_mut().enumerate() {
            for (at, point) in table_bends.iter_mut().enumerate() {
                let node = (which * STEPS + at) % NODES;
                point[axis] = bend[node] * steps[which] * steps[which];
            }
        }
    }
    out
}

/// The cubic spline through the points of a table, with its first and its
/// second derivative by the part of the drive or of the recovery. The
/// second derivative has no jump: the acceleration of the centre of mass,
/// which moves the hull ([`super::surge`]), has none between two points,
/// nor at the catch and at the finish ([`bends`]).
fn read(table: &[[f64; 2]; POINTS], drive: bool, progress: f64) -> [[f64; 3]; 2] {
    static BENDS: OnceLock<[[[f64; 2]; POINTS]; 2]> = OnceLock::new();
    let bends = &BENDS.get_or_init(bends)[usize::from(!drive)];
    let steps = (POINTS - 1) as f64;
    let place = progress.clamp(0.0, 1.0) * steps;
    let at = (place.floor() as usize).min(POINTS - 2);
    let u = place - at as f64;
    let v = 1.0 - u;
    let mut out = [[0.0; 3]; 2];
    for (axis, motion) in out.iter_mut().enumerate() {
        let (from, to) = (table[at][axis], table[at + 1][axis]);
        let (before, after) = (bends[at][axis], bends[at + 1][axis]);
        *motion = [
            v * from + u * to + ((v * v * v - v) * before + (u * u * u - u) * after) / 6.0,
            (to - from + ((1.0 - 3.0 * v * v) * before + (3.0 * u * u - 1.0) * after) / 6.0)
                * steps,
            (v * before + u * after) * steps * steps,
        ];
    }
    out
}

/// The drive, from the catch to the finish.
#[rustfmt::skip]
#[expect(clippy::unreadable_literal, reason = "the table as the test prints it")]
pub const DRIVE: [[f64; 2]; POINTS] = [
    [-0.3973876, 0.3865989],
    [-0.3962995, 0.3865795],
    [-0.3946043, 0.3865484],
    [-0.3921774, 0.3865025],
    [-0.3889178, 0.3864383],
    [-0.3847545, 0.3863524],
    [-0.3796514, 0.3862541],
    [-0.3736170, 0.3862553],
    [-0.3666925, 0.3864454],
    [-0.3589411, 0.3868233],
    [-0.3504484, 0.3873230],
    [-0.3413253, 0.3878415],
    [-0.3317063, 0.3882654],
    [-0.3217387, 0.3884983],
    [-0.3115618, 0.3884880],
    [-0.3012843, 0.3882526],
    [-0.2909654, 0.3879042],
    [-0.2806146, 0.3875458],
    [-0.2702271, 0.3871865],
    [-0.2597972, 0.3868290],
    [-0.2493194, 0.3864760],
    [-0.2387877, 0.3861303],
    [-0.2281963, 0.3857945],
    [-0.2175391, 0.3854710],
    [-0.2068100, 0.3851620],
    [-0.1960026, 0.3848697],
    [-0.1851085, 0.3845957],
    [-0.1740879, 0.3843416],
    [-0.1628260, 0.3841113],
    [-0.1512374, 0.3839076],
    [-0.1394417, 0.3837289],
    [-0.1277086, 0.3835691],
    [-0.1161562, 0.3834249],
    [-0.1045966, 0.3833012],
    [-0.0929617, 0.3831996],
    [-0.0812659, 0.3831193],
    [-0.0695257, 0.3830594],
    [-0.0577593, 0.3830184],
    [-0.0459861, 0.3829945],
    [-0.0342261, 0.3829854],
    [-0.0225002, 0.3829883],
    [-0.0108293, 0.3830000],
    [0.0007656, 0.3830170],
    [0.0122636, 0.3830351],
    [0.0236444, 0.3830500],
    [0.0348880, 0.3830568],
    [0.0459754, 0.3830506],
    [0.0568879, 0.3830263],
    [0.0676082, 0.3829787],
    [0.0781195, 0.3829026],
    [0.0884063, 0.3827931],
    [0.0984537, 0.3826455],
    [0.1082485, 0.3824558],
    [0.1177779, 0.3822201],
    [0.1270308, 0.3819353],
    [0.1359969, 0.3815989],
    [0.1446674, 0.3812092],
    [0.1530346, 0.3807650],
    [0.1610923, 0.3802656],
    [0.1688355, 0.3797112],
    [0.1762609, 0.3791021],
    [0.1833667, 0.3784393],
    [0.1901525, 0.3777242],
    [0.1966196, 0.3769587],
    [0.2027707, 0.3761450],
    [0.2086101, 0.3752863],
    [0.2141435, 0.3743863],
    [0.2193775, 0.3734499],
    [0.2243198, 0.3724826],
    [0.2289790, 0.3714912],
    [0.2333639, 0.3704836],
    [0.2374834, 0.3694684],
    [0.2413460, 0.3684554],
    [0.2449597, 0.3674547],
    [0.2483308, 0.3664771],
    [0.2514643, 0.3655337],
    [0.2543651, 0.3646350],
    [0.2570425, 0.3637900],
    [0.2595144, 0.3630024],
    [0.2617761, 0.3622803],
    [0.2638183, 0.3616343],
    [0.2656105, 0.3610751],
    [0.2671400, 0.3606080],
    [0.2684135, 0.3602328],
    [0.2694493, 0.3599451],
    [0.2702699, 0.3597371],
    [0.2708997, 0.3595991],
    [0.2713652, 0.3595188],
    [0.2716969, 0.3594818],
    [0.2719312, 0.3594710],
    [0.2721081, 0.3594685],
    [0.2722442, 0.3594669],
    [0.2723364, 0.3595356],
    [0.2723903, 0.3597423],
    [0.2724313, 0.3600432],
    [0.2724856, 0.3603877],
    [0.2725725, 0.3607234],
];

/// The recovery, from the finish to the next catch.
#[rustfmt::skip]
#[expect(clippy::unreadable_literal, reason = "the table as the test prints it")]
pub const RECOVERY: [[f64; 2]; POINTS] = [
    [0.2725725, 0.3607234],
    [0.2727076, 0.3610187],
    [0.2728656, 0.3612177],
    [0.2730040, 0.3613196],
    [0.2730655, 0.3613596],
    [0.2729775, 0.3614007],
    [0.2726690, 0.3615057],
    [0.2721696, 0.3616767],
    [0.2714662, 0.3619178],
    [0.2705276, 0.3622382],
    [0.2693277, 0.3626438],
    [0.2678238, 0.3631346],
    [0.2659464, 0.3637007],
    [0.2637321, 0.3642721],
    [0.2612312, 0.3647818],
    [0.2584946, 0.3651924],
    [0.2555566, 0.3655063],
    [0.2524186, 0.3657623],
    [0.2491192, 0.3660090],
    [0.2457221, 0.3662784],
    [0.2422484, 0.3665947],
    [0.2386737, 0.3669858],
    [0.2350016, 0.3673930],
    [0.2312447, 0.3677825],
    [0.2273971, 0.3681656],
    [0.2234407, 0.3685552],
    [0.2193505, 0.3689637],
    [0.2151022, 0.3694008],
    [0.2106735, 0.3698731],
    [0.2060448, 0.3703832],
    [0.2012004, 0.3709289],
    [0.1961279, 0.3715018],
    [0.1908187, 0.3720873],
    [0.1852617, 0.3726734],
    [0.1794381, 0.3732607],
    [0.1733293, 0.3738499],
    [0.1669184, 0.3744403],
    [0.1601911, 0.3750302],
    [0.1531350, 0.3756169],
    [0.1457404, 0.3761971],
    [0.1379998, 0.3767668],
    [0.1299083, 0.3773221],
    [0.1214635, 0.3778588],
    [0.1126653, 0.3783731],
    [0.1035165, 0.3788614],
    [0.0940222, 0.3793209],
    [0.0841901, 0.3797492],
    [0.0740303, 0.3801447],
    [0.0635555, 0.3805067],
    [0.0527806, 0.3808350],
    [0.0417227, 0.3811305],
    [0.0304011, 0.3813944],
    [0.0188366, 0.3816285],
    [0.0070520, 0.3818350],
    [-0.0049290, 0.3820162],
    [-0.0170813, 0.3821746],
    [-0.0293795, 0.3823129],
    [-0.0417975, 0.3824338],
    [-0.0543092, 0.3825403],
    [-0.0668884, 0.3826416],
    [-0.0795080, 0.3827414],
    [-0.0921415, 0.3828405],
    [-0.1047643, 0.3829397],
    [-0.1173533, 0.3830400],
    [-0.1298883, 0.3831420],
    [-0.1423520, 0.3832469],
    [-0.1547899, 0.3833532],
    [-0.1674382, 0.3834537],
    [-0.1802048, 0.3835537],
    [-0.1927657, 0.3836652],
    [-0.2049657, 0.3837927],
    [-0.2169092, 0.3839329],
    [-0.2287281, 0.3840821],
    [-0.2404584, 0.3842396],
    [-0.2521057, 0.3844066],
    [-0.2636729, 0.3845867],
    [-0.2751647, 0.3847790],
    [-0.2865862, 0.3849822],
    [-0.2979427, 0.3851944],
    [-0.3092355, 0.3854135],
    [-0.3204179, 0.3856349],
    [-0.3313709, 0.3858521],
    [-0.3419292, 0.3860575],
    [-0.3519077, 0.3862451],
    [-0.3611243, 0.3864102],
    [-0.3694179, 0.3865506],
    [-0.3766634, 0.3866659],
    [-0.3827821, 0.3867574],
    [-0.3877480, 0.3868277],
    [-0.3915909, 0.3868797],
    [-0.3943940, 0.3869163],
    [-0.3962882, 0.3869407],
    [-0.3974414, 0.3869555],
    [-0.3980425, 0.3869335],
    [-0.3982278, 0.3868231],
    [-0.3980224, 0.3866802],
    [-0.3973876, 0.3865989],
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The legs start the drive before the catch, at a part of the drive,
    /// thus at a rate other than that of the tables the end of the recovery
    /// is not the table: the centre of mass is corrected there. Its speed
    /// then has no jump at the catch (measured: 0.02 % at the most). Without
    /// the correction it jumped by 55 % at 20 spm and 10 % at 36 spm.
    #[test]
    fn the_centre_has_one_speed_at_the_catch() {
        for rate in [20.0, 30.0, 36.0, 42.0, 50.0] {
            let share = drive_fraction(Sport::Rower, rate);
            let bow = |cycle: f64| rower_centre(cycle, share)[0];
            let step = 1.0e-7;
            let before = (bow(-step) - bow(-2.0 * step)) / step;
            let after = (bow(2.0 * step) - bow(step)) / step;
            let jump = (after - before).abs() / after.abs();
            println!(
                "{rate} spm: {before:.5} and {after:.5} m a cycle, {:.3} %",
                jump * 100.0
            );
            assert!(jump < 0.001, "{rate} spm: {before} {after}");
            assert!((bow(1.0e-9) - bow(-1.0e-9)).abs() < 1.0e-8);
        }
    }
}
