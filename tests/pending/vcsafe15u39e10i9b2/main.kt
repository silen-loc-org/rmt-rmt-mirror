data class Order(val id: Int, val email: Email)

@JvmInline
value class Email(val raw: String)

fun show(o: Order?): Email? = o?.email

fun main() {
    val orders: List<Order?> = listOf(Order(1, Email("a")), null, Order(2, Email("b")))
    println(orders.map { it?.email })
    println(orders.mapNotNull { it?.email?.let { e -> e.raw } })
    val plain: List<Order> = listOf(Order(3, Email("c")))
    println(plain.map { it.email })
    println(plain.map { it.email.raw })
    println(show(orders[0]))
    println(show(null))
}
