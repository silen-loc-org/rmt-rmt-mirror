class Outer(private val base: Int) {
    private var calls = 0

    inner class Adder(private val step: Int) {
        fun apply(x: Int): Int {
            calls++
            return x + step + base
        }
        fun outerCalls(): Int = calls
    }
}

fun main() {
    val o = Outer(10)
    val a = o.Adder(5)
    println(a.apply(1))
    println(a.apply(2))
    println(a.outerCalls())
}
