// Row 15u35g2bdca: `f()?.raw ?: y` and `x?.e?.raw ?: y` over a nullable value class over a reference.
@JvmInline
value class Email(val raw: String)

class Box(val e: Email?)

fun f(): Email? = if (System.currentTimeMillis() < 0L) null else Email("x")

fun g1(): String = f()?.raw ?: "none"

fun g2(x: Box?): String = x?.e?.raw ?: "none"

fun g3(x: Box?): String? = x?.e?.raw

fun main() {
    println(g1())
    println(g2(Box(null)))
    println(g2(null))
    println(g2(Box(Email("z"))))
    println(g3(Box(Email("w"))))
    println(g3(null))
}
