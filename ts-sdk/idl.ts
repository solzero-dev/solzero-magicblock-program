import type { Idl } from "@coral-xyz/anchor";

// Minimal IDL subset for the SOL ZERO Magicblock program.
// Update `VITE_CAPS_WARS_PROGRAM_ID` after deploying the program.
export const CAPS_WARS_IDL: Idl = {
  version: "0.1.0",
  name: "caps_wars_game_server",
  instructions: [
    {
      name: "initialize_match",
      discriminator: [156, 133, 52, 179, 176, 29, 64, 124],
      accounts: [
        {
          name: "match_state",
          writable: true,
          pda: {
            seeds: [
              { kind: "const", value: [109, 97, 116, 99, 104] }, // b"match"
              { kind: "arg", path: "room_id" },
            ],
          },
        },
        {
          name: "match_stream",
          writable: true,
          pda: {
            seeds: [
              { kind: "const", value: [115, 116, 114, 101, 97, 109] }, // b"stream"
              { kind: "arg", path: "room_id" },
            ],
          },
        },
        { name: "payer", writable: true, signer: true },
        { name: "system_program", address: "11111111111111111111111111111111" },
      ],
      args: [
        { name: "room_id", type: "string" },
        { name: "seed", type: "u64" },
      ],
    },
    {
      name: "stream_update_player",
      discriminator: [57, 107, 190, 223, 23, 205, 25, 98],
      accounts: [
        { name: "payer", writable: true, signer: true },
        {
          name: "match_stream",
          writable: true,
          pda: {
            seeds: [
              { kind: "const", value: [115, 116, 114, 101, 97, 109] }, // b"stream"
              { kind: "arg", path: "room_id" },
            ],
          },
        },
      ],
      args: [
        { name: "room_id", type: "string" },
        { name: "player", type: "pubkey" },
        { name: "position", type: { defined: { name: "Vec3" } } },
        { name: "rotation", type: { defined: { name: "Quat" } } },
        { name: "animation", type: "u8" },
      ],
    },
    {
      name: "stream_cast_skill",
      discriminator: [213, 185, 143, 95, 110, 165, 156, 199],
      accounts: [
        { name: "payer", writable: true, signer: true },
        {
          name: "match_stream",
          writable: true,
          pda: {
            seeds: [
              { kind: "const", value: [115, 116, 114, 101, 97, 109] }, // b"stream"
              { kind: "arg", path: "room_id" },
            ],
          },
        },
      ],
      args: [
        { name: "room_id", type: "string" },
        { name: "player", type: "pubkey" },
        { name: "kind", type: "u8" },
        { name: "dir", type: { defined: { name: "Vec3" } } },
      ],
    },
    {
      name: "delegate_match",
      discriminator: [30, 116, 9, 69, 147, 61, 133, 238],
      accounts: [
        { name: "payer", writable: true, signer: true },
        { name: "buffer_pda", writable: true },
        { name: "delegation_record_pda", writable: true },
        { name: "delegation_metadata_pda", writable: true },
        { name: "pda", writable: true },
        { name: "owner_program" },
        { name: "delegation_program" },
        { name: "system_program", address: "11111111111111111111111111111111" },
      ],
      args: [{ name: "room_id", type: "string" }],
    },
    {
      name: "delegate_stream",
      discriminator: [97, 19, 34, 11, 123, 228, 197, 162],
      accounts: [
        { name: "payer", writable: true, signer: true },
        { name: "buffer_pda", writable: true },
        { name: "delegation_record_pda", writable: true },
        { name: "delegation_metadata_pda", writable: true },
        { name: "pda", writable: true },
        { name: "owner_program" },
        { name: "delegation_program" },
        { name: "system_program", address: "11111111111111111111111111111111" },
      ],
      args: [{ name: "room_id", type: "string" }],
    },
    {
      name: "undelegate_match",
      discriminator: [142, 117, 126, 27, 242, 11, 103, 14],
      accounts: [
        { name: "payer", writable: true, signer: true },
        {
          name: "match_state",
          writable: true,
          pda: {
            seeds: [
              { kind: "const", value: [109, 97, 116, 99, 104] }, // b"match"
              { kind: "arg", path: "room_id" },
            ],
          },
        },
        // Magicblock "commit" macro required accounts.
        { name: "magic_context" },
        { name: "magic_program" },
      ],
      args: [{ name: "room_id", type: "string" }],
    },
  ],
  accounts: [
    {
      name: "MatchState",
      discriminator: [250, 209, 137, 70, 235, 96, 121, 216],
      type: {
        kind: "struct",
        fields: [
          { name: "host", type: "pubkey" },
          { name: "room_id", type: "string" },
          { name: "seed", type: "u64" },
          { name: "created_at", type: "i64" },
          { name: "wave_number", type: "u32" },
          { name: "enemies_remaining", type: "u32" },
          { name: "player_count", type: "u16" },
        ],
      },
    },
    {
      name: "MatchStream",
      discriminator: [176, 25, 43, 120, 9, 14, 21, 233],
      type: {
        kind: "struct",
        fields: [
          { name: "host", type: "pubkey" },
          { name: "room_id", type: "string" },
          { name: "seq", type: "u64" },
          { name: "kind", type: "u8" },
          { name: "player", type: "pubkey" },
          { name: "position", type: { defined: { name: "Vec3" } } },
          { name: "rotation", type: { defined: { name: "Quat" } } },
          { name: "animation", type: "u8" },
          { name: "skill_kind", type: "u8" },
          { name: "skill_dir", type: { defined: { name: "Vec3" } } },
          { name: "timestamp", type: "i64" },
        ],
      },
    },
  ],
  types: [
    {
      name: "Vec3",
      type: {
        kind: "struct",
        fields: [
          { name: "x", type: "f32" },
          { name: "y", type: "f32" },
          { name: "z", type: "f32" },
        ],
      },
    },
    {
      name: "Quat",
      type: {
        kind: "struct",
        fields: [
          { name: "x", type: "f32" },
          { name: "y", type: "f32" },
          { name: "z", type: "f32" },
          { name: "w", type: "f32" },
        ],
      },
    },
    {
      name: "MatchState",
      type: {
        kind: "struct",
        fields: [
          { name: "host", type: "pubkey" },
          { name: "room_id", type: "string" },
          { name: "seed", type: "u64" },
          { name: "created_at", type: "i64" },
          { name: "wave_number", type: "u32" },
          { name: "enemies_remaining", type: "u32" },
          { name: "player_count", type: "u16" },
        ],
      },
    },
    {
      name: "MatchStream",
      type: {
        kind: "struct",
        fields: [
          { name: "host", type: "pubkey" },
          { name: "room_id", type: "string" },
          { name: "seq", type: "u64" },
          { name: "kind", type: "u8" },
          { name: "player", type: "pubkey" },
          { name: "position", type: { defined: { name: "Vec3" } } },
          { name: "rotation", type: { defined: { name: "Quat" } } },
          { name: "animation", type: "u8" },
          { name: "skill_kind", type: "u8" },
          { name: "skill_dir", type: { defined: { name: "Vec3" } } },
          { name: "timestamp", type: "i64" },
        ],
      },
    },
  ],
} as any;
