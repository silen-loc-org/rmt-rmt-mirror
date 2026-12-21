data class Point(val x: Int, val y: Int)

data class Address(val street: String, val zip: String?)

data class Customer(
    val id: Long,
    val name: String,
    val address: Address?,
    val tags: List<String> = emptyList(),
    val home: Point? = null,
)

sealed class Result2 {
    data class Ok(val value: Int, val note: String? = null) : Result2()
    data class Err(val code: Int, val cause: Point?) : Result2()
    object Pending : Result2() {
        override fun toString(): String = "Pending!"
    }
}

data class Pair3<A, B>(val first: A, val second: B?)

data class Money(val cents: Long, val currency: String = "EUR") {
    operator fun plus(o: Money): Money {
        require(o.currency == currency) { "currency mismatch" }
        return copy(cents = cents + o.cents)
    }
}

fun describe(r: Result2): String = when (r) {
    is Result2.Ok -> "ok ${r.value} ${r.note ?: "-"}"
    is Result2.Err -> "err ${r.code} at ${r.cause?.let { "(${it.x},${it.y})" } ?: "nowhere"}"
    Result2.Pending -> "pending"
}

fun main() {
    val p = Point(1, 2)
    val q = p.copy(y = 5)
    println(p)
    println(q)
    println(p == Point(1, 2))
    println(p.hashCode() == Point(1, 2).hashCode())
    val (px, py) = q
    println("$px $py")

    val c1 = Customer(7L, "Ann", Address("Main 1", null))
    val c2 = c1.copy(tags = listOf("vip"), home = Point(0, 0))
    println(c1)
    println(c2)
    println(c1 == c2)
    println(c2.copy(home = null) == c1.copy(tags = listOf("vip")))
    println(c1.address?.zip ?: "no zip")
    val c3 = c2.copy(address = c2.address?.copy(zip = "1000"))
    println(c3.address)
    val (id, name, addr) = c3
    println("$id $name ${addr?.zip}")

    val results: List<Result2> = listOf(
        Result2.Ok(3),
        Result2.Ok(4, "fast"),
        Result2.Err(500, Point(9, -9)),
        Result2.Err(404, null),
        Result2.Pending,
    )
    results.forEach { println(describe(it)) }
    println(results[0] == Result2.Ok(3))
    println(results[1] == Result2.Ok(4, null))
    println(results.filterIsInstance<Result2.Err>().map { it.code })
    println(Result2.Pending)
    println(Result2.Ok(1).copy(note = "n").toString())

    val pair = Pair3("k", 2.5)
    val pair2 = pair.copy(second = null)
    println(pair)
    println(pair2)
    println(pair2.second ?: 0.0)

    val m = Money(150) + Money(275)
    println(m)
    println(m.copy(currency = "USD"))
    println(runCatching { m + Money(1, "USD") }.exceptionOrNull()?.message)

    val set = hashSetOf(Point(1, 1), Point(1, 1), Point(2, 1))
    println(set.size)
    val byPoint = mapOf(Point(0, 0) to "origin", Point(3, 4) to "far")
    println(byPoint[Point(3, 4)])
    println(byPoint[Point(3, 5)])
    val nullMap = mapOf<String?, Int>(null to 1, "a" to 2)
    println((nullMap[null] ?: 0) + nullMap["a"]!!)
}
