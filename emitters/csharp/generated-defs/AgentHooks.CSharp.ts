// Copyright (c) Microsoft. All rights reserved.

import {
  type Enum,
  getAutoDecoratorValue,
  type Model,
  type Program,
  setAutoDecorator,
  type Union,
} from "@typespec/compiler";

/** Override a declaration's generated C# type name without changing its schema name. */
export function getCsharpName(
  program: Program,
  target: Model | Enum | Union,
): string | undefined {
  return getAutoDecoratorValue(
    program,
    "AgentHooks.CSharp.csharpName",
    target,
  )?.["name"] as any;
}

/** Override a declaration's generated C# type name without changing its schema name. */
export function setCsharpName(
  program: Program,
  target: Model | Enum | Union,
  name: string,
): void {
  setAutoDecorator(program, "AgentHooks.CSharp.csharpName", target, {
    name: name,
  });
}
