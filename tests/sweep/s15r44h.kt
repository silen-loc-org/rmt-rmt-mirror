// Row 15r44h: increments of a class local with a user `inc`/`dec`, `equals` on a primitive receiver,
// a multi-line `with` closing line, an inlined `run` whose body assigns, and `println` of a shared local.
class Big(val v: Int) {
    operator fun inc(): Big = Big(v + 1)
    operator fun dec(): Big = Big(v - 1)
    override fun toString() = "Big($v)"
}

class Box { var n = 0 }

fun bigStatements(b0: Big): String {
    var b = b0
    ++b
    b--
    --b
    b++
    return b.toString()
}

fun bigValues(b0: Big): String {
    var b = b0
    val c = b--
    println(c)
    println(++b)
    println(b++)
    println(b)
    return b.toString()
}

fun equalsPrimitive(i: Int, a: Any, l: Long): String =
    "${i.equals(a)} ${i.equals(i)} ${l.equals(3L)}"

fun withClosing(c: Box): Int {
    with(c) {
        n = 1
        println(n)
    }
    return c.n
}

fun runAssign(): Int {
    var x = 1
    run { x = x + 2 }
    return x
}

fun runCaptured(): Int {
    var d = 0
    run { d = 5 }
    val g = { run { d = d + 1 } }
    g()
    return d
}

fun sharedPrint(): Int {
    var c = 3
    val g = { c = c + 1 }
    g()
    println(c)
    return maxOf(c, 10)
}

fun main() {
    println(bigStatements(Big(1)))
    println(bigValues(Big(5)))
    println(equalsPrimitive(3, 3, 2L))
    println(equalsPrimitive(3, "x", 3L))
    println(withClosing(Box()))
    println(runAssign())
    println(runCaptured())
    println(sharedPrint())
}
