enum class Op(val symbol: String, val code: Int) {
    ADD("+", 1), MUL("*", 2);

    companion object {
        private val bySymbol: Map<String, Op> = entries.associateBy { it.symbol }
        val byCode = entries.associateBy { it.code }
        const val VERSION = 3
        private const val NAME = "ops"

        @JvmStatic
        fun of(s: String): Op? = bySymbol[s]

        fun name2() = NAME
    }
}

fun main() {
    println(Op.of("+"))
    println(Op.of("%"))
    println(Op.byCode[2])
    println(Op.VERSION)
    println(Op.name2())
    println(Op.byCode.size)
}
