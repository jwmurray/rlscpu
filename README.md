# rlscpu

`rlscpu` reports CPU information on macOS, in the style of Linux's
[`lscpu`](https://man7.org/linux/man-pages/man1/lscpu.1.html). It supports both
Apple Silicon and Intel Macs, and has no dependencies beyond the standard
library.

## Why it needs two field sets

macOS splits CPU information across two disjoint sysctl namespaces. Intel Macs
populate `machdep.cpu.*` with vendor, family, model, stepping and feature flags.
Apple Silicon leaves every one of those keys absent, along with
`hw.cpufrequency*` and `hw.l3cachesize`, and describes the CPU through the
`hw.*` tree instead.

Reading a key the machine does not have yields silence rather than an error, so
a tool that assumes one namespace prints a column of blanks on the other. The
architecture is detected first, and only fields the machine actually reports are
printed.

Detection reads `hw.optional.arm64`, which describes the machine rather than the
running binary. `std::env::consts::ARCH` and `uname -m` both report `x86_64` for
an Intel build under Rosetta, which would take an Apple Silicon Mac down the
Intel path.

## Apple Silicon specifics

Cores and caches are reported **per performance level**, iterated over
`hw.nperflevels`. The clusters differ from one another, and the flat
`hw.l1dcachesize` family of keys describes only one of them — reporting those
alone states one cluster's cache sizes as if they were the whole machine's. On a
single-level part the qualifier is dropped.

Feature flags come from the whole `hw.optional.*` subtree, covering both the
modern `FEAT_*` names and the older top-level aliases (`neon`,
`armv8_1_atomics`). Tools differ over which spelling they report, and the union
is what a reader is likely to grep for. Keys holding a non-boolean value
(`caps`, `watchpoint`, `sme_max_svl_b`) and features reported as unsupported are
both filtered out by the same test.

CPU frequency is not reported on Apple Silicon at all: no sysctl exposes it, and
the clusters run at different clocks, so a single figure would mislead.

## Build

```bash
cargo build --release
cp target/release/rlscpu /usr/local/bin/
```

## Usage

```bash
$ rlscpu
Architecture: arm64
Byte Order: Little Endian
CPU(s): 18
On-line CPU(s): 18
Thread(s) per core: 1
Core(s) per socket: 18
Socket(s): 1
Vendor ID: Apple
Model name: Apple M5 Max
CPU family: 0xf76c5b1a
CPU subfamily: 5
Core(s) per perf level: 6 (Super), 12 (Performance)
L1d cache: 128K (Super), 64K (Performance)
L1i cache: 192K (Super), 128K (Performance)
L2 cache: 16384K (Super), 8192K (Performance)
Cache line size: 128B
Flags: advsimd advsimd_hpfpcvt aes afp armv8_1_atomics armv8_2_fhm armv8_2_sha3
       armv8_2_sha512 armv8_3_compnum armv8_crc32 armv8_gpi bf16 bti crc32 cssc
       csv2 csv3 dit dotprod dpb dpb2 ebf16 ecv fcma fhm flagm flagm2
       floatingpoint fp16 fp_syncexceptions fpac fpaccombine frintts hbc i8mm
       jscvt lrcpc lrcpc2 lse lse2 mte mte2 mte4 mte_canonical_tags
       mte_no_address_tags mte_store_only neon neon_fp16 neon_hpfp pacimp pauth
       pauth2 pmull rdm rpres sb sha1 sha256 sha3 sha512 sme sme2 sme2p1
       sme_b16b16 sme_b16f32 sme_bi32i32 sme_f16f16 sme_f16f32 sme_f32f32
       sme_f64f64 sme_i16i32 sme_i16i64 sme_i8i32 sve_b16b16 ucnormal_mem wfxt
```

## Tests

```bash
cargo test
```

The sysctl-reading layer is separated from the parsing and formatting, so
field selection, flag normalisation, per-level rendering and unit conversion are
covered by unit tests that run on any machine, including the Intel paths this
was not run on.

## Status

Verified on Apple Silicon. The Intel path is written against the documented
`machdep.cpu.*` keys and covered by unit tests, but has not been run on Intel
hardware.

## Prior art

The field set and output format follow
[`mlscpu`](https://github.com/pncnmnp/mlscpu) by Parth Parikh, an earlier macOS
`lscpu` written in Go. `rlscpu` is an independent Rust implementation rather
than a port; Apple Silicon support was contributed back to that project in
[pncnmnp/mlscpu#2](https://github.com/pncnmnp/mlscpu/pull/2).

## License

MIT — see [LICENSE](./LICENSE).
