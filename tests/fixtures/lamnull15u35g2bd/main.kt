data class Order(val id: Int, val email: Email)

@JvmInline
value class Email(val raw: String)

fun main() {
    val f: (Order?) -> Email? = { it?.email }
    val x = f(Order(1, Email("a")))
    println(x)
    val y = f(null)
    println(y)
    println(f(Order(2, Email("b")))?.raw)
}
