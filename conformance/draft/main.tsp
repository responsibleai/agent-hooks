// Copyright (c) Microsoft. All rights reserved.

import "@typespec/json-schema";
// Spec types referenced by the vector schema. common.tsp supplies the spec
// namespace @baseUri, so references keep the spec schema identities. The emitter
// also writes these spec schemas here; `pnpm generate` removes those copies.
import "../../spec/draft/schema/src/common.tsp";
import "../../spec/draft/schema/src/interception-point.tsp";
import "./schema/src/vectors.tsp";
