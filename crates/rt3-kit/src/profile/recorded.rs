//! What the three supported installations hold, as recorded on the owner's
//! roots on 2026-12-24 (`docs/evidence/profile-resolver-v1.md`): counts and
//! digests, no content. A root is known by these and by nothing else.

use super::{Digest, Rules};

/// One part of one profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartRecord {
    pub files: usize,
    pub sha256: Digest,
}

/// One profile's parts, in the order of [`Part::ALL`](super::Part::ALL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub parts: [PartRecord; 4],
}

/// The profiles, in the order of [`Profile::ALL`](super::Profile::ALL), and
/// the executables of the two rules revisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Records {
    pub profiles: [Record; 3],
    pub executables: [(Rules, Digest); 2],
}

const fn part(files: usize, sha256: &str) -> PartRecord {
    PartRecord {
        files,
        sha256: Digest::from_hex(sha256),
    }
}

// The core patch leaves the typed data as it was.
const CARGO: PartRecord = part(
    41,
    "80ec682fbd37664924cda8cf1bb96bd9b4e344d29a15d4676c73caaecf6782de",
);
const BUILDINGS: PartRecord = part(
    257,
    "6acbe864860c2add918cc1a0f60c3f8bc4910d383c9cc37c6161027cf7638bd7",
);
const VEHICLES: PartRecord = part(
    259,
    "1c64ae7b431ae149e55d34cb9d6c9f49a52c88df6d6a3f83263ac1c435c8327a",
);

pub const RECORDS: Records = Records {
    profiles: [
        Record {
            parts: [
                CARGO,
                BUILDINGS,
                VEHICLES,
                part(
                    0,
                    "56e651ed859b3e507fd43d724961b3a5a7afdc1451b765348d57982c8bf11e68",
                ),
            ],
        },
        Record {
            parts: [
                CARGO,
                BUILDINGS,
                VEHICLES,
                part(
                    4,
                    "4eb6be1030b8b26a2e047686ca73793f156bb51de0eeeadfd3b2a6bd16b16fb8",
                ),
            ],
        },
        Record {
            parts: [
                part(
                    51,
                    "062efe2b55101bfb677d647c34c80326bb4051fd4a78ad751fc271141de4179e",
                ),
                part(
                    277,
                    "31fe6f33af869ddb5be49a37037f3fe3c9aa65a54eff0c4b4d33b0a1c826a4e5",
                ),
                part(
                    311,
                    "df3f3cefd97ec74a32a4f6a0b8c0bfeff937d26284ab8e87d08ba1b0a2fddfd8",
                ),
                part(
                    27,
                    "de3a1392e7ad9e463a6117070ffa51f459a5e0113a44abe1d056ace9430ea156",
                ),
            ],
        },
    ],
    executables: [
        (
            Rules::V105,
            Digest::from_hex("accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2"),
        ),
        (
            Rules::Community106,
            Digest::from_hex("1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6"),
        ),
    ],
};
