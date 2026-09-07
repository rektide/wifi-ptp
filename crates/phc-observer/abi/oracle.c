/* Independent C oracle. Definitions come from the hash-pinned Linux header,
 * never from a Rust declaration or a restatement of its expected constants.
 * Compile only: the .ptp_abi section can be checked without executing a target.
 */
#include <stddef.h>
#include PTP_HEADER

struct entry {
    char name[64];
    unsigned long long value;
};
_Static_assert(sizeof(struct entry) == 72, "oracle record size");
_Static_assert(offsetof(struct entry, value) == 64, "oracle record offset");

#define STRUCT(t) {#t ".size", sizeof(struct t)}, {#t ".align", _Alignof(struct t)}
#define FIELD(t, f) {#t "." #f ".offset", offsetof(struct t, f)}, \
                    {#t "." #f ".size", sizeof(((struct t *)0)->f)}
#define SIGN(t, f) {#t "." #f ".signed", ((__typeof__(((struct t *)0)->f))-1 < 0)}
#define CONSTANT(c) {#c, c}

__attribute__((section(".ptp_abi"), used))
const struct entry ptp_abi[] = {
    STRUCT(ptp_clock_time),
    FIELD(ptp_clock_time, sec), SIGN(ptp_clock_time, sec),
    FIELD(ptp_clock_time, nsec), SIGN(ptp_clock_time, nsec),
    FIELD(ptp_clock_time, reserved), SIGN(ptp_clock_time, reserved),
    STRUCT(ptp_clock_caps),
    FIELD(ptp_clock_caps, max_adj), SIGN(ptp_clock_caps, max_adj),
    FIELD(ptp_clock_caps, n_alarm), FIELD(ptp_clock_caps, n_ext_ts),
    FIELD(ptp_clock_caps, n_per_out), FIELD(ptp_clock_caps, pps),
    FIELD(ptp_clock_caps, n_pins), FIELD(ptp_clock_caps, cross_timestamping),
    FIELD(ptp_clock_caps, adjust_phase), FIELD(ptp_clock_caps, max_phase_adj),
    FIELD(ptp_clock_caps, rsv),
    STRUCT(ptp_sys_offset_precise),
    FIELD(ptp_sys_offset_precise, device), FIELD(ptp_sys_offset_precise, sys_realtime),
    FIELD(ptp_sys_offset_precise, sys_monoraw), FIELD(ptp_sys_offset_precise, rsv),
    STRUCT(ptp_sys_offset_extended),
    FIELD(ptp_sys_offset_extended, n_samples), SIGN(ptp_sys_offset_extended, n_samples),
    FIELD(ptp_sys_offset_extended, clockid), SIGN(ptp_sys_offset_extended, clockid),
    FIELD(ptp_sys_offset_extended, rsv), FIELD(ptp_sys_offset_extended, ts),
    CONSTANT(PTP_MAX_SAMPLES), CONSTANT(PTP_CLOCK_GETCAPS),
    CONSTANT(PTP_SYS_OFFSET_PRECISE), CONSTANT(PTP_SYS_OFFSET_EXTENDED),
};
