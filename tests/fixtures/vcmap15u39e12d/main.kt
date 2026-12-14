@JvmInline
value class Token(val text: String)

fun tokenize(src: String): Result<List<Token>> = runCatching { src.split(' ').map { Token(it) } }

fun main() {
    val samples = listOf("alpha beta", "   ", "solo")
    val all = samples.map { tokenize(it) }
    println(all)
}
