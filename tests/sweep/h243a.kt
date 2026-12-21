sealed interface Shape {
    val name: String
}

data class Circle(val radius: Double) : Shape {
    override val name: String get() = "circle"
}

data class Rect(val w: Double, val h: Double) : Shape {
    override val name: String get() = if (w == h) "square" else "rect"
}

data class Tri(val a: Double, val b: Double, val c: Double) : Shape {
    override val name: String = "triangle"
}

object Origin : Shape {
    override val name: String = "origin"
}

fun area(s: Shape): Double = when (s) {
    is Circle -> Math.PI * s.radius * s.radius
    is Rect -> s.w * s.h
    is Tri -> {
        val p = (s.a + s.b + s.c) / 2
        Math.sqrt(p * (p - s.a) * (p - s.b) * (p - s.c))
    }
    Origin -> 0.0
}

fun describe(s: Shape): String = when (s) {
    is Circle -> "r=${s.radius}"
    is Rect -> "${s.w}x${s.h}"
    is Tri -> "sides ${s.a},${s.b},${s.c}"
    Origin -> "-"
}

sealed interface Expr
data class Num(val v: Long) : Expr
data class Add(val l: Expr, val r: Expr) : Expr
data class Mul(val l: Expr, val r: Expr) : Expr
data class Neg(val e: Expr) : Expr
data class Var(val key: Char) : Expr

fun eval(e: Expr, env: Map<Char, Long>): Long = when (e) {
    is Num -> e.v
    is Add -> eval(e.l, env) + eval(e.r, env)
    is Mul -> eval(e.l, env) * eval(e.r, env)
    is Neg -> -eval(e.e, env)
    is Var -> env[e.key] ?: throw IllegalStateException("unbound ${e.key}")
}

fun show(e: Expr): String = when (e) {
    is Num -> if (e.v < 0) "(${e.v})" else "${e.v}"
    is Add -> "(${show(e.l)} + ${show(e.r)})"
    is Mul -> "${show(e.l)} * ${show(e.r)}"
    is Neg -> "-${show(e.e)}"
    is Var -> e.key.toString()
}

fun simplify(e: Expr): Expr = when (e) {
    is Add -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        if (l is Num && r is Num) Num(l.v + r.v)
        else if (l == Num(0)) r
        else if (r == Num(0)) l
        else Add(l, r)
    }
    is Mul -> {
        val l = simplify(e.l)
        val r = simplify(e.r)
        when {
            l is Num && r is Num -> Num(l.v * r.v)
            l == Num(1) -> r
            r == Num(1) -> l
            l == Num(0) || r == Num(0) -> Num(0)
            else -> Mul(l, r)
        }
    }
    is Neg -> when (val inner = simplify(e.e)) {
        is Num -> Num(-inner.v)
        is Neg -> inner.e
        else -> Neg(inner)
    }
    is Num, is Var -> e
}

fun countNodes(e: Expr): Int = when (e) {
    is Num, is Var -> 1
    is Neg -> 1 + countNodes(e.e)
    is Add -> 1 + countNodes(e.l) + countNodes(e.r)
    is Mul -> 1 + countNodes(e.l) + countNodes(e.r)
}

fun main() {
    val shapes: List<Shape> = listOf(
        Circle(1.5), Rect(2.0, 3.0), Rect(4.0, 4.0), Tri(3.0, 4.0, 5.0), Origin
    )
    for (s in shapes) {
        println("${s.name} ${describe(s)} area=${"%.3f".format(area(s))}")
    }
    println(shapes.filterIsInstance<Rect>().map { it.name })
    println(Rect(1.0, 2.0) == Rect(1.0, 2.0))
    println(Rect(1.0, 2.0).copy(h = 9.0))
    println(Circle(2.0).hashCode() == Circle(2.0).hashCode())

    val e1 = Add(Mul(Num(3), Var('x')), Neg(Num(-4)))
    val e2 = Add(Num(0), Mul(Num(1), Add(Var('y'), Num(0))))
    val e3 = Neg(Neg(Mul(Num(2), Num(0))))
    val env = mapOf('x' to 5L, 'y' to -7L)
    for (e in listOf(e1, e2, e3)) {
        println(show(e) + " => " + eval(e, env) + " nodes=" + countNodes(e))
        val s = simplify(e)
        println("  simplified: " + show(s) + " nodes=" + countNodes(s))
    }
    try {
        eval(Var('z'), env)
    } catch (ex: IllegalStateException) {
        println("error: ${ex.message}")
    }
    val exprs = listOf<Expr>(Num(1), Var('a'), Neg(Var('b')))
    val kinds = exprs.map { e ->
        when (e) {
            is Num -> "num"
            is Var -> "var"
            else -> "other"
        }
    }
    println(kinds)
    println(simplify(Neg(Num(7))))
    println(Num(5).copy(v = 6L).v + 1)
}
