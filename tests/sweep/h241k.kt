class Address(val street: String, val city: String?)

class Customer(val name: String, val address: Address?, val email: String? = null)

val directory: Map<String, Customer> = mapOf(
    "c1" to Customer("Ivy", Address("Main St", "Springfield"), "ivy@example.com"),
    "c2" to Customer("Jon", Address("Elm St", null)),
    "c3" to Customer("Kay", null, "")
)

fun cityOf(id: String): String? = directory[id]?.address?.city

fun emailOrDefault(id: String): String {
    val email = directory[id]?.email
    return if (email.isNullOrBlank()) "no-email" else email
}

fun lengthOrZero(s: String?): Int = s?.length ?: 0

fun shout(s: String?): String {
    if (s == null) return "(none)"
    return s.uppercase()
}

fun firstChar(s: String?): Char {
    return s!![0]
}

class Node(val value: Int, var next: Node? = null)

fun sumList(head: Node?): Int {
    var cur = head
    var total = 0
    while (cur != null) {
        total += cur.value
        cur = cur.next
    }
    return total
}

fun describeAny(x: Any?): String = when (x) {
    null -> "null"
    is String -> "string of ${x.length}"
    is Int -> if (x > 0) "positive int" else "int"
    is List<*> -> "list size ${x.size}"
    else -> "unknown"
}

fun main() {
    for (id in listOf("c1", "c2", "c3", "c9")) {
        println("$id city=${cityOf(id) ?: "unknown"} email=${emailOrDefault(id)}")
    }
    println(lengthOrZero(null) + lengthOrZero("four"))
    println(shout(null))
    println(shout("quiet"))
    println(firstChar("kotlin"))

    val list = Node(1, Node(2, Node(3)))
    println(sumList(list))
    println(sumList(null))

    val maybe: Any = "text"
    if (maybe is String && maybe.length > 2) {
        println("long string: ${maybe.substring(0, 2)}")
    }
    println(describeAny(null))
    println(describeAny(5))
    println(describeAny(listOf(1, 2)))
    println(describeAny(-1.5))

    val customer = directory["c1"]
    val street = customer?.address?.street ?: "nowhere"
    println(street)
    val upper = customer?.name?.uppercase()
    println(upper)
    val c2 = directory.getValue("c2")
    println(c2.address?.city?.length ?: -1)
    println(directory["c3"]?.address?.street)
}
