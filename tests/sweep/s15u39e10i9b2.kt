// Row 15u39e10i9b2 and 15u39e10i9b3: a nullable value class of the module over a reference (`Email?` over `String`)
// read by a safe access (`it?.email`) as the result of a `map` lambda, a function return, a non-inline lambda, and a
// `let` of the read value (`it?.email?.let { e -> e.raw }`).
data class Order(val id: Int, val email: Email)

@JvmInline
value class Email(val raw: String)

fun show(o: Order?): Email? = o?.email

fun raw(o: Order?): String? = o?.email?.raw

fun apply(o: Order?, g: (Order?) -> Email?): Email? = g(o)

fun main() {
    val orders: List<Order?> = listOf(Order(1, Email("a")), null, Order(2, Email("b")))
    println(orders.map { it?.email })
    println(orders.mapNotNull { it?.email?.let { e -> e.raw } })
    println(orders.map { it?.email?.raw })
    println(show(orders[0]))
    println(show(null))
    println(raw(orders[2]))
    val f: (Order?) -> Email? = { it?.email }
    println(f(orders[0]))
    println(f(null))
    val o: Order? = orders[2]
    println(o?.email)
    val x = o?.email
    println(x)
    println(apply(orders[0]) { it?.email })
    println(apply(null) { x -> x?.email })
    for (order in orders) {
        val e = order?.email
        println(e)
    }
}
