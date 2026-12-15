// Row 15u35g2bda: `println(f(null))` of a `(Order?) -> Email?` function value passes the `invoke` `Object` as it is.
data class Order(val id: Int, val email: Email)

@JvmInline
value class Email(val raw: String)

fun main() {
    val f: (Order?) -> Email? = { it?.email }
    println(f(null))
    val y = f(null)
    println(y)
    println(f(Order(1, Email("a"))))
    println(f(Order(2, Email("b")))?.raw)
    val g: (Order?) -> Email? = { if (it == null) null else Email("z") }
    println(g(null))
    println(g(Order(3, Email("c"))))
}
