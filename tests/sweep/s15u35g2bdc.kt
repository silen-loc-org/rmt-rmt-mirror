// Row 15u35g2bdc: `it?.raw ?: y` over a nullable value class over a reference: one null test, no safe-access test before it.
@JvmInline
value class Email(val raw: String)

fun named(it: Email?): String = it?.raw ?: "none"

fun main() {
    println(named(Email("b")))
    println(named(null))
    val g: (Email?) -> String = { it?.raw ?: "none" }
    println(g(Email("c")))
    println(g(null))
    val h: (Email?) -> String? = { it?.raw }
    println(h(Email("d")))
    println(h(null))
}
