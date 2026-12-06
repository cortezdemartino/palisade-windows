# Frozen contract validation

Both Git trees retain manifest blob `097b48339909fefb496cade0936f6f3bd9d1f552`. The canonical Web `contract --candidate 1a5abe73be2c071c316c5cd8701edc394facf61a` returned six matching sources, nine matching fixture families, manifest SHA-256 `f9ac9d835333e341907ae63f2d2a497ef4944607ea60fc344e81ad64115606b0`, and no problems. Windows verifies all 30 unique cases. A checkout rule now keeps the exact LF bytes, and a regression assertion hashes the on-disk file directly. The frozen Git blob, v1/v2/v3 sources, fixtures and case inventory are unchanged.
