// Copyright (c) Microsoft. All rights reserved.

import "@typespec/json-schema";
// The vector schema reuses spec types rather than copying them, and references
// keep the spec schema identities. The emitter also writes the spec schemas
// here; `pnpm generate` removes those copies.
import "../../spec/draft/schema/src/main.tsp";
import "./schema/src/vectors.tsp";
