@JvmInline
value class Email(val raw: String)

fun named(it: Email?): String = it?.raw ?: "none"

fun main() {
    println(named(Email("b")))
    println(named(null))
    val g: (Email?) -> String = { it?.raw ?: "none" }
    println(g(Email("c")))
    println(g(null))
}
