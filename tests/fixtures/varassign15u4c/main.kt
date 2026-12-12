sealed class Expr
class Num(val v: Long) : Expr()
class Bin(val op: Char, val left: Expr, val right: Expr) : Expr()

open class Base
class Sub : Base()

interface Shape
class Sq : Shape

abstract class Node
class Leaf(val s: String) : Node()

fun pick(i: Int): Expr = if (i > 0) Num(i.toLong()) else Bin('+', Num(1), Num(2))

fun straight(): Long {
    var e: Expr = Num(1)
    e = Bin('+', e, Num(2))
    val b = e as Bin
    return (b.left as Num).v
}

fun loopSealed(n: Int): Expr {
    var left = pick(n)
    var i = 0
    while (i < n) {
        left = Bin('*', left, pick(i))
        i++
    }
    return left
}

fun baseVar(): Base {
    var b: Base = Base()
    b = Sub()
    return b
}

fun ifaceVar(): Shape {
    var s: Shape = Sq()
    s = Sq()
    return s
}

fun anyVar(): Any {
    var a: Any = "x"
    a = Sub()
    return a
}

fun nodeVar(): Node {
    var n: Node = Leaf("a")
    n = Leaf("b")
    return n
}

fun mapGet(prev: HashMap<String, String>, to: String): Int {
    var step: String? = to
    var n = 0
    while (step != null) {
        n++
        step = prev[step]
    }
    return n
}

fun listGet(xs: List<String>): String {
    var s: String = xs[0]
    s = xs[1]
    return s
}

fun listGetNullable(xs: List<String>): String? {
    var s: String? = null
    s = xs[1]
    return s
}

fun classGet(m: Map<String, Expr>, k: String): Expr {
    var e: Expr = Num(0)
    e = m[k]!!
    return e
}

fun main() {
    println(straight())
    println(loopSealed(3))
    println(baseVar() is Sub)
    println(ifaceVar() is Sq)
    println(anyVar())
    println(nodeVar() is Leaf)
    println(mapGet(hashMapOf("a" to "b", "b" to "c"), "a"))
    println(listGet(listOf("p", "q")))
    println(listGetNullable(listOf("p", "q")))
    println(classGet(mapOf("k" to Num(4)), "k") is Num)
}
