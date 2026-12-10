// Enum class with abstract members, valueOf, entries, and enum values in when and maps.
enum class Op(val symbol: String) {
    ADD("+") {
        override fun apply(a: Long, b: Long): Long = a + b
    },
    SUB("-") {
        override fun apply(a: Long, b: Long): Long = a - b
    },
    MUL("*") {
        override fun apply(a: Long, b: Long): Long = a * b
    },
    DIV("/") {
        override fun apply(a: Long, b: Long): Long = if (b == 0L) 0L else a / b
    };

    abstract fun apply(a: Long, b: Long): Long

    fun isAdditive(): Boolean = this == ADD || this == SUB
}

enum class Level {
    LOW, MEDIUM, HIGH;

    fun next(): Level = entries.getOrElse(ordinal + 1) { this }

    companion object {
        fun parse(text: String): Level? = entries.firstOrNull { it.name.equals(text, ignoreCase = true) }
    }
}

enum class Shade(val hex: Int) {
    RED(0xFF0000), GREEN(0x00FF00), BLUE(0x0000FF);

    fun channel(): Int = when (this) {
        RED -> hex shr 16
        GREEN -> (hex shr 8) and 0xFF
        BLUE -> hex and 0xFF
    }
}

fun evalRpn(tokens: List<String>): Long? {
    val stack = ArrayDeque<Long>()
    for (t in tokens) {
        val op = Op.entries.firstOrNull { it.symbol == t }
        if (op == null) {
            stack.addLast(t.toLongOrNull() ?: return null)
        } else {
            if (stack.size < 2) return null
            val b = stack.removeLast()
            val a = stack.removeLast()
            stack.addLast(op.apply(a, b))
        }
    }
    return stack.singleOrNull()
}

fun main() {
    for (op in Op.entries) {
        println("${op.name} ${op.symbol} ${op.apply(12, 4)} additive=${op.isAdditive()}")
    }
    println(Op.valueOf("MUL").apply(6, 7))
    println(runCatching { Op.valueOf("MOD") }.isFailure)

    println(evalRpn(listOf("3", "4", "+", "2", "*")))
    println(evalRpn(listOf("10", "0", "/")))
    println(evalRpn(listOf("1", "+")))
    println(evalRpn(listOf("1", "2")))

    println(Level.LOW.next())
    println(Level.HIGH.next())
    println(Level.parse("medium"))
    println(Level.parse("none"))

    val counts = java.util.EnumMap<Level, Int>(Level::class.java)
    for (l in listOf(Level.LOW, Level.HIGH, Level.LOW)) {
        counts[l] = (counts[l] ?: 0) + 1
    }
    println(counts)

    val byOp = Op.entries.associateWith { it.symbol.repeat(2) }
    println(byOp[Op.DIV])
    println(Shade.entries.map { it.channel() })
    println(Shade.GREEN.hex.toString(16))
    println(Op.ADD.compareTo(Op.DIV))
    println(Level.entries.joinToString("<") { it.name.lowercase() })
    println(Op.SUB.declaringJavaClass == Op::class.java)
}
