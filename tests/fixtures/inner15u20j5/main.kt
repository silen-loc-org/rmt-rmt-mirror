class Wrapper(private val base: Long) {
    private inner class Hidden(val x: Long) {
        fun twice(): Long = x * 2 + base
    }
    private val kept: Hidden = Hidden(1L)
    private fun take(h: Hidden): Long = h.twice()
    fun use(): Long = take(Hidden(7L)) + kept.x
    open class Base(val b: Int)
    inner class Sub : Base(3) {
        fun ok(): Int = b
    }
}
fun main() {
    println(Wrapper(100L).use())
    println(Wrapper(5L).Sub().ok())
}
