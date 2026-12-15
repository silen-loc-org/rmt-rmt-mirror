// Row 15u35g2bd: a lambda that takes or returns a nullable value class over a reference (`Email?` over `String`),
// as the lambda class of its function type (`$main$f$1`) with a null-safe box in its bridge.
data class Order(val id: Int, val email: Email)

@JvmInline
value class Email(val raw: String)

fun main() {
    val f: (Order?) -> Email? = { it?.email }
    println(f(Order(1, Email("a")))?.raw)
    println(f(null)?.raw)
    val g: (Email?) -> String = { it?.raw ?: "none" }
    println(g(Email("b")))
    println(g(null))
    val h: (Order) -> Email? = { it.email }
    println(h(Order(3, Email("c")))?.raw)
    val x = f(Order(4, Email("d")))
    println(x)
    println(x?.raw)
}
