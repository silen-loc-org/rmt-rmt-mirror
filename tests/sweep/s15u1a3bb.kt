class Box(val k: Int) {
    private fun f(i: Int): Int = i * k + 1

    class Inner(val tag: Int) {
        fun computed(n: Int): Array<Int> = Array(n, Box(tag)::f)

        fun param(b: Box): Array<Int> = Array(4, b::f)

        fun local(): Array<Int> {
            val r = Box(tag + 1)
            return Array(2, r::f)
        }

        fun unbound(): (Box, Int) -> Int = Box::f
    }
}

fun main() {
    val inner = Box.Inner(3)
    println(inner.computed(3).joinToString())
    println(inner.param(Box(5)).joinToString())
    println(inner.local().joinToString())
    println(inner.unbound()(Box(7), 4))
}
