// Enum of operations with a lambda property, entry bodies that override a method, and fold.
enum class Op(val symbol: String, val apply: (Int, Int) -> Int) {
    ADD("+", { a, b -> a + b }),
    SUB("-", { a, b -> a - b }),
    MUL("*", { a, b -> a * b }) {
        override fun describe(): String = "times"
    },
    DIV("/", { a, b -> if (b == 0) 0 else a / b }) {
        override fun describe(): String = "divide (zero gives 0)"
    };

    open fun describe(): String = "op $symbol"
}
fun main() {
    println(Op.entries.fold(1) { acc, op -> op.apply(acc, 3) })
}
