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

fun parseOp(s: String): Op? = Op.entries.firstOrNull { it.symbol == s }

fun evalRpn(tokens: List<String>): Int {
    val stack = ArrayDeque<Int>()
    for (t in tokens) {
        val op = parseOp(t)
        if (op != null) {
            val b = stack.removeLast()
            val a = stack.removeLast()
            stack.addLast(op.apply(a, b))
        } else {
            stack.addLast(t.toInt())
        }
    }
    return stack.single()
}

fun main() {
    for (op in Op.entries) {
        println("${op.name} ${op.describe()} ${op.apply(12, 4)}")
    }
    println(evalRpn("3 4 + 2 *".split(" ")))
    println(evalRpn("100 7 / 3 -".split(" ")))
    println(evalRpn("5 0 /".split(" ")))
    println(Op.entries.fold(1) { acc, op -> op.apply(acc, 3) })
    println(Op.MUL.javaClass.superclass.simpleName)
    println(Op.DIV.declaringJavaClass == Op::class.java)
    val table = Op.entries.map { "${it.symbol}=${it.apply(9, 3)}" }
    println(table.joinToString(prefix = "[", postfix = "]"))
    println(parseOp("%") ?: "unknown")
}
