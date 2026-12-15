// Copyright (c) Microsoft. All rights reserved.

import "@typespec/json-schema";
// The vector schema reuses spec types rather than copying them, and references
// keep the spec schema identities. The emitter also writes the spec schemas
// to the scratch output; only vectors.schema.json is the conformance schema.
import "../../spec/0.8/schema/src/main.tsp";
import "./schema/src/vectors.tsp";
