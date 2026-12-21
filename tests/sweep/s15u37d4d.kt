// A local data class in a top-level function and in a member function, with `copy` (named and default
// arguments), `componentN` in a destructuring declaration, `equals`, `hashCode` and `toString`, and a local
// data class in an `if` block.
class Box(val seed: Int) {
    fun make(k: Int): String {
        data class Pair2(val a: Int, val b: String?) {
            fun total(): Int = a + 1
        }
        val p = Pair2(seed + k, "x")
        val (first, second) = p
        return p.toString() + " " + p.copy(b = null).hashCode() + " " + first + second + " " + p.total() +
            " " + (p == Pair2(seed + k, "x"))
    }
}

fun main() {
    data class Pt(val x: Int, val y: Long, val label: String)
    val p = Pt(1, 2L, "a")
    println(p)
    println(p.copy(y = 5L))
    println(p.copy().label)
    val (x, y, label) = p
    println("$x $y $label")
    println(p == Pt(1, 2L, "a"))
    println(p.hashCode() == Pt(1, 2L, "a").hashCode())
    println(Box(3).make(4))
    if (x > 0) {
        data class Flag(val on: Boolean)
        println(Flag(true))
        println(Flag(true) == Flag(false))
    }
}
