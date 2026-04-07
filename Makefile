# zsh-native-syntax top-level Makefile
# Orchestrates Rust engine build + C shim compilation

CARGO ?= cargo
CC ?= gcc
CFLAGS ?= -O2 -Wall -Wextra -fPIC -std=c11

# zsh source headers — override with: make ZSH_SRC=/path/to/zsh/Src
ZSH_SRC ?= zsh-src/Src
ZSH_INC = -I$(ZSH_SRC) -I$(ZSH_SRC)/Zle -I$(ZSH_SRC)/Modules -I$(ZSH_SRC)/..

# Platform detection
UNAME_S := $(shell uname -s)
ifeq ($(UNAME_S),Darwin)
	SHARED_EXT = dylib
	SHARED_FLAGS = -dynamiclib
else
	SHARED_EXT = so
	SHARED_FLAGS = -shared
endif

# Directories
RUST_DIR = rust-engine
C_DIR = c-shim
BUILD_DIR = build

# Rust static library
RUST_STATICLIB = $(RUST_DIR)/target/release/libzsh_native_syntax.a

# Output module
MODULE = $(BUILD_DIR)/zsh_native_syntax.$(SHARED_EXT)

# C sources
C_SRCS = $(C_DIR)/module.c $(C_DIR)/command_classify.c
C_OBJS = $(patsubst $(C_DIR)/%.c,$(BUILD_DIR)/%.o,$(C_SRCS))

.PHONY: all rust c-shim test test-rust test-integration bench clean install check-zsh-headers

all: rust c-shim

# Build Rust static library
rust:
	cd $(RUST_DIR) && $(CARGO) build --release

# Check that zsh headers exist before trying to compile C
check-zsh-headers:
	@if [ ! -f "$(ZSH_SRC)/zsh.h" ]; then \
		echo "ERROR: zsh source headers not found at $(ZSH_SRC)"; \
		echo "Run: make fetch-zsh-headers  OR  make ZSH_SRC=/path/to/zsh/Src"; \
		exit 1; \
	fi

# Build C module, linking against Rust static library
c-shim: check-zsh-headers rust
	mkdir -p $(BUILD_DIR)
	$(CC) $(CFLAGS) $(ZSH_INC) -I$(C_DIR) $(SHARED_FLAGS) \
		-Wl,--allow-shlib-undefined -Wl,-z,lazy \
		-o $(MODULE) \
		$(C_SRCS) \
		$(RUST_STATICLIB) \
		-lpthread -ldl -lm

# Fetch zsh source headers (for building the C shim)
fetch-zsh-headers:
	@if [ ! -d "zsh-src" ]; then \
		echo "Fetching zsh 5.9 source for headers..."; \
		curl -sL https://sourceforge.net/projects/zsh/files/zsh/5.9/zsh-5.9.tar.xz/download | tar xJ; \
		mv zsh-5.9 zsh-src; \
		cd zsh-src && ./configure --disable-gdbm --disable-pcre 2>/dev/null; \
		echo "zsh headers ready at zsh-src/Src/"; \
	else \
		echo "zsh-src already exists"; \
	fi

# Run Rust unit tests
test-rust:
	cd $(RUST_DIR) && $(CARGO) test

# Run integration tests (requires built module)
test-integration: c-shim
	@echo "Running integration tests..."
	@for f in tests/integration/test_*.zsh; do \
		echo "  Running $$f..."; \
		zsh "$$f" || exit 1; \
	done
	@echo "All integration tests passed."

# Run all tests
test: test-rust test-integration

# Run benchmarks
bench:
	cd $(RUST_DIR) && $(CARGO) bench

# Install to user module directory (override with: make install ZSH_MOD_DIR=/path)
ZSH_MOD_DIR ?= $(HOME)/.local/lib/zsh

install: c-shim
	@echo "Installing to $(ZSH_MOD_DIR)/"; \
	install -d "$(ZSH_MOD_DIR)"; \
	install -m 755 $(MODULE) "$(ZSH_MOD_DIR)/"; \
	install -m 644 zsh-native-syntax.plugin.zsh "$(ZSH_MOD_DIR)/"

# Clean everything
clean:
	cd $(RUST_DIR) && $(CARGO) clean
	rm -rf $(BUILD_DIR)
