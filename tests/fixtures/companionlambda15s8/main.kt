class Parser {
    companion object {
        fun parse(value: String): List<Int> = value.split(",").mapNotNull { parseOne(it.trim()) }

        fun twice(values: List<String>): List<String> = values.map { decorate(it) + decorate(it) }

        private fun parseOne(value: String): Int? = value.toIntOrNull()

        private fun decorate(value: String): String = "<$value>"
    }
}

object Single {
    fun all(values: List<String>): List<String> = values.map { wrap(it) }

    val initial = listOf(1, 2).map { wrap(it.toString()) }

    fun self(values: List<String>): List<Any> = values.map { this }

    fun with(value: String): String = value.let { s -> s.run { wrap(this) } }

    private fun wrap(value: String): String = "[$value]"
}

fun main() {
    println(Parser.parse("1, 2,x"))
    println(Parser.twice(listOf("a")))
    println(Single.all(listOf("b")))
    println(Single.initial)
    println(Single.self(listOf("c")).size)
    println(Single.with("d"))
}
