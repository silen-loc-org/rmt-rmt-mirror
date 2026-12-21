enum class Level(val code: Int, val label: String) {
    LOW(1, "low"), MID(5, "mid"), HIGH(9, "high");

    companion object {
        private val byLabel: Map<String, Level> = entries.associateBy { it.label }
        val byCode = entries.associateBy { it.code }
        const val LIMIT = 9
        private const val PREFIX = "lvl-"

        @JvmStatic
        fun parse(s: String): Level? = byLabel[s]

        fun tag(l: Level) = PREFIX + l.label
    }
}

fun main() {
    println(Level.parse("mid"))
    println(Level.parse("x"))
    println(Level.byCode[9])
    println(Level.LIMIT)
    println(Level.tag(Level.HIGH))
    println(Level.byCode.size)
}
