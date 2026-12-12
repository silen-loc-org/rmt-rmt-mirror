interface I {
    companion object {
        const val c = 5
        private val p = 3
        @JvmStatic val v = 2
        @JvmStatic var w = "a"
        fun peek(): Int = p
    }
}

fun main() {
    println(I.v)
    I.w = "b"
    println(I.w)
    println(I.Companion.peek())
    println(I.c)
}
