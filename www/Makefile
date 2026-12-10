deploy:
	out=$$(nix build ..#www --no-link --print-out-paths) && \
	rclone sync --checksum $$out/ garage:comrak.ee/
