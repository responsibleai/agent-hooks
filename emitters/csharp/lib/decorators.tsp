// Copyright (c) Microsoft. All rights reserved.

import "../dist/emitter.js";

using TypeSpec.Reflection;

namespace AgentHooks.CSharp;

/**
 * Override a declaration's generated C# type name without changing its schema name.
 *
 * @param name The C# type name.
 */
extern dec csharpName(
  target: TypeSpec.Reflection.Model | TypeSpec.Reflection.Enum | TypeSpec.Reflection.Union,
  name: valueof string,
);
