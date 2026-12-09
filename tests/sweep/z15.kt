// Inner classes reading and writing the outer's private members; a private inner class; `this@Outer`.
class Outer(private val base: Int) {
    private var hits = 0
    private val tag = "O"

    inner class Inner(private val step: Int) {
        fun next(): Int {
            hits++
            return base + step * hits
        }
        fun describe(): String = "$tag/$hits/${this@Outer.base}"
    }

    fun make(n: Int): List<Inner> = List(n) { Inner(it + 1) }

    fun total(): Int = hits
}

class Wrapper {
    private inner class Hidden(val x: Long) {
        fun twice(): Long = x * 2 + base2
    }

    private val base2 = 100L

    fun use(): Long = Hidden(7L).twice()
}

fun main() {
    val o = Outer(10)
    val inners = o.make(3)
    for (i in inners) println(i.next())
    println(inners[0].describe())
    println(o.total())
    println(Wrapper().use())
    val one = o.Inner(5)
    println(one.next() + o.total())
    println(one.describe())
}
