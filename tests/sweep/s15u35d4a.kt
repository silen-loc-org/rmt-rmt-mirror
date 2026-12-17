// A fold over enum entries (a property receiver) printed directly, with another fold after an Int print.
enum class Op(val symbol: String, val apply: (Int, Int) -> Int) {
    ADD("+", { a, b -> a + b }),
    MUL("*", { a, b -> a * b }) {
        override fun describe(): String = "times"
    };

    open fun describe(): String = "op $symbol"
}

fun main() {
    println(Op.entries.fold(1) { acc, op -> op.apply(acc, 3) })
    println(3)
    println(Op.entries.fold(2) { acc, op -> op.apply(acc, 5) })
}
