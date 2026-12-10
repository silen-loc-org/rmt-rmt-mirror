// `x in a..b` on Ints as a value, with bounds and values that are members, locals or computed: kotlinc computes
// a bound that a later operand follows into a temporary (before the value), and compares the upper bound first
// when the value is a local and the lower bound is a temporary.
class Vec(val x: Int, val y: Int)

class Grid(val lo: Int, val hi: Int) {
    fun rangeBoth(p: Vec): Boolean = p.x in lo..hi
    fun rangeHigh(p: Vec): Boolean = p.x in 0..hi
    fun rangeLocals(x: Int, s: Int, t: Int): Boolean = x in s..t
    fun rangeLowHigh(x: Int): Boolean = x in lo..hi
    fun rangeTail(x: Int, s: Int): Boolean = x in s..(hi + 1)
    fun rangeComputed(p: Vec, s: Int): Boolean = p.x in s..hi
}

fun inLocal(x: Int, s: Int, t: Int): Boolean {
    val b = x in s..t
    return b
}

fun main() {
    val g = Grid(1, 4)
    println(g.rangeBoth(Vec(2, 0)))
    println(g.rangeHigh(Vec(2, 0)))
    println(g.rangeLocals(2, 1, 4))
    println(g.rangeLowHigh(2))
    println(g.rangeTail(2, 1))
    println(g.rangeComputed(Vec(3, 0), 1))
    println(inLocal(1, 2, 3))
}
