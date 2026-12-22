ROOT:=$(shell git rev-parse --show-toplevel)
COMMIT:=$(shell git rev-parse --short HEAD)
MIN_RUNS:=25

src/scanners.rs: src/scanners.re
	re2rust -W -Werror -i --no-generation-date -o $@ $<
	cargo fmt

FUZZ_JOBS:=6
FUZZ_ARGS:=

public-api:
	nix develop ${ROOT}#api-nightly -c cargo public-api --all-features -s > ${ROOT}/public-api.txt

semver-checks:
	nix develop ${ROOT}#api-nightly -c cargo semver-checks

FUZZ_SANITIZER:=none
FUZZ_BUILD_ARGS:=
FUZZ_WORK:=RUSTFLAGS=-Cinstrument-coverage LLVM_PROFILE_FILE=/dev/null

fuzz-build-%:
	cd ${ROOT}/fuzz && \
	${FUZZ_ENV} cargo fuzz build --sanitizer ${FUZZ_SANITIZER} ${FUZZ_BUILD_ARGS} $*

fuzz-%:
	cd ${ROOT}/fuzz && \
	${FUZZ_ENV} cargo fuzz run -j${FUZZ_JOBS} --sanitizer ${FUZZ_SANITIZER} ${FUZZ_BUILD_ARGS} $* -- ${FUZZ_TARGET_ARGS} ${FUZZ_ARGS}

fuzz-sourcepos fuzz-commonmark_roundtrip fuzz-commonmark_constructed: FUZZ_TARGET_ARGS:=-dict=${ROOT}/fuzz/sourcepos.dict
fuzz-quadratic fuzz-build-quadratic: FUZZ_ENV:=${FUZZ_WORK}

fuzz-test:
	cd ${ROOT}/fuzz && \
	${FUZZ_WORK} cargo test --release --locked --test work --test scaling

bench:
	cargo build --release
	(cd vendor/cmark-gfm/; make bench PROG=../../target/release/comrak)

binaries: build-comrak-branch build-comrak-main build-cmark-gfm build-pulldown-cmark build-markdown-it

build-comrak-branch:
	cargo build --release --bin comrak --no-default-features --features cli
	cp ${ROOT}/target/release/comrak ${ROOT}/benches/comrak-${COMMIT}

build-comrak-main:
	git clone https://github.com/kivikakk/comrak.git --depth 1 --single-branch ${ROOT}/vendor/comrak || true
	cd ${ROOT}/vendor/comrak && \
	git fetch && \
	git checkout . && \
	git checkout origin/main && \
	cargo build --release --bin comrak --no-default-features --features cli && \
	cp ./target/release/comrak ${ROOT}/benches/comrak-main

build-cmark-gfm:
	cd ${ROOT}/vendor/cmark-gfm && \
	make && \
	cp build/src/cmark-gfm ${ROOT}/benches/cmark-gfm

build-markdown-it:
	cd ${ROOT}/vendor/markdown-it && \
	cargo build --release --no-default-features && \
	cp target/release/markdown-it ${ROOT}/benches/markdown-it

build-pulldown-cmark:
	cd ${ROOT}/vendor/pulldown-cmark && \
	cargo build --release && \
	cp target/release/pulldown-cmark ${ROOT}/benches/pulldown-cmark

bench-comrak: build-comrak-branch
	cd benches && \
	hyperfine --warmup 3 --min-runs ${MIN_RUNS} -L binary comrak-${COMMIT} './bench.sh ./{binary}'

bench-comrak-vs-main: build-comrak-branch build-comrak-main
	cd benches && \
	hyperfine --warmup 10 --min-runs ${MIN_RUNS} -L binary comrak-${COMMIT},comrak-main './bench.sh ./{binary}' --export-markdown ${ROOT}/bench-output.md &&\
	echo "\n\nRun on" `date -u` >> ${ROOT}/bench-output.md

bench-all: binaries
	cd benches && \
	hyperfine --warmup 10 --min-runs ${MIN_RUNS} -L binary comrak-${COMMIT},comrak-main,pulldown-cmark,cmark-gfm,markdown-it './bench.sh ./{binary}' --export-markdown ${ROOT}/bench-output.md &&\
	echo "\n\nRun on" `date -u` >> ${ROOT}/bench-output.md

benches/samply-bench-input.md:
	cat ${ROOT}/vendor/progit/*/*/*.markdown > $@

SAMPLY_OPTIONS:=-r 10000 --iteration-count 20 --reuse-threads
SAMPLY_COMRAK_ARGS:=benches/samply-bench-input.md -o /dev/null

samply-comrak-branch: benches/samply-bench-input.md build-comrak-branch
	cat ${ROOT}/vendor/progit/*/*/*.markdown > benches/samply-bench-input.md
	samply record -o profile-branch.json.gz ${SAMPLY_OPTIONS}         ${ROOT}/benches/comrak-${COMMIT} ${SAMPLY_COMRAK_ARGS}

samply-comrak-main: benches/samply-bench-input.md build-comrak-main
	cat ${ROOT}/vendor/progit/*/*/*.markdown > benches/samply-bench-input.md
	samply record -o profile-main.json.gz   ${SAMPLY_OPTIONS} -P 3001 ${ROOT}/benches/comrak-main      ${SAMPLY_COMRAK_ARGS}
