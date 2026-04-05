#!/bin/bash

echo "🚀 Solana Program Build Script - solz-game-server"
echo "======================================================"

echo "📋 Current Rust version:"
rustc --version
cargo --version

echo ""
echo "🔧 Trying cargo build-sbf..."

# Try building with cargo build-sbf
if cargo build-sbf --manifest-path=programs/game_server/Cargo.toml --sbf-out-dir=target/deploy 2>&1; then
    echo "✅ Build successful with cargo build-sbf!"
    
    # Copy artifacts if they exist
    if [ -f "target/deploy/caps_wars_game_server.so" ]; then
        echo "✅ Artifact created at target/deploy/caps_wars_game_server.so"
    elif [ -f "target/release/libcaps_wars_game_server.so" ]; then
        cp target/release/libcaps_wars_game_server.so target/deploy/caps_wars_game_server.so
        echo "✅ Artifact copied to target/deploy/caps_wars_game_server.so"
    else
        echo "⚠️  Build succeeded but no .so file found"
        find target -name "*.so" -o -name "*.dylib" | head -5
    fi
else
    echo "❌ cargo build-sbf failed"
    
    echo ""
    echo "🔧 Trying regular cargo build..."
    
    # Fallback to regular cargo build
    if cargo build --release; then
        echo "✅ Regular build successful!"
        
        if [ -f "target/release/libcaps_wars_game_server.dylib" ]; then
            mkdir -p target/deploy
            cp target/release/libcaps_wars_game_server.dylib target/deploy/caps_wars_game_server.so
            echo "✅ Copied dylib as .so file (for testing only)"
        fi
    else
        echo "❌ Regular build also failed"
    fi
fi

echo ""
echo "📦 Artifacts in target/deploy directory:"
ls -la target/deploy/ 2>/dev/null || echo "No deploy directory"
