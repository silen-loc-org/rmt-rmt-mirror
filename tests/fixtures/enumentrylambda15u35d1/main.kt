// An enum entry with a body whose constructor argument is a lambda: the lambda is a `_init_$lambda$N` method of the
// entry's subclass (row 15u35d1).
enum class Op(val symbol: String, val apply: (Int, Int) -> Int) {
    ADD("+", { a, b -> a + b }),
    MUL("*", { a, b -> a * b }) {
        override fun describe(): String = "times"
    },
    DIV("/", { a, b -> if (b == 0) 0 else a / b }) {
        override fun describe(): String = "divide (zero gives 0)"
    };

    open fun describe(): String = "op $symbol"
}

fun main() {
    for (op in Op.entries) {
        println("${op.name} ${op.describe()} ${op.apply(12, 4)}")
    }
    println(Op.MUL.javaClass.superclass.simpleName)
}
