// A sealed expression tree: evaluation, simplification, and printing with when.
sealed interface Expr

data class Num(val v: Int) : Expr
data class Var(val name: String) : Expr
data class Add(val l: Expr, val r: Expr) : Expr
data class Mul(val l: Expr, val r: Expr) : Expr
data class Neg(val e: Expr) : Expr

class UnboundVar(val name: String) : RuntimeException("unbound $name")

fun eval(e: Expr, env: Map<String, Int>): Int = when (e) {
    is Num -> e.v
    is Var -> env[e.name] ?: throw UnboundVar(e.name)
    is Add -> eval(e.l, env) + eval(e.r, env)
    is Mul -> eval(e.l, env) * eval(e.r, env)
    is Neg -> -eval(e.e, env)
}

fun simplify(e: Expr): Expr = when (e) {
    is Add -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        when {
            l == Num(0) -> r
            r == Num(0) -> l
            l is Num && r is Num -> Num(l.v + r.v)
            else -> Add(l, r)
        }
    }
    is Mul -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        when {
            l == Num(1) -> r
            r == Num(1) -> l
            l == Num(0) || r == Num(0) -> Num(0)
            else -> Mul(l, r)
        }
    }
    is Neg -> when (val inner = simplify(e.e)) {
        is Neg -> inner.e
        is Num -> Num(-inner.v)
        else -> Neg(inner)
    }
    is Num, is Var -> e
}

fun show(e: Expr): String = when (e) {
    is Num -> if (e.v < 0) "(${e.v})" else "${e.v}"
    is Var -> e.name
    is Add -> "(${show(e.l)} + ${show(e.r)})"
    is Mul -> "${show(e.l)} * ${show(e.r)}"
    is Neg -> "-${show(e.e)}"
}

fun depth(e: Expr): Int = when (e) {
    is Num, is Var -> 1
    is Neg -> 1 + depth(e.e)
    is Add -> 1 + maxOf(depth(e.l), depth(e.r))
    is Mul -> 1 + maxOf(depth(e.l), depth(e.r))
}

fun main() {
    val x = Var("x")
    val e1 = Add(Mul(Num(2), x), Add(Num(0), Num(5)))
    val e2 = Mul(Num(1), Neg(Neg(x)))
    val e3 = Add(Var("y"), Num(1))
    val env = mapOf("x" to 4)
    println(show(e1))
    println(eval(e1, env))
    println(show(simplify(e1)))
    println(show(e2) + " => " + show(simplify(e2)))
    println(simplify(Mul(Num(0), x)))
    println(depth(e1))
    println(simplify(Neg(Num(3))))
    try {
        eval(e3, env)
    } catch (ex: UnboundVar) {
        println(ex.message)
    }
    println(e1 == Add(Mul(Num(2), Var("x")), Add(Num(0), Num(5))))
    println(Num(3).copy(v = 9))
    println(setOf(Num(1), Num(1), Var("q")).size)
}
