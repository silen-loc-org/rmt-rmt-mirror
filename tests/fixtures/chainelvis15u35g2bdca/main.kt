@JvmInline
value class Email(val raw: String)

fun f(): Email? = Email("x")

fun g1(): String = f()?.raw ?: "none"

fun main() {
    println(g1())
}
