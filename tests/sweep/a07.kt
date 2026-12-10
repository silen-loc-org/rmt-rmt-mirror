// Local functions, lambdas that capture vars, nullable chains, and scope functions.
class Profile(val name: String?, val address: Address?) {
    var visits = 0
}

class Address(val city: String?, val zip: Int?)

fun cityLength(p: Profile?): Int = p?.address?.city?.length ?: -1

fun describe(p: Profile?): String {
    fun label(prefix: String): String = prefix + (p?.name ?: "anon")
    return label("user:")
}

fun main() {
    var total = 0
    val add = { n: Int ->
        total += n
        total
    }
    println(add(3))
    println(add(4))
    println("total=$total")

    val people = listOf(
        Profile("ann", Address("oslo", 1001)),
        Profile(null, Address(null, 2002)),
        Profile("cy", null),
    )
    for (p in people) println(cityLength(p))
    println(describe(people[1]))
    println(describe(null))

    val zips = people.mapNotNull { it.address?.zip }
    println(zips)
    val firstCity = people.first().address?.city!!.uppercase()
    println(firstCity)

    val name = people[2].name ?: "unknown"
    println(name)
    val len = people[0].name?.let { it.length * 10 } ?: 0
    println(len)

    val p = Profile("dee", null).also { it.visits += 2 }.apply { visits *= 5 }
    println("${p.name} ${p.visits}")

    val msg = with(people[0]) { "${name}@${address?.city}" }
    println(msg)

    val result = run {
        val base = 6
        base * 7
    }
    println(result)

    val kept = "hello".takeIf { it.length > 3 }
    val dropped = "hi".takeIf { it.length > 3 }
    println("$kept $dropped")
    println("x".takeUnless { it.isEmpty() })

    var counter = 0
    fun bump(by: Int) {
        counter += by
    }
    bump(2)
    bump(5)
    println(counter)

    val lookup: Map<String, Address>? = mapOf("ann" to Address("rome", 3003))
    println(lookup?.get("ann")?.city?.reversed())
    println(lookup?.get("bob")?.city ?: "no bob")
    println(people.count { it.address?.zip != null })
}
