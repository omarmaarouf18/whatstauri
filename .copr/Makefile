# COPR "make_srpm" source method. COPR runs:
#   make -f .copr/Makefile srpm outdir=<dir> spec=<path>
# It packs the source and every crate (vendored), so the build itself runs offline,
# and numbers the release from the git history so every new commit is an update.
# Windows-only crates are emptied (never compiled on Linux): ~40 MB instead of ~85 MB.
TOP     := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
outdir  ?= $(TOP)
NAME    := whatstauri

srpm:
	dnf -y install --setopt=install_weak_deps=False git cargo rpm-build tar gzip
	git config --global --add safe.directory '*'
	mkdir -p $(outdir)
	cd $(TOP) && \
	VERSION=$$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1) && \
	RELEASE=$$(git rev-list --count HEAD).g$$(git rev-parse --short HEAD) && \
	git archive --format=tar.gz --prefix=$(NAME)-$$VERSION/ -o $(outdir)/$(NAME)-$$VERSION.tar.gz HEAD && \
	cargo vendor --locked --versioned-dirs vendor > /dev/null && \
	for d in vendor/windows* vendor/winapi* vendor/webview2*; do \
	  [ -d "$$d" ] || continue; \
	  find "$$d" -mindepth 1 -maxdepth 1 ! -name Cargo.toml ! -name .cargo-checksum.json -exec rm -rf {} +; \
	  mkdir -p "$$d/src" && : > "$$d/src/lib.rs"; \
	  sed -i 's/"files":{[^}]*}/"files":{}/' "$$d/.cargo-checksum.json"; \
	done && \
	tar -czf $(outdir)/$(NAME)-$$VERSION-vendor.tar.gz vendor && \
	rm -rf vendor && \
	sed -e "s/^Version:.*/Version:        $$VERSION/" \
	    -e "s/^Release:.*/Release:        $$RELEASE%{?dist}/" \
	    $(NAME).spec > $(outdir)/$(NAME).spec && \
	rpmbuild -bs --define "_sourcedir $(outdir)" --define "_srcrpmdir $(outdir)" $(outdir)/$(NAME).spec
