// A small expression tree: a sealed class, recursive eval with `when`, and a printer.
sealed class Expr {
    data class Num(val v: Int) : Expr()
    data class Var(val name: String) : Expr()
    data class Add(val l: Expr, val r: Expr) : Expr()
    data class Mul(val l: Expr, val r: Expr) : Expr()
    data class Neg(val e: Expr) : Expr()
}

fun eval(e: Expr, env: Map<String, Int>): Int = when (e) {
    is Expr.Num -> e.v
    is Expr.Var -> env[e.name] ?: throw IllegalArgumentException("unbound ${e.name}")
    is Expr.Add -> eval(e.l, env) + eval(e.r, env)
    is Expr.Mul -> eval(e.l, env) * eval(e.r, env)
    is Expr.Neg -> -eval(e.e, env)
}

fun show(e: Expr): String = when (e) {
    is Expr.Num -> if (e.v < 0) "(${e.v})" else "${e.v}"
    is Expr.Var -> e.name
    is Expr.Add -> "(${show(e.l)} + ${show(e.r)})"
    is Expr.Mul -> "${show(e.l)} * ${show(e.r)}"
    is Expr.Neg -> "-${show(e.e)}"
}

fun simplify(e: Expr): Expr = when (e) {
    is Expr.Add -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        if (l == Expr.Num(0)) r else if (r == Expr.Num(0)) l else Expr.Add(l, r)
    }
    is Expr.Mul -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        when {
            l == Expr.Num(1) -> r
            r == Expr.Num(1) -> l
            else -> Expr.Mul(l, r)
        }
    }
    is Expr.Neg -> Expr.Neg(simplify(e.e))
    else -> e
}

fun main() {
    val x = Expr.Var("x")
    val tree = Expr.Add(Expr.Mul(Expr.Num(3), x), Expr.Neg(Expr.Num(-4)))
    println(show(tree))
    println(eval(tree, mapOf("x" to 5)))
    println(tree)
    val padded = Expr.Mul(Expr.Add(Expr.Num(0), x), Expr.Num(1))
    println(show(simplify(padded)))
    println(simplify(padded) == x)
    println(simplify(Expr.Add(Expr.Num(0), Expr.Num(0))))
    try {
        eval(Expr.Var("y"), emptyMap())
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val all = listOf(tree, padded, Expr.Num(9))
    println(all.count { it is Expr.Num })
    println(all.map { eval(simplify(it), mapOf("x" to 2)) })
}
