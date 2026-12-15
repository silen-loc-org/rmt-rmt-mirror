@JvmInline
value class Micros(val us: Long)

fun main() {
    val micros = listOf(Micros(1_500L), Micros(250L))
    println(micros.map { it.us.toDouble() / 1000.0 })
    println(micros.maxByOrNull { it.us })
    println(micros.map { it.us + 1L })
    println(micros.maxByOrNull { it.us })
}
