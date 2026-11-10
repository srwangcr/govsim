import { z } from "zod";

export type Expr =
  | { op: "const"; value: number }
  | { op: "var"; name: string }
  | { op: "add"; lhs: Expr; rhs: Expr }
  | { op: "sub"; lhs: Expr; rhs: Expr }
  | { op: "mul"; lhs: Expr; rhs: Expr }
  | { op: "div"; lhs: Expr; rhs: Expr }
  | { op: "min"; args: Expr[] }
  | { op: "max"; args: Expr[] }
  | { op: "clamp"; value: Expr; min: Expr; max: Expr }
  | { op: "gt"; lhs: Expr; rhs: Expr }
  | { op: "gte"; lhs: Expr; rhs: Expr }
  | { op: "lt"; lhs: Expr; rhs: Expr }
  | { op: "lte"; lhs: Expr; rhs: Expr }
  | { op: "eq"; lhs: Expr; rhs: Expr }
  | { op: "if"; cond: Expr; then: Expr; else: Expr };

export const ExprSchema: z.ZodType<Expr> = z.lazy(() =>
  z.discriminatedUnion("op", [
    z.object({ op: z.literal("const"), value: z.number().finite() }).strict(),
    z.object({ op: z.literal("var"), name: z.string().min(1) }).strict(),
    z.object({ op: z.literal("add"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("sub"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("mul"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("div"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z
      .object({ op: z.literal("min"), args: z.array(ExprSchema).min(1) })
      .strict(),
    z
      .object({ op: z.literal("max"), args: z.array(ExprSchema).min(1) })
      .strict(),
    z
      .object({
        op: z.literal("clamp"),
        value: ExprSchema,
        min: ExprSchema,
        max: ExprSchema,
      })
      .strict(),
    z.object({ op: z.literal("gt"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("gte"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("lt"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("lte"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z.object({ op: z.literal("eq"), lhs: ExprSchema, rhs: ExprSchema }).strict(),
    z
      .object({
        op: z.literal("if"),
        cond: ExprSchema,
        then: ExprSchema,
        else: ExprSchema,
      })
      .strict(),
  ]),
);
