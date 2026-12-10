// Enums with abstract members, constructor lambdas, when over an enum, and enum-keyed maps.
enum class Op(val symbol: String, val prec: Int) {
    ADD("+", 1) {
        override fun calc(a: Int, b: Int): Int = a + b
    },
    SUB("-", 1) {
        override fun calc(a: Int, b: Int): Int = a - b
    },
    MUL("*", 2) {
        override fun calc(a: Int, b: Int): Int = a * b
    },
    DIV("/", 2) {
        override fun calc(a: Int, b: Int): Int = a / b
    };

    abstract fun calc(a: Int, b: Int): Int

    fun isHigher(other: Op): Boolean = prec > other.prec

    companion object {
        fun bySymbol(s: String): Op? = entries.find { it.symbol == s }
    }
}

enum class Color(val rgb: Int, val hue: (Int) -> Int) {
    RED(0xFF0000, { it and 0xFF }),
    GREEN(0x00FF00, { (it shr 8) and 0xFF }),
    BLUE(0x0000FF, { it and 0xFF });

    fun channel(): Int = hue(rgb)
}

fun label(op: Op): String = when (op) {
    Op.ADD, Op.SUB -> "additive"
    Op.MUL, Op.DIV -> "multiplicative"
}

fun evalRpn(tokens: List<String>): Int {
    val stack = ArrayDeque<Int>()
    for (t in tokens) {
        val op = Op.bySymbol(t)
        if (op == null) {
            stack.addLast(t.toInt())
        } else {
            val b = stack.removeLast()
            val a = stack.removeLast()
            stack.addLast(op.calc(a, b))
        }
    }
    return stack.single()
}

fun main() {
    for (op in Op.entries) println("${op.name} ${op.symbol} ${op.calc(12, 4)} ${label(op)}")
    println(Op.MUL.isHigher(Op.ADD))
    println(Op.bySymbol("/")?.name)
    println(Op.bySymbol("%"))
    println(evalRpn(listOf("3", "4", "+", "2", "*")))
    println(evalRpn(listOf("20", "4", "/", "3", "-")))
    val counts = mutableMapOf<Color, Int>()
    for (c in Color.entries) counts[c] = c.channel()
    println(counts)
    println(Color.entries.map { it.channel() })
    println(Color.valueOf("GREEN").ordinal)
    println(Op.ADD.compareTo(Op.DIV))
    println(Op.entries.groupBy { it.prec })
    println(Op.DIV.javaClass == Op.ADD.javaClass)
}
