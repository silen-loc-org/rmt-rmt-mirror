enum class Op {
    PLUS {
        override fun apply(a: Int, b: Int): Int = a + b
    },
    TIMES {
        override fun apply(a: Int, b: Int): Int = a * b
    };

    abstract fun apply(a: Int, b: Int): Int
}

fun main() {
    println(Op.PLUS.apply(2, 3))
    println(Op.TIMES.apply(2, 3))
}
