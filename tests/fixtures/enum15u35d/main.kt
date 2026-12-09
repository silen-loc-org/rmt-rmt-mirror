// Enum with constructor parameters and entry bodies: each entry passes its arguments to the enum's constructor.
enum class Op(val sym: String, val weight: Int) {
    PLUS("+", 1) {
        override fun apply(a: Int, b: Int): Int = a + b
    },
    TIMES("*", 2) {
        override fun apply(a: Int, b: Int): Int = a * b
        override fun label(): String = "times!"
    },
    MINUS("-", 3) {
        override fun apply(a: Int, b: Int): Int = a - b
    };

    abstract fun apply(a: Int, b: Int): Int
    open fun label(): String = "op $sym"
}

fun main() {
    for (op in Op.values()) {
        println("${op.name} ${op.sym} ${op.weight} ${op.apply(6, 3)} ${op.label()}")
    }
    println(Op.TIMES.javaClass.superclass.simpleName)
}
