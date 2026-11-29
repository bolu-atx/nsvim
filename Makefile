# Builds NsVim from source and installs it for the current user.
#
#   make install                 # to ~/.local/share/nsvim, with the command in ~/.local/bin
#   make install PREFIX=/opt/x   # to /opt/x/share/nsvim and /opt/x/bin
#   make uninstall
#
# The program reads its interface from the NSH bundle next to it: `nsh/` on Linux, and
# `../Resources/nsh` on macOS. So the program and its bundle go to one folder, and the command in
# the bin folder is a short script that runs the program there. The build needs NSH 0.7 or later.

PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
LIBDIR ?= $(PREFIX)/share/nsvim

ifeq ($(shell uname -s),Darwin)
BUNDLE_DIR := Resources/nsh
else
BUNDLE_DIR := bin/nsh
endif

.PHONY: all build install uninstall

all: build

build:
	cargo build --release --locked
	rm -rf target/release-bundle
	nsh build --release -o target/release-bundle/$(BUNDLE_DIR)

install: build
	rm -rf $(LIBDIR)/bin $(LIBDIR)/Resources
	mkdir -p $(LIBDIR)/bin $(dir $(LIBDIR)/$(BUNDLE_DIR)) $(BINDIR)
	cp target/release/nsvim $(LIBDIR)/bin/nsvim
	cp -R target/release-bundle/$(BUNDLE_DIR) $(LIBDIR)/$(BUNDLE_DIR)
	printf '#!/bin/sh\nexec "%s/bin/nsvim" "$$@"\n' "$(LIBDIR)" > $(BINDIR)/nsvim
	chmod 755 $(BINDIR)/nsvim
	@echo "Installed $(BINDIR)/nsvim"
	@case ":$$PATH:" in *":$(BINDIR):"*) ;; *) echo "Add $(BINDIR) to PATH." ;; esac

uninstall:
	rm -rf $(LIBDIR)/bin $(LIBDIR)/Resources $(BINDIR)/nsvim
	@echo "Removed $(BINDIR)/nsvim"
