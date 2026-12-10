interface Logger {
    val lines: MutableList<String>
    fun prefix(): String = "log"
}

fun make(): Logger = object : Logger, Iterable<String> {
    override val lines: MutableList<String> = mutableListOf("a", "b")
    override fun prefix(): String = "anon"
    override fun iterator(): Iterator<String> = lines.iterator()
}

fun main() {
    val logger: Logger = make()
    val lines = (logger as Iterable<String>).toList()
    println(lines.size)
    println(logger.lines)
    println(logger.prefix())
}
