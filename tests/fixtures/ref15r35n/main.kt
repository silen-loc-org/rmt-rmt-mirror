import java.time.Duration

fun parse(text: String?): Duration? = text?.toLongOrNull()?.let(Duration::ofSeconds)

fun main() {
    println(parse("12"))
    println(parse("x"))
}
