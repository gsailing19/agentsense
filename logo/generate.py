#!/usr/bin/env python3
"""
AgentSense Logo Generator
Generates all required macOS/iOS app icon sizes from source SVGs.
macOS icon requirements (Apple HIG 2025 / Liquid Glass):
  - 16x16 @1x (16px)    - menu bar, title bar
  - 16x16 @2x (32px)
  - 32x32 @1x (32px)    - Finder sidebar, list view
  - 32x32 @2x (64px)
  - 128x128 @1x (128px) - Finder icon view
  - 128x128 @2x (256px)
  - 256x256 @1x (256px) - Quick Look, Get Info
  - 256x256 @2x (512px)
  - 512x512 @1x (512px) - Dock, Launchpad
  - 512x512 @2x (1024px) - App Store submission
  - icon.icns (macOS bundle)
  - icon.ico (Windows, for Tauri cross-platform)
  - icon.png (512px master, for Tauri)

Usage:
  python3 generate.py          # Generate all files
  python3 generate.py --svg    # Generate only SVGs
  python3 generate.py --png    # Generate only PNGs
  python3 generate.py --icns   # Generate only .icns

Dependencies:
  pip install cairosvg Pillow
"""

import os
import sys
import subprocess
from pathlib import Path

BASE = Path(__file__).parent
SVG_DIR = BASE / "svg"
PNG_DIR = BASE / "png"
ICNS_DIR = BASE / "icns"
ICO_DIR = BASE / "ico"

# Source SVGs
SVG_ADAPTIVE = SVG_DIR / "agentsense-logo.svg"
SVG_DARK = SVG_DIR / "agentsense-logo-dark.svg"
SVG_LIGHT = SVG_DIR / "agentsense-logo-light.svg"

# macOS icon sizes: (logical_pt, pixel_size, filename)
# For @1x: pt == px. For @2x: px = pt * 2
ICON_SIZES = [
    (16, 16, "16x16.png"),
    (16, 32, "16x16@2x.png"),
    (32, 32, "32x32.png"),
    (32, 64, "32x32@2x.png"),
    (128, 128, "128x128.png"),
    (128, 256, "128x128@2x.png"),
    (256, 256, "256x256.png"),
    (256, 512, "256x256@2x.png"),
    (512, 512, "512x512.png"),
    (512, 1024, "512x512@2x.png"),
]

# .icns internal components (OSType: size)
ICNS_COMPONENTS = [
    ("ic08", 256),
    ("ic09", 512),
    ("ic10", 1024),
    ("ic11", 32),
    ("ic12", 64),
    ("ic13", 256),
    ("ic14", 512),
    ("ic07", 128),
]


def ensure_dirs():
    for d in [PNG_DIR, ICNS_DIR, ICO_DIR]:
        d.mkdir(parents=True, exist_ok=True)


def svg_to_png(svg_path, png_path, size):
    """Convert SVG to PNG at given pixel size using cairosvg."""
    try:
        import cairosvg
        cairosvg.svg2png(
            url=str(svg_path),
            write_to=str(png_path),
            output_width=size,
            output_height=size,
        )
        return True
    except ImportError:
        print("  cairosvg not installed, trying rsvg-convert...")
        try:
            subprocess.run(
                ["rsvg-convert", "-w", str(size), "-h", str(size),
                 "-o", str(png_path), str(svg_path)],
                check=True
            )
            return True
        except (subprocess.CalledProcessError, FileNotFoundError):
            print(f"  ERROR: Install cairosvg: pip install cairosvg")
            return False


def generate_pngs(source_svg, variant_name):
    """Generate all PNG sizes from a source SVG."""
    print(f"\n{'='*60}")
    print(f"Generating PNGs: {variant_name}")
    print(f"Source: {source_svg.name}")
    print(f"{'='*60}")

    for pt, px, filename in ICON_SIZES:
        out_path = PNG_DIR / f"{variant_name}-{filename}" if variant_name else PNG_DIR / filename
        print(f"  {filename} ({px}×{px}px)...", end=" ")
        if svg_to_png(source_svg, out_path, px):
            print("OK")
        else:
            print("FAILED")

    # Also generate master icon.png (512px, for Tauri)
    master = PNG_DIR / ("icon.png" if not variant_name else f"{variant_name}-icon.png")
    if not master.exists() or variant_name:
        print(f"  icon.png (512×512px)...", end=" ")
        if svg_to_png(source_svg, master, 512):
            print("OK")
        else:
            print("FAILED")


def generate_icns():
    """Generate .icns file from PNG components using macOS iconutil."""
    print(f"\n{'='*60}")
    print("Generating .icns for macOS")
    print(f"{'='*60}")

    iconset = BASE / "icon.iconset"
    iconset.mkdir(exist_ok=True)

    # Note: macOS expects specific filenames in the iconset
    # Modern naming: icon_<size>x<size>.png and icon_<size>x<size>@2x.png
    mappings = {
        "icon_16x16.png": (PNG_DIR / "16x16.png", 16),
        "icon_16x16@2x.png": (PNG_DIR / "16x16@2x.png", 32),
        "icon_32x32.png": (PNG_DIR / "32x32.png", 32),
        "icon_32x32@2x.png": (PNG_DIR / "32x32@2x.png", 64),
        "icon_128x128.png": (PNG_DIR / "128x128.png", 128),
        "icon_128x128@2x.png": (PNG_DIR / "128x128@2x.png", 256),
        "icon_256x256.png": (PNG_DIR / "256x256.png", 256),
        "icon_256x256@2x.png": (PNG_DIR / "256x256@2x.png", 512),
        "icon_512x512.png": (PNG_DIR / "512x512.png", 512),
        "icon_512x512@2x.png": (PNG_DIR / "512x512@2x.png", 1024),
    }

    for name, (src_path, size) in mappings.items():
        dest = iconset / name
        if src_path.exists():
            import shutil
            shutil.copy2(src_path, dest)
            print(f"  {name} OK")
        else:
            # Generate on the fly
            print(f"  {name} (generating {size}×{size}px)...", end=" ")
            if svg_to_png(SVG_ADAPTIVE, dest, size):
                print("OK")
            else:
                print("FAILED")

    # Use iconutil to create .icns (macOS only)
    icns_path = ICNS_DIR / "icon.icns"
    try:
        subprocess.run(
            ["iconutil", "-c", "icns", "-o", str(icns_path), str(iconset)],
            check=True
        )
        print(f"\n  icon.icns created: {icns_path}")
    except (subprocess.CalledProcessError, FileNotFoundError):
        print("\n  iconutil not available (non-macOS or missing Xcode)")
        print("  Creating .icns manually from PNG files...")
        _create_icns_manual(icns_path)

    # Cleanup iconset
    import shutil
    shutil.rmtree(iconset)


def _create_icns_manual(icns_path):
    """Manual .icns creation (fallback for non-macOS)."""
    # .icns format is complex. For cross-platform, we copy the largest PNG
    # and note that macOS users should use iconutil.
    import shutil
    largest = PNG_DIR / "512x512@2x.png"  # 1024px
    if not largest.exists():
        largest = PNG_DIR / "512x512.png"
    if largest.exists():
        shutil.copy2(largest, icns_path.with_suffix(".png"))
        print(f"  Fallback: copied {largest.name} as PNG for manual .icns creation")
    print(f"  On macOS, run: iconutil -c icns -o icon.icns icon.iconset/")


def generate_ico():
    """Generate .ico for Windows."""
    print(f"\n{'='*60}")
    print("Generating .ico for Windows")
    print(f"{'='*60}")

    try:
        from PIL import Image
        png_256 = PNG_DIR / "256x256.png"
        if png_256.exists():
            img = Image.open(png_256)
            ico_path = ICO_DIR / "icon.ico"
            # Save with multiple sizes for best Windows compatibility
            img.save(ico_path, format="ICO", sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)])
            print(f"  icon.ico created: {ico_path}")
        else:
            print("  256x256.png not found, generating first...")
            if svg_to_png(SVG_ADAPTIVE, PNG_DIR / "256x256.png", 256):
                generate_ico()
    except ImportError:
        print("  Pillow not installed. Skipping .ico generation.")
        print("  Install: pip install Pillow")


def copy_to_app():
    """Copy generated icons to the Tauri app icons directory."""
    app_icons = Path(__file__).resolve().parent.parent / "app/src-tauri/icons"
    if not app_icons.exists():
        print(f"  App icons dir not found: {app_icons}")
        return

    print(f"\n{'='*60}")
    print("Copying icons to Tauri app")
    print(f"{'='*60}")

    import shutil
    copies = [
        (PNG_DIR / "32x32.png", app_icons / "32x32.png"),
        (PNG_DIR / "128x128.png", app_icons / "128x128.png"),
        (PNG_DIR / "128x128@2x.png", app_icons / "128x128@2x.png"),
        (PNG_DIR / "icon.png", app_icons / "icon.png"),
        (ICNS_DIR / "icon.icns", app_icons / "icon.icns"),
        (ICO_DIR / "icon.ico", app_icons / "icon.ico"),
    ]

    for src, dest in copies:
        if src.exists():
            shutil.copy2(src, dest)
            print(f"  {dest.name} OK")
        else:
            print(f"  {dest.name} MISSING (source not found)")


def main():
    import argparse
    parser = argparse.ArgumentParser(description="AgentSense Logo Generator")
    parser.add_argument("--svg", action="store_true", help="SVG files only (already generated)")
    parser.add_argument("--png", action="store_true", help="PNG files only")
    parser.add_argument("--icns", action="store_true", help=".icns file only")
    parser.add_argument("--ico", action="store_true", help=".ico file only")
    parser.add_argument("--copy", action="store_true", help="Copy to Tauri app")
    parser.add_argument("--all", action="store_true", help="Generate everything (default)")
    args = parser.parse_args()

    do_all = args.all or not any([args.svg, args.png, args.icns, args.ico, args.copy])
    do_svg = args.svg or do_all
    do_png = args.png or do_all
    do_icns = args.icns or do_all
    do_ico = args.ico or do_all
    do_copy = args.copy or do_all

    ensure_dirs()

    if do_svg:
        print("SVG files are pre-generated in svg/ directory.")
        for svg in [SVG_ADAPTIVE, SVG_DARK, SVG_LIGHT]:
            if svg.exists():
                print(f"  {svg.name} ✓")

    if do_png:
        # Generate main adaptive set
        generate_pngs(SVG_ADAPTIVE, None)
        # Generate dark variant set
        generate_pngs(SVG_DARK, "dark")
        # Generate light variant set
        generate_pngs(SVG_LIGHT, "light")

    if do_icns:
        generate_icns()

    if do_ico:
        generate_ico()

    if do_copy:
        copy_to_app()

    print(f"\n{'='*60}")
    print("All done! Files generated in:")
    print(f"  SVG:  {SVG_DIR}")
    print(f"  PNG:  {PNG_DIR}")
    print(f"  ICNS: {ICNS_DIR}")
    print(f"  ICO:  {ICO_DIR}")
    print(f"{'='*60}")


if __name__ == "__main__":
    main()
