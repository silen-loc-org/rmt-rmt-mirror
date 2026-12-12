// Assignments of reference values to vars of a superclass, an interface and a String type: a subclass value
// is assigned to a var of its superclass type (checkcast to the declared class, none to Any), and an erased
// generic get (HashMap.get, List.get, Map.get) is cast to the declared type before the store (row 15u4c).
sealed class Expr {
    class Num(val v: Long) : Expr()
    class Bin(val op: Char, val left: Expr, val right: Expr) : Expr()
}

open class Base(val tag: String)
class Sub : Base("sub")

interface Shape { fun area(): Int }
class Sq(val s: Int) : Shape { override fun area(): Int = s * s }

abstract class Node
class Leaf(val s: String) : Node()

fun term(i: Int): Expr = if (i % 2 == 0) Expr.Num(i.toLong()) else Expr.Bin('+', Expr.Num(1), Expr.Num(i.toLong()))

fun eval(e: Expr): Long = when (e) {
    is Expr.Num -> e.v
    is Expr.Bin -> if (e.op == '+') eval(e.left) + eval(e.right) else eval(e.left) - eval(e.right)
}

fun chain(n: Int): Expr {
    var left = term(0)
    var i = 1
    while (i < n) {
        left = Expr.Bin('+', left, term(i))
        i++
    }
    return left
}

fun follow(prev: HashMap<String, String>, start: String): List<String> {
    val out = ArrayList<String>()
    var step: String? = start
    while (step != null) {
        out.add(step)
        step = prev[step]
    }
    return out
}

fun main() {
    println(eval(chain(5)))
    var e: Expr = Expr.Num(7)
    e = Expr.Bin('-', e, Expr.Num(2))
    println(eval(e))
    var b: Base = Base("base")
    b = Sub()
    println(b.tag)
    var s: Shape = Sq(2)
    s = Sq(3)
    println(s.area())
    var a: Any = "text"
    a = Sub()
    println(a is Sub)
    var n: Node = Leaf("a")
    n = Leaf("b")
    println((n as Leaf).s)
    println(follow(hashMapOf("a" to "b", "b" to "c"), "a"))
    val xs = listOf("p", "q", "r")
    var first: String = xs[0]
    first = xs[2]
    println(first)
    var maybe: String? = null
    maybe = xs.getOrNull(1)
    println(maybe)
    val m = mapOf("k" to Expr.Num(4))
    var got: Expr = Expr.Num(0)
    got = m["k"]!!
    println(eval(got))
}
